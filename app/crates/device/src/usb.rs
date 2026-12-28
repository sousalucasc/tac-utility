use std::{
    ffi::CString,
    fs::File,
    ops::Range,
    os::windows::process::CommandExt,
    thread::sleep,
    time::{Duration, Instant},
};

use hidapi::{HidApi, HidDevice};
use model::{Light, Settings};
use proto_akko::{Identity, KeyboardEvent, ProfileIndex, Reply, Request, PID, VID};

use crate::{
    download,
    update::{BootLink, Finder, Found, Stock, FLASH_END, STOCK_MEMORY},
    Calibrate, Connector, Exchange, KeyEvent, Keyboard, Link, LinkError, Own, Snapshot,
};

const VENDOR_PAGE: u16 = 0xFFFF;
/// O TAC75 HE também é vendido com esta outra placa, igual por fora.
const BY_TECH: (u16, u16) = (0x38EE, 0x0016);
const BOOT_PIDS: [u16; 2] = [0x502A, 0x5024];
const BOOT_PAGE: u16 = 0xFF01;
const MACROS: usize = 0x0802_B800;
/// Apaga os ajustes e reinicia em atualização. Só a troca de firmware usa.
const ENTER_UPDATE: [u8; 5] = [0x7F, 0x55, 0xAA, 0x55, 0xAA];
const EVENTS: u16 = 1;
const CONFIG: u16 = 2;
/// A resposta costuma ficar pronta em 1 ms. Antes disso, a leitura devolve o
/// próprio pedido.
const REPLY_POLL: Duration = Duration::from_millis(2);
/// Algumas respostas são iguais ao pedido: depois deste tempo, vale o que vier.
const REPLY_LIMIT: Duration = Duration::from_millis(20);
const EVENT_WAIT_MS: i32 = 30;
/// O firmware próprio responde em até 1 ms, menos quando o registro de ajustes
/// enche e ele reorganiza a memória.
const OWN_RETRY: Duration = Duration::from_millis(150);
const OWN_LIMIT: Duration = Duration::from_secs(3);

/// Acesso real, pela API HID do Windows.
#[derive(Default)]
pub struct Usb {
    api: Option<HidApi>,
    /// Fica travado enquanto este programa existir.
    lock: Option<File>,
}

impl Connector for Usb {
    type Keyboard = UsbKeyboard;

    fn connect(&mut self) -> Result<UsbKeyboard, LinkError> {
        let api = self.api()?;
        let paths = |usage| -> Vec<CString> {
            api.device_list()
                .filter(|d| (d.vendor_id(), d.product_id()) == (VID, PID))
                .filter(|d| (d.usage_page(), d.usage()) == (VENDOR_PAGE, usage))
                .map(|d| d.path().to_owned())
                .collect()
        };
        // Outras marcas usam o mesmo VID/PID: a identidade é o primeiro comando.
        let mut other_model = false;
        for path in paths(CONFIG) {
            let Ok(config) = api.open_path(&path) else { continue };
            let mut link = UsbLink { config, events: None };
            match link.query(Request::Identity).map(|r| Identity::decode(&r)) {
                Ok(Ok(_)) => {}
                Ok(Err(proto_akko::Error::WrongModel(_))) => {
                    other_model = true;
                    continue;
                }
                _ => continue,
            }
            // Com dois teclados parecidos, não dá para saber de qual é o evento.
            if let [events] = paths(EVENTS).as_slice() {
                link.events = api.open_path(events).ok();
            }
            return Ok(UsbKeyboard::Akko(link));
        }
        let own = api.device_list().filter(|d| {
            (d.vendor_id(), d.product_id()) == (proto_hmk::VID, proto_hmk::PID)
                && (d.usage_page(), d.usage()) == (proto_hmk::USAGE_PAGE, proto_hmk::USAGE)
        });
        for path in own.map(|d| d.path().to_owned()) {
            let Ok(device) = api.open_path(&path) else { continue };
            let mut link = OwnLink(device);
            let reply = link.exchange(&proto_hmk::Request::Identity);
            if reply.is_ok_and(|r| proto_hmk::identity(&r).is_some()) {
                return Ok(UsbKeyboard::Own(Own::new(link)));
            }
        }
        let by_tech = api.device_list().any(|d| (d.vendor_id(), d.product_id()) == BY_TECH);
        Err(match (self.boot_paths()?.is_empty(), other_model, by_tech) {
            (false, ..) => LinkError::Updating,
            (_, true, _) => LinkError::OtherModel,
            (.., true) => LinkError::OtherController,
            _ => LinkError::NotFound,
        })
    }

    fn finder(&mut self) -> Option<&mut dyn Finder> {
        Some(self)
    }
}

impl Usb {
    /// Dois programas ao mesmo tempo trocam as respostas um do outro.
    fn lock(&mut self) -> Result<(), LinkError> {
        if self.lock.is_none() {
            let file = File::create(std::env::temp_dir().join("tac75-config.lock")).map_err(|_| LinkError::InUse)?;
            file.try_lock().map_err(|_| LinkError::InUse)?;
            self.lock = Some(file);
        }
        Ok(())
    }

