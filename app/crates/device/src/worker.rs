use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use futures_channel::mpsc::{unbounded, UnboundedReceiver, UnboundedSender};
use model::{Light, Settings, Um, KEYS};
use proto_akko::ProfileIndex;

use crate::{
    backup::{self, Backup},
    update::{self, Image, Step, Target, UpdateError},
    write::{self, Outcome},
    Calibrate, Connector, KeyEvent, Keyboard, LinkError, Snapshot, WriteError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Link(LinkError),
    /// As leituras não batem: outro programa está usando o teclado.
    Unstable,
}

impl From<LinkError> for Problem {
    fn from(e: LinkError) -> Self {
        Problem::Link(e)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Primeira leitura, ou o teclado mudou por fora do app.
    Connected(Box<Snapshot>),
    /// Cópia mais recente dos ajustes deste perfil.
    Backup(Backup),
    /// Resultado do pedido com este número. Pedidos ultrapassados por um mais
    /// novo não recebem resposta.
    Applied(u64, Box<Snapshot>),
    Rejected(u64, WriteError, Box<Snapshot>),
    /// Luz do teclado depois do último pedido com este número. `None` se ele não
    /// aceitou.
    Light(u64, Option<Light>),
    /// Como a auto calibração ficou.
    AutoCalibration(bool),
    Calibration(Stage),
    /// Apertos completos de cada tecla. Só o firmware próprio conta.
    Presses(Box<[u8; KEYS.len()]>),
    /// Índice em `KEYS` e profundidade na escala do firmware.
    Depth(usize, Um),
    Disconnected(Problem),
    /// É o teclado exato do firmware próprio? A versão da Akko que está nele.
    Checked(Result<u16, UpdateError>),
    /// A 5.02 da Akko, pronta para gravar. `None` se não deu para baixar.
    Official(Option<Image>),
    /// Andamento da troca de firmware, de 0 a 1 em cada passo.
    Updating(Step, f32),
    Updated(Target, Result<(), UpdateError>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Medindo o repouso. Ninguém pode encostar no teclado.
    Rest,
    /// Medindo o fundo de cada tecla apertada.
    Bottom,
    /// Salva. O teclado voltou a digitar.
    Done,
    /// Descartada: vale a calibração anterior.
    Cancelled,
}

pub enum Command {
    /// Deixa o perfil ativo com estes ajustes.
    Apply {
        id: u64,
        settings: Box<Settings>,
    },
    SelectProfile(ProfileIndex),
    /// Muda a luz. Sem `save`, só mostra: serve para arrastar os controles.
    Light {
        id: u64,
        light: Light,
        save: bool,
    },
    /// Liga ou desliga o fundo aprendido no uso.
    AutoCalibration(bool),
    StartCalibration,
    FinishCalibration,
    CancelCalibration,
    /// Confere se é o teclado exato do firmware próprio. Só lê.
    Check,
    /// Traz a 5.02 da Akko, do PC ou do servidor dela.
    Official,
    /// Troca o firmware. O teclado some e volta durante a troca. `sure` diz que o
    /// usuário confirmou o modelo de um teclado em atualização.
    Install {
        image: Image,
        sure: bool,
    },
}

/// Envia pedidos para a tarefa do teclado.
#[derive(Clone)]
pub struct Writer(mpsc::Sender<Command>);

impl Writer {
    pub fn channel() -> (Self, mpsc::Receiver<Command>) {
        let (sender, receiver) = mpsc::channel();
        (Writer(sender), receiver)
    }

    pub fn send(&self, command: Command) {
        // Sem a tarefa não há quem atenda; o app está encerrando.
        let _ = self.0.send(command);
    }

    pub fn apply(&self, id: u64, settings: Settings) {
        self.send(Command::Apply { id, settings: Box::new(settings) });
    }
}

/// Mantém a tarefa viva. Ao ser descartada, termina a gravação ou a calibração
/// em andamento, desliga o envio de profundidade e espera a tarefa acabar.
pub struct Connection {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    writer: Writer,
}

impl Connection {
    pub fn writer(&self) -> Writer {
        self.writer.clone()
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

const RETRY: Duration = Duration::from_secs(1);

pub fn spawn(connector: impl Connector) -> (Connection, UnboundedReceiver<Event>) {
    spawn_with(connector, RETRY, backup::default_dir())
}

pub(crate) fn spawn_with(
    mut connector: impl Connector,
    retry: Duration,
    backups: PathBuf,
) -> (Connection, UnboundedReceiver<Event>) {
    let (events, receiver) = unbounded();
    let (writer, commands) = Writer::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let thread = thread::Builder::new()
        .name("teclado".into())
        .spawn(move || {
            let mut reported = None;
            while !flag.load(Ordering::Relaxed) {
                let problem = match session(&mut connector, &events, &commands, &backups, &flag, &mut reported) {
                    Ok(None) => break,
                    Ok(Some((image, sure))) => {
                        install(&mut connector, &events, &image, sure, &backups);
                        reported = None;
                        continue;
                    }
                    Err(problem) => problem,
                };
                // Avisa uma vez por motivo, não a cada tentativa.
                if reported != Some(problem) {
                    reported = Some(problem);
                    let _ = events.unbounded_send(Event::Disconnected(problem));
                }
                let until = Instant::now() + retry;
                while !flag.load(Ordering::Relaxed) && Instant::now() < until {
                    thread::park_timeout((until - Instant::now()).min(Duration::from_millis(100)));
                    // Um teclado sem firmware não conecta, mas aceita a troca.
                    let asked = commands.try_iter().filter_map(|c| match c {
                        Command::Install { image, sure } => Some((image, sure)),
                        Command::Official => {
                            fetch(&mut connector, &events, &backups);
                            None
                        }
                        _ => None,
                    });
                    if let Some((image, sure)) = asked.last() {
                        install(&mut connector, &events, &image, sure, &backups);
                        reported = None;
                        break;
                    }
                }
            }
        })
        .expect("criar a tarefa do teclado");
    (Connection { stop, thread: Some(thread), writer }, receiver)
}

fn fetch(connector: &mut impl Connector, events: &UnboundedSender<Event>, backups: &Path) {
    let image = connector.finder().and_then(|finder| update::official(finder, backups));
    let _ = events.unbounded_send(Event::Official(image));
}

fn install(connector: &mut impl Connector, events: &UnboundedSender<Event>, image: &Image, sure: bool, backups: &Path) {
    let Some(finder) = connector.finder() else { return };
    let result = update::install(finder, image, backups, sure, |step, ratio| {
        let _ = events.unbounded_send(Event::Updating(step, ratio));
    });
    let _ = events.unbounded_send(Event::Updated(image.target(), result));
}

/// Sem nenhuma tecla apertada por este tempo, a calibração termina sozinha:
/// enquanto ela dura, o teclado não digita.
const CALIBRATION_IDLE: Duration = Duration::from_secs(90);

fn session(
    connector: &mut impl Connector,
    events: &UnboundedSender<Event>,
    commands: &mpsc::Receiver<Command>,
    backups: &Path,
    stop: &AtomicBool,
    reported: &mut Option<Problem>,
) -> Result<Option<(Image, bool)>, Problem> {
    let emit = |event| {
        let _ = events.unbounded_send(event);
    };
    let show = |snapshot: &Snapshot| {
        emit(Event::Connected(Box::new(snapshot.clone())));
        if let Some(backup) = backup::latest(backups, snapshot) {
            emit(Event::Backup(backup));
        }
    };
    let mut keyboard = connector.connect()?;
    let mut known = Snapshot::read(&mut keyboard)?;
    // Pedidos feitos antes desta leitura partiam de um estado que não vale mais.
    while commands.try_recv().is_ok() {}
    show(&known);
    *reported = None;

    keyboard.begin()?;
    let (mut stale, mut needs_backup) = (false, true);
    // Última atividade durante a calibração do fundo.
    let mut calibrating: Option<Instant> = None;
    while !stop.load(Ordering::Relaxed) {
        let mut queue = commands.try_iter().peekable();
        while let Some(command) = queue.next() {
            match command {
                // Só o último de vários ajustes seguidos interessa.
                Command::Apply { .. } if matches!(queue.peek(), Some(Command::Apply { .. })) => {}
                Command::Apply { id, .. } if calibrating.is_some() => {
                    emit(Event::Rejected(id, WriteError::Conflict, Box::new(known.clone())));
                }
                Command::Apply { id, settings } => {
                    let dir = needs_backup.then_some(backups);
                    let mut saved = false;
                    let outcome = write::apply(&mut keyboard, &known, &settings, dir, |backup| {
                        saved = true;
                        emit(Event::Backup(backup));
                    })?;
                    needs_backup &= !saved;
                    stale = false;
                    match outcome {
                        Outcome::Done(now) => {
                            known = now;
                            emit(Event::Applied(id, Box::new(known.clone())));
                        }
                        Outcome::Rejected(error, now) => {
                            needs_backup |= error == WriteError::Conflict;
                            known = now;
                            emit(Event::Rejected(id, error, Box::new(known.clone())));
                        }
                    }
                }
                // Um pedido mais novo já traz a cor final, mas não pode deixar de gravar.
                Command::Light { save, .. } if matches!(queue.peek(), Some(Command::Light { save: next, .. }) if *next || !save) =>
                    {}
                Command::Light { id, light, save } => {
                    let now = keyboard.set_light(light, save)?;
                    if now.is_some() {
                        known.light = now;
                    }
                    if save || now.is_none() {
                        emit(Event::Light(id, now));
                    }
                }
                Command::AutoCalibration(on) => {
                    if known.auto_calibration.is_some() {
                        known.auto_calibration = keyboard.set_auto_calibration(on)?.or(known.auto_calibration);
                        emit(Event::AutoCalibration(known.auto_calibration == Some(true)));
                    }
                }
                Command::SelectProfile(profile) if calibrating.is_none() => {
                    keyboard.select_profile(profile)?;
                    known = Snapshot::read(&mut keyboard)?;
                    (stale, needs_backup) = (false, true);
                    show(&known);
                }
                Command::StartCalibration if calibrating.is_none() => {
                    let rest = keyboard.rest_time();
                    if !rest.is_zero() {
                        emit(Event::Calibration(Stage::Rest));
                        keyboard.calibrate(Calibrate::Rest)?;
                        let until = Instant::now() + rest;
                        while !stop.load(Ordering::Relaxed) && Instant::now() < until {
                            thread::sleep(Duration::from_millis(20));
                        }
                    }
                    keyboard.calibrate(Calibrate::Bottom)?;
                    calibrating = Some(Instant::now());
                    emit(Event::Calibration(Stage::Bottom));
                }
                Command::FinishCalibration if calibrating.take().is_some() => {
                    keyboard.calibrate(Calibrate::Save)?;
                    emit(Event::Calibration(Stage::Done));
                }
                Command::CancelCalibration if calibrating.take().is_some() => {
                    keyboard.calibrate(Calibrate::Cancel)?;
                    emit(Event::Calibration(Stage::Cancelled));
                }
                Command::Check => {
                    if let Some(finder) = connector.finder() {
                        emit(Event::Checked(update::check_stock(finder)));
                    }
                }
                Command::Official => fetch(connector, events, backups),
                Command::Install { image, sure } if calibrating.is_none() => {
                    // Uma cópia legível do perfil, para trazer os ajustes depois.
                    if backup::save(backups, &known).is_err() {
                        emit(Event::Updated(image.target(), Err(UpdateError::Backup)));
                        continue;
                    }
                    keyboard.end()?;
                    return Ok(Some((image, sure)));
                }
                Command::Install { .. }
                | Command::SelectProfile(_)
                | Command::StartCalibration
                | Command::FinishCalibration
                | Command::CancelCalibration => {}
            }
        }
        if calibrating.is_some_and(|last| last.elapsed() > CALIBRATION_IDLE) {
            calibrating = None;
            keyboard.calibrate(Calibrate::Save)?;
            emit(Event::Calibration(Stage::Done));
        }
        match keyboard.next_event(&known)? {
            Some(KeyEvent::Depth(key, depth)) => {
                if let Some(last) = &mut calibrating {
                    *last = Instant::now();
                }
                emit(Event::Depth(key, depth));
            }
            Some(KeyEvent::Presses(presses)) => emit(Event::Presses(presses)),
            Some(KeyEvent::CalibrationEnded) => {
                if calibrating.take().is_some() {
                    emit(Event::Calibration(Stage::Cancelled));
                }
            }
            Some(KeyEvent::Changed) => stale = true,
            // Relê só quando o teclado sossega: uma gravação gera vários avisos.
            None if stale && calibrating.is_none() => {
                stale = false;
                let now = Snapshot::read(&mut keyboard)?;
                if now != known {
                    needs_backup = true;
                    known = now;
                    show(&known);
                }
            }
            None => {}
        }
    }
    if calibrating.is_some() {
        keyboard.calibrate(Calibrate::Cancel)?;
    }
    keyboard.end()?;
    Ok(None)
}
