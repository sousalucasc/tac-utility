//! O app contra o binário real do firmware próprio, no teclado virtual de
//! `firmware/testes`. Precisa do firmware compilado, então só roda a pedido:
//!
//! `cargo test -p device -- --ignored`

use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command as Process, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use futures_channel::mpsc::UnboundedReceiver;
use model::{Binding, KeySettings, Layer, Light, Rule, Settings, Socd, KEYS};
use proto_hmk::{position, Reply, Request};

use crate::{
    update::{self, BootLink, Finder, Found, Image, Step, Stock, Target, UpdateError, STOCK_MEMORY},
    worker, Command, Connection, Connector, Event, Exchange, Firmware, LinkError, Own, ProfileIndex, Snapshot, Stage,
    WriteError,
};

const GONE: Reply = [0xEE; 64];

struct Board {
    process: Child,
    input: ChildStdin,
    output: ChildStdout,
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[derive(Clone)]
struct Virtual(Arc<Mutex<Board>>);

impl Virtual {
    fn new() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let mut process = Process::new(root.join(".ferramentas/venv/Scripts/python.exe"))
            .arg("servidor.py")
            .current_dir(root.join("firmware/testes"))
            .env("PYTHONUTF8", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("teclado virtual: ver firmware/README.md");
        let (input, output) = (process.stdin.take().unwrap(), process.stdout.take().unwrap());
        Virtual(Arc::new(Mutex::new(Board { process, input, output })))
    }

    /// `kind` diz para quem é a mensagem: ver `servidor.py`.
    fn talk(&self, kind: u8, message: &[u8]) -> Reply {
        let mut board = self.0.lock().unwrap();
        let mut packet = [0; 65];
        packet[0] = kind;
        packet[1..=message.len()].copy_from_slice(message);
        board.input.write_all(&packet).unwrap();
        board.input.flush().unwrap();
        let mut reply = [0; 64];
        board.output.read_exact(&mut reply).expect("o teclado virtual caiu");
        reply
    }

    /// Põe a tecla em uma profundidade, em unidades do sensor. O fundo é 650.
    fn hold(&self, label: &str, reading: u16) {
        let [lo, hi] = reading.to_le_bytes();
        self.talk(b'C', &[0xF0, position(key(label)), lo, hi]);
    }

    fn wait(&self, ms: u16) {
        let [lo, hi] = ms.to_le_bytes();
        self.talk(b'C', &[0xF2, lo, hi]);
    }

    fn press(&self, label: &str, peak: u16, settled: u16) {
        self.hold(label, peak);
        self.wait(8);
        self.hold(label, settled);
        self.wait(100);
        self.hold(label, 0);
        self.wait(40);
    }

    fn is_updating(&self) -> bool {
        self.talk(b'C', &[0xF3])[0] == 1
    }

    /// O bootloader ligou a 5.02.
    fn has_akko(&self) -> bool {
        self.talk(b'C', &[0xF3])[0] == 2
    }

    fn power_cycle(&self) {
        self.talk(b'C', &[0xF1]);
    }

    fn read(&self) -> Snapshot {
        Snapshot::read(&mut Own::new(self.clone())).unwrap()
    }
}

impl Exchange for Virtual {
    fn exchange(&mut self, request: &Request) -> Result<Reply, LinkError> {
        match self.talk(b'X', &request.encode()[1..]) {
            GONE => Err(LinkError::Lost),
            reply => Ok(reply),
        }
    }
}

impl Connector for Virtual {
    type Keyboard = Own<Virtual>;
    fn connect(&mut self) -> Result<Own<Virtual>, LinkError> {
        if self.is_updating() {
            return Err(LinkError::Updating);
        }
        Ok(Own::new(self.clone()))
    }

    fn finder(&mut self) -> Option<&mut dyn Finder> {
        Some(self)
    }
}

impl Finder for Virtual {
    fn find(&mut self) -> Result<Found, LinkError> {
        Ok(match (self.is_updating(), self.has_akko()) {
            (true, _) => Found::Updating(Box::new(self.clone())),
            (_, true) => Found::Stock(Box::new(FakeStock(self.clone(), akko_memory(), Arc::default(), 0x0502))),
            _ => Found::Own(Box::new(self.clone())),
        })
    }

