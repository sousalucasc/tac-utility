//! Teclado simulado com as respostas reais, capaz de falhar de propósito.

use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex},
    thread::sleep,
    time::{Duration, Instant},
};

use futures_channel::mpsc::UnboundedReceiver;
use model::{Binding, KeySettings, Layer, Rule, Settings, Socd, KEYS};
use proto_akko::{decode_map, Bank, KeyboardEvent, ProfileIndex, Reply, Request};

use crate::{
    backup, worker, Command, Connection, Connector, Event, Firmware, Link, LinkError, Problem, Snapshot, Stage,
    WriteError,
};

const DUMP: &str = concat!(
    include_str!("../../../../tac75-specs/dados/config-lida-2026-12-24.json"),
    include_str!("../../../../tac75-specs/dados/mapas-lidos-2026-12-24.json")
);

fn replies(key: &str) -> Vec<Reply> {
    let from = DUMP.find(&format!("\"{key}\"")).expect(key) + key.len() + 2;
    DUMP[from..]
        .split('"')
        .filter(|s| s.len() == 128 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .take(8)
        .map(|s| std::array::from_fn(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()))
        .collect()
}

#[derive(Default)]
struct Script {
    sent: Vec<Request>,
    events: VecDeque<KeyboardEvent>,
    /// Consultas até o cabo sair.
    unplug_after: Option<usize>,
    /// Quantas respostas de tabela chegam trocadas.
    corrupt: usize,
    connections: usize,
    /// Memória das tabelas: valores gravados por cima dos lidos.
    written: HashMap<(u8, u8), u16>,
    /// Mapas de teclas gravados: quatro perfis e duas camadas Fn.
    maps: HashMap<usize, Vec<[u8; 4]>>,
    profile: u8,
    /// Troca de perfil pelo teclado depois de tantas gravações de mapa.
    switch_after: Option<usize>,
    /// Tabelas que ignoram a gravação.
    stuck: Option<u8>,
    /// Pacote de gravação que se perde, contando a partir de zero.
    lose: Option<usize>,
    /// Pacotes de gravação que mandaram salvar.
    saves: usize,
}

fn bank_index(bank: Bank) -> usize {
    match bank {
        Bank::Main(p) => p.get() as usize,
        Bank::Fn { second } => 4 + second as usize,
    }
}

impl Script {
    fn map(&self, index: usize) -> Vec<[u8; 4]> {
        let name = ["perfil1", "perfil2", "perfil3", "perfil4", "fn1", "fn2"][index];
        self.maps.get(&index).cloned().unwrap_or_else(|| decode_map(&replies(name)).unwrap())
    }
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<Script>>);

impl Connector for Fake {
    type Keyboard = Fake;
    fn connect(&mut self) -> Result<Fake, LinkError> {
        self.0.lock().unwrap().connections += 1;
        Ok(self.clone())
    }
}

impl Fake {
    fn step(&self, request: Request) -> Result<(), LinkError> {
        let mut s = self.0.lock().unwrap();
        s.sent.push(request);
        match &mut s.unplug_after {
            Some(0) => {
                s.unplug_after = None;
                Err(LinkError::Lost)
            }
            Some(n) => {
                *n -= 1;
                Ok(())
            }
            None => Ok(()),
        }
    }
}

impl Link for Fake {
    fn query(&mut self, request: Request) -> Result<Reply, LinkError> {
        self.step(request)?;
        let key = match request {
            Request::Identity => "0x8F",
            Request::Profile => {
                let mut reply = [0; 64];
                reply[..2].copy_from_slice(&[0x84, self.0.lock().unwrap().profile]);
                return Ok(reply);
            }
            Request::Map { bank, page } => {
                let mut bytes = self.0.lock().unwrap().map(bank_index(bank)).concat();
                bytes.resize(512, 0);
                return Ok(bytes[page as usize * 64..][..64].try_into().unwrap());
            }
            Request::Options => "0x89",
            Request::PollingRate => "0x83",
            Request::Table { table, page } => {
                let mut s = self.0.lock().unwrap();
                if s.corrupt > 0 {
                    s.corrupt -= 1;
                    // Valor diferente a cada vez, como em respostas misturadas.
                    return Ok([s.corrupt as u8; 64]);
                }
                let mut reply = replies(&format!("sub_0x{:02X}", table as u8))[page as usize];
                for ((sub, slot), value) in &s.written {
                    let at = *slot as usize * table.width();
                    if *sub == table as u8 && at / 64 == page as usize {
                        let bytes = value.to_le_bytes();
                        reply[at % 64..at % 64 + table.width()].copy_from_slice(&bytes[..table.width()]);
                    }
                }
                return Ok(reply);
            }
            _ => panic!("não tem resposta"),
        };
        Ok(replies(key)[0])
    }

    fn send(&mut self, request: Request) -> Result<(), LinkError> {
        self.step(request)?;
        let mut s = self.0.lock().unwrap();
        if let Request::SelectProfile(p) = request {
            s.profile = p.get();
            s.events.push_back(KeyboardEvent::ConfigChanged);
        }
        if let Request::CalibrateRest(false) | Request::CalibrateBottom(false) = request {
            s.events.push_back(KeyboardEvent::ConfigChanged);
        }
        if let Request::WriteMap(w) = request {
            // Como no firmware: muda o mapa ativo na memória e salva ele inteiro
            // no banco pedido.
            let active = match w.bank() {
                Bank::Main(_) => s.profile as usize,
                Bank::Fn { .. } => 5,
            };
            let mut map = s.map(active);
            map[w.slot() as usize] = w.config();
            s.maps.insert(active, map.clone());
            s.maps.insert(bank_index(w.bank()), map);
            if w.is_saving() || matches!(w.bank(), Bank::Fn { .. }) {
                s.saves += 1;
                s.events.push_back(KeyboardEvent::ConfigChanged);
            }
            s.switch_after = match s.switch_after {
                Some(1) => {
                    s.profile = 1;
                    None
                }
                n => n.map(|n| n - 1),
            };
        }
        if let Request::Write(w) = request {
            let table = w.field().table() as u8;
            let lost = s.lose == Some(0);
            s.lose = s.lose.and_then(|n| n.checked_sub(1));
            if lost {
                return Ok(());
            }
            if s.stuck != Some(table) {
                s.written.insert((table, w.slot()), w.value());
            }
            if w.is_saving() {
                s.saves += 1;
                s.events.push_back(KeyboardEvent::ConfigChanged);
            }
        }
        Ok(())
    }

    fn next_event(&mut self) -> Result<Option<KeyboardEvent>, LinkError> {
        sleep(Duration::from_millis(1));
        let mut s = self.0.lock().unwrap();
        if s.unplug_after == Some(0) {
            s.unplug_after = None;
            return Err(LinkError::Lost);
        }
        Ok(s.events.pop_front())
    }
}

/// Pasta própria de cada teste, apagada no fim.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("tac75-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Folder(path)
    }

    fn files(&self) -> usize {
        std::fs::read_dir(&self.0).map_or(0, |d| d.count())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn start(fake: &Fake) -> (Connection, UnboundedReceiver<Event>) {
    start_in(fake, PathBuf::from("pasta-que-nao-existe"))
}

fn start_in(fake: &Fake, backups: PathBuf) -> (Connection, UnboundedReceiver<Event>) {
    worker::spawn_with(fake.clone(), Duration::from_millis(5), backups)
}

/// Próximo evento que não seja o aviso de cópia.
fn result(events: &mut UnboundedReceiver<Event>) -> Event {
    loop {
        match next(events) {
            Event::Backup(_) => continue,
            event => return event,
        }
    }
}

fn next(events: &mut UnboundedReceiver<Event>) -> Event {
    let limit = Instant::now() + Duration::from_secs(5);
    while Instant::now() < limit {
        if let Ok(event) = events.try_recv() {
            return event;
        }
        sleep(Duration::from_millis(1));
    }
    panic!("nenhum evento");
}

fn key(label: &str) -> usize {
    KEYS.iter().position(|k| k.label == label).unwrap()
}

#[test]
fn le_a_configuracao_real() {
    let s = Snapshot::read(&mut Fake::default()).unwrap();
    let Firmware::Akko(akko) = &s.firmware else { panic!("firmware errado") };
    assert_eq!((s.version, s.profile.get(), s.polling_hz, akko.switch), (0x0503, 0, 8000, Some(0)));
    let d = s.settings.keys[key("D")];
    assert_eq!((d.actuation, d.rapid_trigger, d.press, d.release), (400, true, 200, 200));
    assert_eq!((d.top_deadzone, d.bottom_deadzone), (0, 300));
    let b = s.settings.keys[key("B")];
    assert_eq!((b.actuation, b.press, b.release, b.split, b.bottom_deadzone), (100, 150, 200, true, 0));
    let a = s.settings.keys[key("A")];
    assert_eq!((a.actuation, a.rapid_trigger, a.top_deadzone), (2000, false, 300));
    assert_eq!(s.settings.keys.iter().filter(|k| k.rapid_trigger).count(), 4);
}

#[test]
fn resposta_misturada_e_relida() {
    let fake = Fake::default();
    fake.0.lock().unwrap().corrupt = 3;
    let good = Snapshot::read(&mut Fake::default()).unwrap();
    assert_eq!(Snapshot::read(&mut fake.clone()).unwrap(), good);
}

#[test]
fn leitura_que_nunca_estabiliza_da_erro() {
    let fake = Fake::default();
    fake.0.lock().unwrap().corrupt = 10_000;
    assert_eq!(Snapshot::read(&mut fake.clone()), Err(Problem::Unstable));
}

#[test]
fn profundidade_ao_vivo_e_encerramento_limpo() {
    let fake = Fake::default();
    let slot = KEYS[key("D")].slot;
    fake.0.lock().unwrap().events = [
        KeyboardEvent::Depth { slot: 11, raw: 5 },
        KeyboardEvent::Depth { slot, raw: 700 },
        KeyboardEvent::Depth { slot, raw: 0 },
    ]
    .into();
    let (connection, mut events) = start(&fake);
    assert!(matches!(next(&mut events), Event::Connected(_)));
    assert_eq!(next(&mut events), Event::Depth(key("D"), 3500), "a posição 11 não tem tecla");
    assert_eq!(next(&mut events), Event::Depth(key("D"), 0));
    drop(connection);
    let sent = &fake.0.lock().unwrap().sent;
    assert_eq!(sent.last(), Some(&Request::DepthEvents(false)));
}

#[test]
fn reconecta_depois_que_o_cabo_sai() {
    let fake = Fake::default();
    let (_connection, mut events) = start(&fake);
    assert!(matches!(next(&mut events), Event::Connected(_)));
    fake.0.lock().unwrap().unplug_after = Some(0);
    assert_eq!(next(&mut events), Event::Disconnected(Problem::Link(LinkError::Lost)));
    assert!(matches!(next(&mut events), Event::Connected(_)));
    assert_eq!(fake.0.lock().unwrap().connections, 2);
}

#[test]
fn cabo_sai_no_meio_da_leitura() {
    let fake = Fake::default();
    fake.0.lock().unwrap().unplug_after = Some(12);
    let (_connection, mut events) = start(&fake);
    assert_eq!(next(&mut events), Event::Disconnected(Problem::Link(LinkError::Lost)));
    assert!(matches!(next(&mut events), Event::Connected(_)));
}

/// Só ler e ligar a profundidade: sem pedido, nada é gravado.
#[test]
fn sem_pedido_so_le() {
    let fake = Fake::default();
    let (connection, mut events) = start(&fake);
    next(&mut events);
    drop(connection);
    for request in &fake.0.lock().unwrap().sent {
        let command = request.encode()[1];
        assert!(command == 0x1B || matches!(command, 0x83 | 0x84 | 0x89 | 0x8A | 0x8F | 0x90 | 0xE5), "{command:#04x}");
    }
}

#[test]
fn rele_uma_vez_quando_a_configuracao_muda() {
    let fake = Fake::default();
    let (connection, mut events) = start(&fake);
    assert!(matches!(next(&mut events), Event::Connected(_)));
    let identities = || fake.0.lock().unwrap().sent.iter().filter(|r| **r == Request::Identity).count();
    let before = identities();
    {
        let mut s = fake.0.lock().unwrap();
        s.written.insert((0, KEYS[key("D")].slot), 100);
        s.events = [KeyboardEvent::ConfigChanged; 5].into();
    }
    assert!(matches!(next(&mut events), Event::Connected(_)));
    sleep(Duration::from_millis(30));
    drop(connection);
    assert_eq!(identities() - before, 2, "duas leituras iguais, uma vez só");
}

fn edited(edit: impl FnOnce(&mut KeySettings)) -> (Settings, Settings) {
    let original = Snapshot::read(&mut Fake::default()).unwrap().settings;
    let mut target = original.clone();
    edit(&mut target.keys[key("Ins")]);
    (original, target)
}

#[test]
fn grava_so_o_que_mudou_e_volta_ao_original() {
    let (fake, folder) = (Fake::default(), Folder::new("volta"));
    let (original, target) = edited(|k| {
        (k.actuation, k.top_deadzone, k.bottom_deadzone) = (1500, 200, 400);
        k.set_rapid_trigger(true);
    });
    let (connection, mut events) = start_in(&fake, folder.0.clone());
    assert!(matches!(next(&mut events), Event::Connected(_)));

    connection.writer().apply(1, target.clone());
    let Event::Applied(1, now) = result(&mut events) else { panic!("não gravou") };
    assert!(now.matches(&target));
    let slots: Vec<u8> = fake.0.lock().unwrap().written.keys().map(|(_, slot)| *slot).collect();
    assert_eq!(slots.len(), 6);
    assert!(slots.iter().all(|s| *s == KEYS[key("Ins")].slot), "mexeu em outra tecla");
    assert_eq!(fake.0.lock().unwrap().saves, 1, "só o último pacote salva");

    connection.writer().apply(2, original.clone());
    let Event::Applied(2, now) = result(&mut events) else { panic!("não voltou") };
    assert_eq!(*now, Snapshot::read(&mut Fake::default()).unwrap());
    assert_eq!(folder.files(), 1, "uma cópia por sessão, feita antes da primeira gravação");
    let copy = backup::latest(&folder.0, &Snapshot::example(original.clone())).unwrap();
    assert_eq!(*copy.settings, original);
}

#[test]
fn a_propria_gravacao_nao_parece_mudanca_de_fora() {
    let (fake, folder) = (Fake::default(), Folder::new("propria"));
    let (_, target) = edited(|k| k.actuation = 1500);
    let (connection, mut events) = start_in(&fake, folder.0.clone());
    next(&mut events);
    connection.writer().apply(1, target.clone());
    assert!(matches!(result(&mut events), Event::Applied(1, _)));
    fake.0.lock().unwrap().events.push_back(KeyboardEvent::ConfigChanged);
    sleep(Duration::from_millis(60));
    assert!(events.try_recv().is_err(), "nada de novo para avisar");
}

#[test]
fn sem_copia_nao_grava() {
    let (fake, folder) = (Fake::default(), Folder::new("semcopia"));
    std::fs::write(&folder.0, "um arquivo no lugar da pasta").unwrap();
    let (_, target) = edited(|k| k.actuation = 1500);
    let (connection, mut events) = start_in(&fake, folder.0.clone());
    next(&mut events);
    connection.writer().apply(1, target.clone());
    assert!(matches!(result(&mut events), Event::Rejected(1, WriteError::Backup, _)));
    assert!(fake.0.lock().unwrap().written.is_empty());
    drop(connection);
    std::fs::remove_file(&folder.0).unwrap();
}

#[test]
fn mudanca_por_fora_nao_e_atropelada() {
    let (fake, folder) = (Fake::default(), Folder::new("conflito"));
    let (_, target) = edited(|k| k.actuation = 1500);
    let (connection, mut events) = start_in(&fake, folder.0.clone());
    next(&mut events);
    // Outro programa muda a tecla D sem avisar.
    fake.0.lock().unwrap().written.insert((0, KEYS[key("D")].slot), 100);
    connection.writer().apply(1, target.clone());
    let Event::Rejected(1, WriteError::Conflict, now) = result(&mut events) else { panic!("gravou por cima") };
    assert_eq!(now.settings.keys[key("D")].actuation, 500);
    assert_eq!(fake.0.lock().unwrap().saves, 0);
}

#[test]
fn valor_que_nao_pega_e_desfeito() {
    let (fake, folder) = (Fake::default(), Folder::new("preso"));
    fake.0.lock().unwrap().stuck = Some(6);
    let (original, target) = edited(|k| (k.actuation, k.bottom_deadzone) = (1500, 500));
    let (connection, mut events) = start_in(&fake, folder.0.clone());
    next(&mut events);
    connection.writer().apply(1, target.clone());
    let Event::Rejected(1, WriteError::Mismatch { restored: true }, now) = result(&mut events) else {
        panic!("não desfez")
    };
    assert!(now.matches(&original));
}

#[test]
fn valor_invalido_nao_sai_do_app() {
    let (fake, folder) = (Fake::default(), Folder::new("invalido"));
    let (_, target) = edited(|k| k.actuation = 3900);
    let (connection, mut events) = start_in(&fake, folder.0.clone());
    next(&mut events);
    connection.writer().apply(1, target.clone());
    assert!(matches!(result(&mut events), Event::Rejected(1, WriteError::Invalid, _)));
    assert!(fake.0.lock().unwrap().written.is_empty());
}

#[test]
fn cabo_sai_antes_de_salvar() {
    let (fake, folder) = (Fake::default(), Folder::new("cabo"));
    let (_, target) = edited(|k| (k.actuation, k.top_deadzone, k.bottom_deadzone) = (1500, 200, 400));
    let known = Snapshot::read(&mut fake.clone()).unwrap();
    let reads = fake.0.lock().unwrap().sent.len();
    // `known` levou duas leituras. A de conferência é uma só; depois dela, o
    // cabo sai no segundo pacote.
    fake.0.lock().unwrap().unplug_after = Some(reads / 2 + 1);
    let end = crate::write::apply(&mut fake.clone(), &known, &target, Some(&folder.0), |_| {});
    assert!(matches!(end, Err(Problem::Link(LinkError::Lost))));
    let s = fake.0.lock().unwrap();
    assert_eq!((s.saves, s.written.len()), (0, 1), "nada foi mandado para a memória permanente");
    assert_eq!(folder.files(), 1);
}

#[test]
fn pedidos_seguidos_ficam_com_o_ultimo() {
    let (fake, folder) = (Fake::default(), Folder::new("ultimo"));
    let (connection, mut events) = start_in(&fake, folder.0.clone());
    next(&mut events);
    for id in 1..=20 {
        connection.writer().apply(id, edited(|k| k.actuation = 1000 + 10 * id as u16).1);
    }
    loop {
        if let Event::Applied(20, now) = result(&mut events) {
            assert_eq!(now.settings.keys[key("Ins")].actuation, 1200);
            break;
        }
    }
    assert!(fake.0.lock().unwrap().saves < 20);
}

#[test]
fn copia_estragada_e_ignorada() {
    let folder = Folder::new("estragada");
    let snapshot = Snapshot::read(&mut Fake::default()).unwrap();
    let good = backup::save(&folder.0, &snapshot).unwrap();
    let text = std::fs::read_to_string(&good.path).unwrap();
    let cut: String = text.lines().take(40).map(|l| format!("{l}\n")).collect();
    std::fs::write(folder.0.join("perfil1-9999.csv"), cut).unwrap();
    assert_eq!(backup::latest(&folder.0, &snapshot), Some(good));
    let mut other = snapshot;
    other.profile = ProfileIndex::new(1).unwrap();
    assert_eq!(backup::latest(&folder.0, &other), None, "cópia de outro perfil não serve");
}

#[test]
fn pacote_perdido_e_reenviado() {
    // Perde cada um dos seis pacotes, inclusive o que manda salvar.
    for lost in 0..6 {
        let (fake, folder) = (Fake::default(), Folder::new(&format!("perdido{lost}")));
        fake.0.lock().unwrap().lose = Some(lost);
        let (_, target) = edited(|k| {
            (k.actuation, k.top_deadzone, k.bottom_deadzone) = (1500, 200, 400);
            k.set_rapid_trigger(true);
        });
        let known = Snapshot::read(&mut fake.clone()).unwrap();
        let end = crate::write::apply(&mut fake.clone(), &known, &target, Some(&folder.0), |_| {});
        let Ok(crate::write::Outcome::Done(now)) = end else { panic!("pacote {lost}") };
        assert!(now.matches(&target));
        assert!(fake.0.lock().unwrap().saves >= 1);
    }
}

fn remap(settings: &mut Settings, layer: Layer, label: &str, binding: Binding) {
    settings.map_mut(layer)[key(label)] = binding;
}

#[test]
fn remapeia_e_volta_sem_mexer_nos_outros_perfis() {
    let (fake, folder) = (Fake::default(), Folder::new("mapa"));
    let untouched: Vec<_> = (0..5).map(|i| fake.0.lock().unwrap().map(i)).collect();
    let (original, mut target) = edited(|_| {});
    remap(&mut target, Layer::Main, "Ins", Binding([0, 0, 70, 0]));
    remap(&mut target, Layer::Main, "Caps", Binding([0, 0, 224, 0]));
    remap(&mut target, Layer::Fn, "Ins", Binding([3, 0, 0xCD, 0]));
    let (connection, mut events) = start_in(&fake, folder.0.clone());
    next(&mut events);
    connection.writer().apply(1, target.clone());
    let Event::Applied(1, now) = result(&mut events) else { panic!("não gravou") };
    assert_eq!(now.settings, target);
    for (i, map) in untouched.iter().enumerate().skip(1) {
        assert_eq!(&fake.0.lock().unwrap().map(i), map, "banco {i}");
    }
    connection.writer().apply(2, original.clone());
    let Event::Applied(2, now) = result(&mut events) else { panic!("não voltou") };
    assert_eq!(now.settings, original);
}

#[test]
fn troca_de_perfil_no_meio_nao_copia_mapas() {
    let (fake, folder) = (Fake::default(), Folder::new("troca"));
    let (_, mut target) = edited(|_| {});
    for label in ["Ins", "Home", "PgUp", "PgDn", "End"] {
        remap(&mut target, Layer::Main, label, Binding([0, 0, 70, 0]));
    }
    let second = fake.0.lock().unwrap().map(1);
    let (connection, mut events) = start_in(&fake, folder.0.clone());
    next(&mut events);
    fake.0.lock().unwrap().switch_after = Some(2);
    connection.writer().apply(1, target);
    let Event::Rejected(1, WriteError::Conflict, now) = result(&mut events) else { panic!("não percebeu") };
    assert_eq!(now.profile.get(), 1);
    assert_eq!(fake.0.lock().unwrap().map(1), second, "o perfil 2 continua como estava");
}

#[test]
fn seleciona_perfil() {
    let fake = Fake::default();
    let (connection, mut events) = start(&fake);
    next(&mut events);
    connection.writer().send(Command::SelectProfile(ProfileIndex::new(2).unwrap()));
    let Event::Connected(now) = result(&mut events) else { panic!("não trocou") };
    assert_eq!(now.profile.get(), 2);
    sleep(Duration::from_millis(60));
    assert!(events.try_recv().is_err(), "a própria troca não parece mudança de fora");
}

fn calibration_requests(fake: &Fake) -> Vec<Request> {
    let sent = &fake.0.lock().unwrap().sent;
    sent.iter().copied().filter(|r| matches!(r, Request::CalibrateRest(_) | Request::CalibrateBottom(_))).collect()
}

const FULL_CALIBRATION: [Request; 4] = [
    Request::CalibrateRest(true),
    Request::CalibrateRest(false),
    Request::CalibrateBottom(true),
    Request::CalibrateBottom(false),
];

#[test]
fn calibracao_completa() {
    let fake = Fake::default();
    let (connection, mut events) = start(&fake);
    next(&mut events);
    connection.writer().send(Command::StartCalibration);
    assert_eq!(next(&mut events), Event::Calibration(Stage::Rest));
    assert_eq!(next(&mut events), Event::Calibration(Stage::Bottom));
    // Ajustar durante a calibração não é permitido.
    connection.writer().apply(1, edited(|k| k.actuation = 1000).1);
    assert!(matches!(next(&mut events), Event::Rejected(1, WriteError::Conflict, _)));
    connection.writer().send(Command::StartCalibration);
    connection.writer().send(Command::FinishCalibration);
    assert_eq!(result(&mut events), Event::Calibration(Stage::Done));
    connection.writer().send(Command::FinishCalibration);
    drop(connection);
    assert_eq!(calibration_requests(&fake), FULL_CALIBRATION);
}

#[test]
fn fechar_o_app_devolve_o_teclado() {
    let fake = Fake::default();
    let (connection, mut events) = start(&fake);
    next(&mut events);
    connection.writer().send(Command::StartCalibration);
    next(&mut events);
    drop(connection);
    let sent = calibration_requests(&fake);
    assert_eq!(sent.last(), Some(&Request::CalibrateBottom(false)), "o teclado não pode ficar mudo");
    assert_eq!(sent, FULL_CALIBRATION);
}

#[test]
fn copia_antiga_sem_mapas_ainda_serve() {
    let folder = Folder::new("antiga");
    let snapshot = Snapshot::read(&mut Fake::default()).unwrap();
    let new = backup::save(&folder.0, &snapshot).unwrap();
    let text = std::fs::read_to_string(&new.path).unwrap();
    std::fs::remove_file(&new.path).unwrap();
    let old = folder.0.join("perfil1-2026-12-24-143228utc-00.csv");
    std::fs::write(&old, text.split("camada,").next().unwrap()).unwrap();
    assert_eq!(backup::load(&old, None), None, "sem os mapas, precisa dos atuais");
    assert_eq!(*backup::latest(&folder.0, &snapshot).unwrap().settings, snapshot.settings);
}

#[test]
fn cinco_centesimos_so_onde_o_firmware_aguenta() {
    let folder = Folder::new("fino");
    let mut settings = Settings::default();
    let d = key("D");
    settings.keys[d] = KeySettings { actuation: 50, rapid_trigger: true, press: 50, release: 50, ..Default::default() };
    let file = backup::export(&folder.0, "fino", &settings, true).unwrap();
    // O TEC 0.7 gravava 2 nas teclas do Direct Trigger. Viram Rapid Trigger.
    let text = std::fs::read_to_string(&file.path).unwrap();
    assert!(text.contains(",50,1,50,50,"));
    std::fs::write(&file.path, text.replace(",50,1,50,50,", ",50,2,50,50,")).unwrap();
    let read = backup::load(&file.path, None).unwrap().settings;
    assert!(read.same_as(&settings));

    let mut now = Snapshot::example_own(Settings::default());
    let steps = |k: KeySettings| (k.rapid_trigger, k.actuation, k.press, k.release);
    assert_eq!(steps(now.accept(*read.clone()).keys[d]), (true, 50, 50, 50));
    now.version = 0x0210;
    assert_eq!(steps(now.accept(*read.clone()).keys[d]), (true, 100, 100, 100));
    assert_eq!(steps(Snapshot::example(Settings::default()).accept(*read).keys[d]), (true, 100, 100, 100));
}

#[test]
fn pares_de_socd_vao_para_o_arquivo() {
    let folder = Folder::new("socd");
    let pair = |a, b, rule| Socd { keys: [key(a), key(b)], rule };
    let with = Settings { socd: vec![pair("A", "D", Rule::Last), pair("W", "S", Rule::Deepest)], ..Default::default() };
    let load = |file: &backup::Backup, current| backup::load(&file.path, current).unwrap().settings.socd;
    let file = backup::export(&folder.0, "pares", &with, true).unwrap();
    assert_eq!(load(&file, None), with.socd);
    // Um perfil sem pares tira os que houver; um arquivo antigo deixa como está.
    let none = backup::export(&folder.0, "sem", &Settings::default(), true).unwrap();
    assert_eq!(load(&none, Some(&with)), []);
    let text = std::fs::read_to_string(&none.path).unwrap();
    std::fs::write(&none.path, text.split("socd,").next().unwrap()).unwrap();
    assert_eq!(load(&none, Some(&with)), with.socd);
    let bad = std::fs::read_to_string(&file.path).unwrap() + "0,9,33\n";
    std::fs::write(&file.path, bad).unwrap();
    assert_eq!(backup::load(&file.path, None), None, "a tecla A em dois pares");

    let mut now = Snapshot::example_own(with.clone());
    assert_eq!((now.settings.socd.len(), now.changes_to(&now.settings)), (2, Some(0)));
    let without = Settings { socd: Vec::new(), ..now.settings.clone() };
    assert_eq!(now.changes_to(&without), Some(2));
    now.version = 0x0200;
    assert_eq!(now.accept(with.clone()).socd, []);
    assert_eq!(now.changes_to(&Settings { socd: with.socd.clone(), ..without }), None);
    assert_eq!(Snapshot::example(with.clone()).accept(with).socd, []);
}

#[test]
fn a_pasta_do_nome_antigo_vem_junto() {
    let documents = Folder::new("nome");
    let (old, new) = (documents.0.join("TAC75 Config"), documents.0.join("TEC"));
    assert_eq!(backup::dir_in(&documents.0), new, "quem nunca usou começa na nova");
    std::fs::create_dir_all(old.join("copias")).unwrap();
    std::fs::write(old.join("copias/a.csv"), "x").unwrap();
    assert_eq!(backup::dir_in(&documents.0), old, "se não der para mover, vale a antiga");
    backup::move_dir_in(&documents.0);
    assert_eq!(backup::dir_in(&documents.0), new);
    assert_eq!(std::fs::read_to_string(new.join("copias/a.csv")).unwrap(), "x");
    // Um app antigo aberto depois recria a dele. Nada é escrito por cima.
    std::fs::create_dir_all(&old).unwrap();
    backup::move_dir_in(&documents.0);
    assert!(old.exists() && new.join("copias/a.csv").exists());
}

#[test]
fn exporta_com_nome_seguro() {
    let folder = Folder::new("exporta");
    let mut settings = Settings::default();
    settings.keys[key("A")].split = true;
    let a = backup::export(&folder.0, "../Jogo: CS\\2", &settings, true).unwrap();
    assert_eq!(a.path, folder.0.join("___Jogo_ CS_2.csv"));
    let b = backup::export(&folder.0, "../Jogo: CS\\2", &settings, true).unwrap();
    assert_ne!(a.path, b.path, "não escreve por cima");
    assert!(b.settings.same_as(&settings));
}