    fn api(&mut self) -> Result<&mut HidApi, LinkError> {
        self.lock()?;
        if self.api.is_none() {
            self.api = Some(HidApi::new().map_err(|_| LinkError::Lost)?);
        }
        let api = self.api.as_mut().expect("acabou de ser criada");
        api.refresh_devices().map_err(|_| LinkError::Lost)?;
        Ok(api)
    }

    fn boot_paths(&mut self) -> Result<Vec<CString>, LinkError> {
        Ok(self
            .api()?
            .device_list()
            .filter(|d| d.vendor_id() == VID && BOOT_PIDS.contains(&d.product_id()))
            .filter(|d| (d.usage_page(), d.usage()) == (BOOT_PAGE, 1))
            .map(|d| d.path().to_owned())
            .collect())
    }
}

impl Finder for Usb {
    fn find(&mut self) -> Result<Found, LinkError> {
        let boot = self.boot_paths()?;
        let normal = self.connect().ok();
        match (normal, boot.as_slice()) {
            (None, []) => Ok(Found::Nothing),
            (None, [path]) => {
                let device = self.api()?.open_path(path).map_err(|_| LinkError::Lost)?;
                Ok(Found::Updating(Box::new(BootUsb(device))))
            }
            (Some(UsbKeyboard::Akko(link)), []) => Ok(Found::Stock(Box::new(link))),
            (Some(UsbKeyboard::Own(own)), []) => Ok(Found::Own(Box::new(own.into_link()))),
            _ => Ok(Found::Several),
        }
    }

    /// O serviço do Akko Cloud Driver fica aberto e fala com o teclado sozinho.
    fn is_busy(&mut self) -> bool {
        const NO_WINDOW: u32 = 0x0800_0000;
        let list =
            std::process::Command::new("tasklist").args(["/FO", "CSV", "/NH"]).creation_flags(NO_WINDOW).output();
        // Sem a lista não dá para garantir nada.
        list.map_or(true, |out| {
            let names = String::from_utf8_lossy(&out.stdout).to_lowercase();
            ["iot_manager", "common_hid", "akko"].iter().any(|name| names.contains(name))
        })
    }

    fn official(&mut self) -> Option<Vec<u8>> {
        download::official()
    }
}

struct BootUsb(HidDevice);

impl BootLink for BootUsb {
    fn send(&mut self, packet: &[u8; 64]) -> Result<(), LinkError> {
        let mut report = [0; 65];
        report[1..].copy_from_slice(packet);
        self.0.send_feature_report(&report).map_err(|_| LinkError::Lost)
    }

    fn reply(&mut self) -> Result<[u8; 64], LinkError> {
        let mut report = [0; 65];
        self.0.get_feature_report(&mut report).map_err(|_| LinkError::Lost)?;
        let mut reply = [0; 64];
        reply.copy_from_slice(&report[1..]);
        Ok(reply)
    }
}

impl Stock for UsbLink {
    fn version(&mut self) -> Result<u16, LinkError> {
        let reply = self.query(Request::Identity)?;
        Identity::decode(&reply).map(|id| id.version).map_err(|_| LinkError::Lost)
    }

    fn read(&mut self, range: Range<usize>) -> Result<Vec<u8>, LinkError> {
        let mut bytes = Vec::new();
        for address in range.step_by(64) {
            let request = read_flash(address);
            // Outro programa pode misturar respostas: só vale repetida.
            let mut last = self.read_raw(request)?;
            loop {
                let again = self.read_raw(request)?;
                if again == last {
                    break;
                }
                last = again;
            }
            bytes.extend(last);
        }
        Ok(bytes)
    }

    fn enter_update(&mut self) -> Result<(), LinkError> {
        let mut packet = [0u8; 65];
        packet[1..6].copy_from_slice(&ENTER_UPDATE);
        packet[8] = 255 - packet[1..8].iter().fold(0u8, |sum, b| sum.wrapping_add(*b));
        self.config.send_feature_report(&packet).map_err(|_| LinkError::Lost)
    }
}

/// Comando que lê 64 bytes deste endereço da flash. O firmware não confere
/// limites, então a conta tem que ficar dentro da memória do chip.
fn read_flash(address: usize) -> [u8; 5] {
    assert!(address % 64 == 0 && (STOCK_MEMORY..FLASH_END).contains(&address));
    if address < MACROS {
        let offset = address - STOCK_MEMORY;
        [0x8A, (offset >> 11) as u8, 0xFF, (offset >> 6 & 31) as u8, 0]
    } else {
        let offset = address - MACROS;
        [0x8B, (offset >> 9) as u8, (offset >> 6 & 7) as u8, 0, 0]
    }
}

pub struct UsbLink {
    config: HidDevice,
    events: Option<HidDevice>,
}