    fn is_busy(&mut self) -> bool {
        false
    }

    fn official(&mut self) -> Option<Vec<u8>> {
        Some(served())
    }
}

/// O que o servidor da Akko manda: a 5.02 compactada.
fn served() -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    std::fs::read(root.join("tac75-specs/firmware-oficial/2782_v502.deflate")).unwrap()
}

/// A memória de ajustes da Akko, com a calibração do autor.
fn akko_memory() -> Vec<u8> {
    let (rest, bottom) = update::tests::author_tables();
    let mut memory = vec![0xFF; update::FLASH_END - STOCK_MEMORY];
    memory[0x9800..0xA000].copy_from_slice(&rest);
    memory[0xA000..0xA800].copy_from_slice(&bottom);
    memory
}

impl BootLink for Virtual {
    fn send(&mut self, packet: &[u8; 64]) -> Result<(), LinkError> {
        match self.talk(b'S', packet) {
            GONE => Err(LinkError::Lost),
            _ => Ok(()),
        }
    }

    fn reply(&mut self) -> Result<[u8; 64], LinkError> {
        Ok(self.talk(b'G', &[]))
    }
}

/// O mesmo teclado, antes: com o firmware da Akko.
struct FromAkko {
    board: Virtual,
    memory: Vec<u8>,
    entered: Arc<Mutex<bool>>,
    version: u16,
    internet: bool,
}

impl FromAkko {
    fn new(board: &Virtual) -> Self {
        FromAkko {
            board: board.clone(),
            memory: akko_memory(),
            entered: Arc::default(),
            version: 0x0503,
            internet: true,
        }
    }
}

struct FakeStock(Virtual, Vec<u8>, Arc<Mutex<bool>>, u16);

impl Stock for FakeStock {
    fn version(&mut self) -> Result<u16, LinkError> {
        Ok(self.3)
    }

    fn read(&mut self, range: std::ops::Range<usize>) -> Result<Vec<u8>, LinkError> {
        Ok(self.1[range.start - STOCK_MEMORY..range.end - STOCK_MEMORY].to_vec())
    }

    fn enter_update(&mut self) -> Result<(), LinkError> {
        *self.2.lock().unwrap() = true;
        self.0.talk(b'C', &[0xF4]);
        Err(LinkError::Lost)
    }
}

impl Finder for FromAkko {
    fn find(&mut self) -> Result<Found, LinkError> {
        if *self.entered.lock().unwrap() {
            return self.board.find();
        }
        let stock = FakeStock(self.board.clone(), self.memory.clone(), self.entered.clone(), self.version);
        Ok(Found::Stock(Box::new(stock)))
    }

    fn is_busy(&mut self) -> bool {
        false
    }

    fn official(&mut self) -> Option<Vec<u8>> {
        self.internet.then(served)
    }
}

fn key(label: &str) -> usize {
    KEYS.iter().position(|k| k.label == label).unwrap()
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct App {
    connection: Option<Connection>,
    events: UnboundedReceiver<Event>,
    _folder: Folder,
}

impl App {
    fn open(board: &Virtual, name: &str) -> (Self, Snapshot) {
        let folder = Folder(std::env::temp_dir().join(format!("tac75-virtual-{}-{name}", std::process::id())));
        let (connection, events) = worker::spawn_with(board.clone(), Duration::from_millis(5), folder.0.clone());
        let mut app = App { connection: Some(connection), events, _folder: folder };
        let snapshot = app.until(|e| match e {
            Event::Connected(s) => Some(*s),
            _ => None,
        });
        (app, snapshot)
    }

    fn send(&self, command: Command) {
        self.connection.as_ref().unwrap().writer().send(command);
    }

    fn until<T>(&mut self, mut pick: impl FnMut(Event) -> Option<T>) -> T {
        let limit = Instant::now() + Duration::from_secs(30);
        while Instant::now() < limit {
            match self.events.try_recv() {
                Ok(event) => {
                    if let Some(found) = pick(event) {
                        return found;
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(1)),
            }
        }
        panic!("o evento esperado não veio");
    }

    fn apply(&mut self, id: u64, settings: &Settings) -> Result<Snapshot, WriteError> {
        self.connection.as_ref().unwrap().writer().apply(id, settings.clone());
        self.until(|e| match e {
            Event::Applied(n, now) if n == id => Some(Ok(*now)),
            Event::Rejected(n, error, _) if n == id => Some(Err(error)),
            _ => None,
        })
    }
}

#[test]
#[ignore = "usa o firmware compilado"]
fn le_o_firmware_de_fabrica_e_aprova() {
    let board = Virtual::new();
    let s = board.read();
    assert_eq!((s.version, s.profile.get(), s.polling_hz), (crate::update::Image::OWN_VERSION, 0, 8000));
    assert_eq!(s.firmware, Firmware::Own { confirmed: false });
    for layer in Layer::ALL {
        let (map, factory) = (s.settings.map(layer), s.factory(layer));
        for (i, k) in KEYS.iter().enumerate() {
            assert_eq!(map[i], factory[i], "{layer:?} {}", k.label);
        }
    }
    assert!(s.settings.keys.iter().all(|k| *k == KeySettings { bottom_deadzone: 150, ..Default::default() }));

    drop(App::open(&board, "aprova"));
    board.power_cycle();
    assert_eq!(board.read().firmware, Firmware::Own { confirmed: true }, "o app aprova depois de ler");
}

#[test]
#[ignore = "usa o firmware compilado"]
fn grava_no_perfil_ativo_e_sobrevive_ao_desligar() {
    let board = Virtual::new();
    let (mut app, first) = App::open(&board, "grava");
    app.send(Command::SelectProfile(ProfileIndex::new(2).unwrap()));
    let third = app.until(|e| match e {
        Event::Connected(s) => Some(*s),
        _ => None,
    });
    assert_eq!(third.profile.get(), 2);

    let mut target = third.settings.clone();
    for (i, k) in target.keys.iter_mut().enumerate() {
        k.actuation = 300 + 10 * i as u16;
        k.set_rapid_trigger(i % 2 == 0);
        (k.press, k.release, k.split) = (50, 150 + i as u16, true);
        k.continuous = i % 3 == 0;
        k.set_switch((i % model::SWITCHES.len()) as u8, 50 * (i as u16 % 4));
    }
    target.main[key("Caps")] = target.main[key("L-Ctrl")];
    target.fn_layer[key("Ins")] = Binding([3, 0, 0xCD, 0]);
    target.fn_layer[key("A")] = Binding([1, 0, 240, 0]);
    let now = app.apply(1, &target).expect("grava tudo");
    assert!(now.settings.same_as(&target));

    // O Caps agora é Ctrl de verdade, no firmware.
    drop(app);
    board.power_cycle();
    let after = board.read();
    assert_eq!(after.profile.get(), 2, "o perfil ativo também é salvo");
    assert!(after.settings.same_as(&target));
    Own::new(board.clone()).select(0);
    assert!(board.read().settings.same_as(&first.settings), "o perfil 1 não mudou");
}

#[test]
#[ignore = "usa o firmware compilado"]
fn pares_de_socd_no_teclado() {
    let board = Virtual::new();
    // Uma função que o app não edita ocupa o segundo lugar.
    let mut other = [0; proto_hmk::SLOT_SIZE];
    other[..5].copy_from_slice(&[0, position(key("Caps")), 4, 7, 200]);
    let foreign = Request::SetAdvanced { profile: 0, slot: 1, raw: other };
    assert!(foreign.accepted(&board.talk(b'X', &foreign.encode()[1..])));

    let (mut app, first) = App::open(&board, "socd");
    assert!(first.has_socd() && first.settings.socd.is_empty());
    // Dezesseis lugares, um deles ocupado.
    let pairs: Vec<Socd> = (0..15).map(|n| Socd { keys: [2 * n, 2 * n + 1], rule: Rule::ALL[n % 5] }).collect();
    let target = Settings { socd: pairs.clone(), ..first.settings.clone() };
    assert_eq!(app.apply(1, &target).expect("grava os pares").settings.socd, pairs);
    let mut many = target.clone();
    many.socd.push(Socd { keys: [40, 41], rule: Rule::Last });
    assert_eq!(app.apply(2, &many), Err(WriteError::Invalid), "não cabe");
    let mut twice = first.settings.clone();
    twice.socd = vec![pairs[0], Socd { keys: [0, 9], rule: Rule::Last }];
    assert_eq!(app.apply(3, &twice), Err(WriteError::Invalid), "a mesma tecla em dois");

    // Tirar o do meio, e o que sobra continua depois de desligar.
    let mut fewer = target.clone();
    fewer.socd.remove(7);
    assert_eq!(app.apply(4, &fewer).unwrap().settings.socd, fewer.socd);
    drop(app);
    board.power_cycle();
    let after = board.read();
    assert!(after.settings.same_as(&fewer));
    assert_eq!(after.slots[1], other, "a outra função não mudou");
    Own::new(board.clone()).select(1);
    assert!(board.read().settings.socd.is_empty(), "só neste perfil");
}

#[test]
#[ignore = "usa o firmware compilado"]
fn recusa_antes_de_gravar() {
    let board = Virtual::new();
    let (mut app, first) = App::open(&board, "recusa");
    let mut bad = first.settings.clone();
    bad.keys[key("D")].actuation = 3900;
    assert_eq!(app.apply(1, &bad), Err(WriteError::Invalid));
    let mut bad = first.settings.clone();
    bad.keys[key("D")].spacer = 3000;
    assert_eq!(app.apply(3, &bad), Err(WriteError::Invalid), "não sobraria curso");
    let mut bad = first.settings.clone();
    bad.main[key("D")] = Binding([13, 2, 1, 0]);
    assert_eq!(app.apply(2, &bad), Err(WriteError::Invalid), "este firmware não tem luzes");
    drop(app);
    assert_eq!(board.read().settings, first.settings);
}

#[test]
#[ignore = "usa o firmware compilado"]
fn calibracao_guiada_e_profundidade() {
    let board = Virtual::new();
    let (mut app, _) = App::open(&board, "calibra");
    app.send(Command::StartCalibration);
    app.until(|e| (e == Event::Calibration(Stage::Bottom)).then_some(()));
    board.press("M", 350, 350);
    board.press("M", 690, 620);
    let presses = app.until(|e| match e {
        Event::Presses(p) if p[key("M")] == proto_hmk::PRESSES => Some(p),
        _ => None,
    });
    assert_eq!(presses.iter().map(|p| *p as u32).sum::<u32>(), 1, "só a M, e só o aperto completo");
    app.send(Command::FinishCalibration);
    app.until(|e| (e == Event::Calibration(Stage::Done)).then_some(()));

    // Batida forte e tecla assentada: no app, sempre 4,00 mm.
    board.hold("M", 720);
    board.wait(30);
    board.hold("M", 618);
    board.wait(60);
    app.until(|e| (e == Event::Depth(key("M"), 4000)).then_some(()));
    std::thread::sleep(Duration::from_millis(400));
    while let Ok(event) = app.events.try_recv() {
        assert!(!matches!(event, Event::Depth(..)), "o valor não pode sair do fundo: {event:?}");
    }
}

#[test]
#[ignore = "usa o firmware compilado"]
fn cancelar_ou_fechar_mantem_a_calibracao_antiga() {
    let board = Virtual::new();
    for close in [false, true] {
        let (mut app, _) = App::open(&board, if close { "fecha" } else { "cancela" });
        app.send(Command::StartCalibration);
        app.until(|e| (e == Event::Calibration(Stage::Bottom)).then_some(()));
        (0..3).for_each(|_| board.press("M", 500, 500));
        if !close {
            app.send(Command::CancelCalibration);
            app.until(|e| (e == Event::Calibration(Stage::Cancelled)).then_some(()));
        }
        app.connection = None;
        // Com o fundo antigo, de 650, este aperto não chega ao fim.
        board.hold("M", 500);
        board.wait(60);
        let from = position(key("M"));
        let depth = proto_hmk::depths(&board.talk(b'X', &Request::Depths { from }.encode()[1..]))[0];
        assert!((2500..3900).contains(&depth), "{depth}");
        let refused = board.talk(b'X', &Request::CalibrationStatus.encode()[1..]);
        assert!(proto_hmk::refused(&refused), "a calibração não pode continuar ligada");
        board.hold("M", 0);
        board.wait(60);
    }
}

#[test]
#[ignore = "usa o firmware compilado"]
fn atalho_do_teclado_troca_o_perfil_no_app() {
    let board = Virtual::new();
    let (mut app, _) = App::open(&board, "atalho");
    board.hold("Fn", 650);
    board.wait(30);
    board.hold("F10", 650);
    board.wait(30);
    let profile = app.until(|e| match e {
        Event::Connected(s) => Some(s.profile.get()),
        _ => None,
    });
    assert_eq!(profile, 1);
}

impl Own<Virtual> {
    fn select(mut self, profile: u8) {
        crate::Keyboard::select_profile(&mut self, ProfileIndex::new(profile).unwrap()).unwrap();
    }
}

fn folder(name: &str) -> Folder {
    Folder(std::env::temp_dir().join(format!("tac75-troca-{}-{name}", std::process::id())))
}

#[test]
#[ignore = "usa o firmware compilado"]
fn troca_o_firmware_da_akko_pelo_nosso() {
    let (board, copies) = (Virtual::new(), folder("akko"));
    let mut finder = FromAkko::new(&board);
    let mut steps = Vec::new();
    let result = update::install(&mut finder, &Image::own(), &copies.0, false, |step, _| {
        if steps.last() != Some(&step) {
            steps.push(step);
        }
    });
    assert_eq!(result, Ok(()));
    assert_eq!(steps, [Step::Rescue, Step::Saving, Step::Entering, Step::Sending, Step::Restarting]);
    let saved = std::fs::read_dir(copies.0.join("memoria")).unwrap().next().unwrap().unwrap();
    assert_eq!(std::fs::read(saved.path()).unwrap(), finder.memory);
    let now = board.read();
    assert_eq!(now.firmware, Firmware::Own { confirmed: true });
    // Três partidas depois, continua aprovado.
    (0..4).for_each(|_| board.power_cycle());
    assert!(!board.is_updating());
}

#[test]
#[ignore = "usa o firmware compilado"]
fn placa_errada_ou_ocupada_nao_apaga_nada() {
    let (board, copies) = (Virtual::new(), folder("placa"));
    let mut finder = FromAkko::new(&board);
    let right = finder.memory.clone();
    finder.memory[0x9800 + 20..][..2].copy_from_slice(&2800u16.to_le_bytes());
    assert_eq!(update::check_stock(&mut finder), Err(UpdateError::OtherBoard));
    let result = update::install(&mut finder, &Image::own(), &copies.0, false, |_, _| {});
    assert_eq!(result, Err(UpdateError::OtherBoard));
    assert!(!*finder.entered.lock().unwrap(), "o comando que apaga não foi enviado");
    // Placa certa, com uma versão que ninguém conferiu.
    (finder.memory, finder.version) = (right, 0x0504);
    assert_eq!(update::check_stock(&mut finder), Err(UpdateError::OtherVersion(0x0504)));
    let result = update::install(&mut finder, &Image::own(), &copies.0, false, |_, _| {});
    assert_eq!(result, Err(UpdateError::OtherVersion(0x0504)));
    // Tudo certo, mas sem como voltar depois.
    (finder.version, finder.internet) = (0x0503, false);
    assert_eq!(update::check_stock(&mut finder), Ok(0x0503));
    let result = update::install(&mut finder, &Image::own(), &copies.0, false, |_, _| {});
    assert_eq!(result, Err(UpdateError::NoRescue));
    assert!(!*finder.entered.lock().unwrap());

    struct Busy;
    impl Finder for Busy {
        fn find(&mut self) -> Result<Found, LinkError> {
            panic!("nem procura o teclado");
        }
        fn is_busy(&mut self) -> bool {
            true
        }
        fn official(&mut self) -> Option<Vec<u8>> {
            panic!("nem usa a internet");
        }
    }
    assert_eq!(update::install(&mut Busy, &Image::own(), &copies.0, false, |_, _| {}), Err(UpdateError::Busy));
}

/// Falha um envio no meio, como um cabo com mau contato.
struct Flaky(Virtual, Arc<Mutex<Option<usize>>>);

impl Finder for Flaky {
    fn find(&mut self) -> Result<Found, LinkError> {
        match self.0.is_updating() {
            true => Ok(Found::Updating(Box::new(Flaky(self.0.clone(), self.1.clone())))),
            false => self.0.find(),
        }
    }
    fn is_busy(&mut self) -> bool {
        false
    }
    fn official(&mut self) -> Option<Vec<u8>> {
        None
    }
}

impl BootLink for Flaky {
    fn send(&mut self, packet: &[u8; 64]) -> Result<(), LinkError> {
        let mut left = self.1.lock().unwrap();
        *left = match *left {
            Some(0) => {
                // O bootloader desiste depois de 2 s de silêncio.
                self.0.talk(b'C', &[0xF5]);
                *left = None;
                return Err(LinkError::Lost);
            }
            n => n.map(|n| n - 1),
        };
        self.0.send(packet)
    }
    fn reply(&mut self) -> Result<[u8; 64], LinkError> {
        self.0.reply()
    }
}

/// Neste estado, dezenas de teclados de outras marcas aparecem iguais.
#[test]
#[ignore = "usa o firmware compilado"]
fn em_atualizacao_so_grava_se_o_usuario_confirmar() {
    let (board, copies) = (Virtual::new(), folder("confirmar"));
    board.talk(b'C', &[0xF4]);
    assert!(board.is_updating());
    let mut finder = board.clone();
    assert_eq!(update::check_stock(&mut finder), Err(UpdateError::Unverified));
    let result = update::install(&mut finder, &Image::own(), &copies.0, false, |_, _| panic!("não começa"));
    assert_eq!(result, Err(UpdateError::Unverified));
    assert!(board.is_updating());
    assert_eq!(update::install(&mut finder, &Image::own(), &copies.0, true, |_, _| {}), Ok(()));
    assert_eq!(board.read().firmware, Firmware::Own { confirmed: true });
}

#[test]
#[ignore = "usa o firmware compilado"]
fn volta_para_a_akko_pelo_app() {
    let board = Virtual::new();
    let (mut app, _) = App::open(&board, "volta");
    app.send(Command::Official);
    let official = |e| match e {
        Event::Official(image) => Some(image),
        _ => None,
    };
    let image = app.until(official).expect("baixou a oficial");
    assert_eq!(image.target(), Target::Official);
    let kept = app._folder.0.join("akko-5.02.bin");
    assert_eq!(std::fs::read(&kept).unwrap().len(), 133_696, "fica no PC, descompactada");
    app.send(Command::Install { image, sure: false });
    let result = app.until(|e| match e {
        Event::Updated(target, result) => Some((target, result)),
        _ => None,
    });
    assert_eq!(result, (Target::Official, Ok(())));
    assert!(board.has_akko());
}

#[test]
#[ignore = "usa a 5.02 da Akko, que não está no repositório"]
fn a_oficial_guardada_dispensa_a_internet() {
    struct Offline(bool);
    impl Finder for Offline {
        fn find(&mut self) -> Result<Found, LinkError> {
            Ok(Found::Nothing)
        }
        fn is_busy(&mut self) -> bool {
            false
        }
        fn official(&mut self) -> Option<Vec<u8>> {
            self.0.then(|| vec![1; 60_000])
        }
    }
    let copies = folder("guardada");
    assert!(update::official(&mut Offline(false), &copies.0).is_none());
    assert!(update::official(&mut Offline(true), &copies.0).is_none(), "o servidor mandou outra coisa");
    assert!(!copies.0.join("akko-5.02.bin").exists());
    let packed = served();
    assert!(update::keep_official(&copies.0, &packed[..packed.len() / 2]).is_none(), "pela metade");
    let image = update::keep_official(&copies.0, &packed).expect("a que o servidor da Akko manda");
    assert_eq!(update::official(&mut Offline(false), &copies.0), Some(image));
    // Um arquivo estragado no PC não vale.
    std::fs::write(copies.0.join("akko-5.02.bin"), [0; 133_696]).unwrap();
    assert!(update::official(&mut Offline(false), &copies.0).is_none());
}

#[test]
#[ignore = "usa o firmware compilado"]
fn falha_no_meio_e_repetida() {
    let (board, copies) = (Virtual::new(), folder("falha"));
    let mut finder = Flaky(board.clone(), Arc::new(Mutex::new(Some(200))));
    let mut starts = 0;
    let result = update::install(&mut finder, &Image::own(), &copies.0, false, |step, ratio| {
        starts += (step == Step::Sending && ratio == 0.) as u32;
    });
    assert_eq!((result, starts), (Ok(()), 2));
    assert_eq!(board.read().firmware, Firmware::Own { confirmed: true });
}

#[test]
#[ignore = "usa o firmware compilado"]
fn sensores_fora_do_lugar_nao_sao_aprovados() {
    let (board, copies) = (Virtual::new(), folder("sensores"));
    // Uma posição que devia estar vazia tem sinal de tecla, e o contrário.
    board.talk(b'C', &[0xF6, position(key("D"))]);
    let empty = (0..90).find(|p| (0..KEYS.len()).all(|k| position(k) != *p)).unwrap();
    board.talk(b'C', &[0xF7, empty]);
    let result = update::install(&mut board.clone(), &Image::own(), &copies.0, false, |_, _| {});
    assert_eq!(result, Err(UpdateError::WrongBoard));
    drop(App::open(&board, "sensores"));
    assert_eq!(board.read().firmware, Firmware::Own { confirmed: false }, "abrir o app também não aprova");
    (0..3).for_each(|_| board.power_cycle());
    assert!(board.is_updating(), "e o teclado volta sozinho para atualização");
}

#[test]
#[ignore = "usa o firmware compilado"]
fn app_troca_e_reconecta_sozinho() {
    let board = Virtual::new();
    let (mut app, first) = App::open(&board, "app");
    app.send(Command::Install { image: Image::own(), sure: false });
    let result = app.until(|e| match e {
        Event::Updated(Target::Own, result) => Some(result),
        _ => None,
    });
    assert_eq!(result, Ok(()));
    let again = app.until(|e| match e {
        Event::Connected(s) => Some(*s),
        _ => None,
    });
    assert_eq!(again.settings, first.settings, "a nossa configuração sobrevive à atualização");

    // Um teclado parado em atualização aparece no app e aceita a instalação.
    drop(app);
    board.talk(b'C', &[0xF4]);
    let folder = folder("parado");
    let (connection, events) = worker::spawn_with(board.clone(), Duration::from_millis(50), folder.0.clone());
    let mut app = App { connection: Some(connection), events, _folder: folder };
    let problem = app.until(|e| match e {
        Event::Disconnected(problem) => Some(problem),
        _ => None,
    });
    assert_eq!(problem, crate::Problem::Link(LinkError::Updating));
    app.send(Command::Install { image: Image::own(), sure: true });
    app.until(|e| matches!(e, Event::Connected(_)).then_some(()));
}

#[test]
#[ignore = "usa o firmware compilado"]
fn auto_calibracao_liga_e_continua_ligada() {
    let board = Virtual::new();
    let (mut app, first) = App::open(&board, "auto");
    assert_eq!((first.auto_calibration, first.polling_hz), (Some(false), 8000), "vem desligada");
    app.send(Command::AutoCalibration(true));
    let on = app.until(|e| match e {
        Event::AutoCalibration(on) => Some(on),
        _ => None,
    });
    assert!(on);
    let mut target = first.settings.clone();
    target.keys[0].actuation = 900;
    assert_eq!(app.apply(1, &target).expect("grava").auto_calibration, Some(true));
    drop(app);
    board.power_cycle();
    let now = board.read();
    assert_eq!((now.auto_calibration, now.polling_hz), (Some(true), 8000), "as outras opções não mudam");
}

#[test]
#[ignore = "usa o firmware compilado"]
fn luz_mostra_no_arraste_e_grava_ao_soltar() {
    let board = Virtual::new();
    let (mut app, first) = App::open(&board, "luz");
    assert_eq!(first.light, Some(Light::OFF), "sai de fábrica apagada");
    let color = |n: u8| Light { color: [n, 0, 255], brightness: 80 };
    for n in 1..=20 {
        app.send(Command::Light { id: n as u64, light: color(n), save: false });
    }
    app.send(Command::Light { id: 21, light: color(21), save: true });
    app.send(Command::Light { id: 22, light: color(22), save: false });
    let saved = app.until(|e| match e {
        Event::Light(id, light) => Some((id, light)),
        _ => None,
    });
    assert_eq!(saved, (21, Some(color(21))), "o que pede para gravar nunca é pulado");

    // Com uma cor só mostrada, os ajustes das teclas ainda gravam sem conflito.
    let mut target = first.settings.clone();
    target.keys[0].actuation = 900;
    let now = app.apply(1, &target).expect("grava");
    assert_eq!(now.light, Some(color(22)));

    app.send(Command::Light { id: 23, light: Light { brightness: 101, ..color(1) }, save: true });
    let refused = app.until(|e| match e {
        Event::Light(23, light) => Some(light),
        _ => None,
    });
    assert_eq!(refused, None);
    drop(app);
    board.power_cycle();
    assert_eq!(board.read().light, Some(color(21)), "vale a última gravada");
}

#[test]
#[ignore = "usa o firmware compilado"]
fn modo_digitacao_nao_muda_o_perfil() {
    let board = Virtual::new();
    let (mut app, first) = App::open(&board, "digitacao");
    assert_eq!(first.settings.map(Layer::Fn)[key("R-Ctrl")], Binding::TYPING);
    let mut target = first.settings.clone();
    target.keys[key("B")].set_rapid_trigger(true);
    target.socd = vec![Socd { keys: [key("A"), key("D")], rule: Rule::Last }];
    app.apply(1, &target).expect("grava");
    board.hold("Fn", 600);
    board.wait(20);
    board.press("R-Ctrl", 600, 600);
    board.hold("Fn", 0);
    board.wait(20);
    // Com o modo ligado, o app lê e grava o perfil como sempre.
    assert!(board.read().settings.same_as(&target));
    target.keys[key("B")].press = 300;
    target.keys[key("B")].release = 300;
    assert!(app.apply(2, &target).expect("grava").settings.same_as(&target));
}

#[test]
#[ignore = "usa o firmware compilado"]
fn atalho_da_luz_aparece_no_app() {
    let board = Virtual::new();
    let (mut app, first) = App::open(&board, "atalho-luz");
    assert_eq!(first.settings.map(Layer::Fn)[key("L")], Binding::LIGHT_TOGGLE);
    board.hold("Fn", 600);
    board.wait(20);
    board.press("L", 600, 600);
    board.hold("Fn", 0);
    let now = app.until(|e| match e {
        Event::Connected(s) if s.light != first.light => Some(*s),
        _ => None,
    });
    assert_eq!(now.light, Some(Light { brightness: 50, ..Light::OFF }));
}