impl UsbLink {
    /// Leitura fora da lista de comandos do app, para diagnóstico. Só aceita os
    /// três comandos que leem memória e não mudam nada.
    pub fn read_raw(&mut self, request: [u8; 5]) -> Result<Reply, LinkError> {
        assert!(matches!(request[0], 0x8A | 0x8B | 0xE5), "comando fora da lista de leitura");
        let mut packet = [0u8; 65];
        packet[1..6].copy_from_slice(&request);
        packet[8] = 255 - packet[1..8].iter().fold(0u8, |sum, b| sum.wrapping_add(*b));
        self.config.send_feature_report(&packet).map_err(|_| LinkError::Lost)?;
        self.reply_to(&packet)
    }

    /// Espera a resposta. Antes de ela ficar pronta, a leitura devolve o pedido.
    fn reply_to(&mut self, sent: &[u8; 65]) -> Result<Reply, LinkError> {
        let start = Instant::now();
        loop {
            sleep(REPLY_POLL);
            let mut buffer = [0u8; 65];
            self.config.get_feature_report(&mut buffer).map_err(|_| LinkError::Lost)?;
            if buffer[1..] != sent[1..] || start.elapsed() > REPLY_LIMIT {
                let mut reply = [0u8; 64];
                reply.copy_from_slice(&buffer[1..]);
                return Ok(reply);
            }
        }
    }
}

impl Link for UsbLink {
    fn query(&mut self, request: Request) -> Result<Reply, LinkError> {
        self.send(request)?;
        self.reply_to(&request.encode())
    }

    fn send(&mut self, request: Request) -> Result<(), LinkError> {
        self.config.send_feature_report(&request.encode()).map_err(|_| LinkError::Lost)
    }

    fn next_event(&mut self) -> Result<Option<KeyboardEvent>, LinkError> {
        let Some(events) = &self.events else {
            sleep(Duration::from_millis(EVENT_WAIT_MS as u64));
            // Sem a interface de eventos, só uma consulta mostra se o cabo saiu.
            return self.query(Request::Profile).map(|_| None);
        };
        let mut buffer = [0u8; 32];
        let read = events.read_timeout(&mut buffer, EVENT_WAIT_MS).map_err(|_| LinkError::Lost)?;
        Ok(KeyboardEvent::decode(&buffer[..read]))
    }
}

pub struct OwnLink(HidDevice);

impl Exchange for OwnLink {
    /// Com outro programa falando ao mesmo tempo, o firmware descarta pedidos.
    /// Repete até ser atendido: nenhum comando tem efeito diferente na segunda vez.
    fn exchange(&mut self, request: &proto_hmk::Request) -> Result<proto_hmk::Reply, LinkError> {
        let start = Instant::now();
        while start.elapsed() < OWN_LIMIT {
            self.0.write(&request.encode()).map_err(|_| LinkError::Lost)?;
            let sent = Instant::now();
            while let Some(left) = OWN_RETRY.checked_sub(sent.elapsed()) {
                let mut reply = [0; 64];
                let wait = left.as_millis().max(1) as i32;
                let read = self.0.read_timeout(&mut reply, wait).map_err(|_| LinkError::Lost)?;
                if read > 0 && (request.accepted(&reply) || proto_hmk::refused(&reply)) {
                    return Ok(reply);
                }
            }
        }
        Err(LinkError::Lost)
    }
}

/// O teclado conectado, com o firmware que ele tiver.
pub enum UsbKeyboard {
    Akko(UsbLink),
    Own(Own<OwnLink>),
}

impl UsbKeyboard {
    fn get(&self) -> &dyn Keyboard {
        match self {
            UsbKeyboard::Akko(k) => k,
            UsbKeyboard::Own(k) => k,
        }
    }

    fn get_mut(&mut self) -> &mut dyn Keyboard {
        match self {
            UsbKeyboard::Akko(k) => k,
            UsbKeyboard::Own(k) => k,
        }
    }
}

impl Keyboard for UsbKeyboard {
    fn read_once(&mut self) -> Result<Option<Snapshot>, LinkError> {
        self.get_mut().read_once()
    }

    fn needs_two_reads(&self) -> bool {
        self.get().needs_two_reads()
    }

    fn settle(&self) -> Duration {
        self.get().settle()
    }

    fn send_changes(&mut self, now: &Snapshot, target: &Settings) -> Result<(), LinkError> {
        self.get_mut().send_changes(now, target)
    }

    fn select_profile(&mut self, profile: ProfileIndex) -> Result<(), LinkError> {
        self.get_mut().select_profile(profile)
    }

    fn set_light(&mut self, light: Light, save: bool) -> Result<Option<Light>, LinkError> {
        self.get_mut().set_light(light, save)
    }

    fn set_auto_calibration(&mut self, on: bool) -> Result<Option<bool>, LinkError> {
        self.get_mut().set_auto_calibration(on)
    }

    fn begin(&mut self) -> Result<(), LinkError> {
        self.get_mut().begin()
    }

    fn end(&mut self) -> Result<(), LinkError> {
        self.get_mut().end()
    }

    fn rest_time(&self) -> Duration {
        self.get().rest_time()
    }

    fn calibrate(&mut self, step: Calibrate) -> Result<(), LinkError> {
        self.get_mut().calibrate(step)
    }

    fn next_event(&mut self, known: &Snapshot) -> Result<Option<KeyEvent>, LinkError> {
        self.get_mut().next_event(known)
    }
}
