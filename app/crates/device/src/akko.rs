//! Teclado com o firmware original da Akko.

use std::{
    thread::sleep,
    time::{Duration, Instant},
};

use model::{Binding, KeySettings, Layer, Light, Map, Settings, Um, GENERIC_SWITCH, KEYS};
use proto_akko::{
    Bank, Field, Identity, KeyWrite, KeyboardEvent, MapWrite, Options, ProfileIndex, Reply, Request, Table,
};

use crate::{
    keyboard::{Calibrate, KeyEvent, Keyboard},
    snapshot::{Akko, Firmware, RAPID_TRIGGER},
    Link, LinkError, Snapshot,
};

/// Tempo máximo esperando o teclado avisar que terminou de salvar.
const SAVE_WAIT: Duration = Duration::from_millis(1500);
const PACKET_DELAY: Duration = Duration::from_millis(10);
/// O teclado fica ocupado logo depois de trocar de perfil.
const PROFILE_DELAY: Duration = Duration::from_millis(60);

impl<L: Link> Keyboard for L {
    fn read_once(&mut self) -> Result<Option<Snapshot>, LinkError> {
        read_akko(self)
    }

    fn needs_two_reads(&self) -> bool {
        true
    }

    /// Enquanto salva, o teclado responde zeros.
    fn settle(&self) -> Duration {
        Duration::from_millis(300)
    }

    fn send_changes(&mut self, now: &Snapshot, target: &Settings) -> Result<(), LinkError> {
        let Firmware::Akko(akko) = &now.firmware else { return Ok(()) };
        for batch in changes(now, akko, target).unwrap_or_default() {
            if !send(self, &batch, now.profile)? {
                break;
            }
        }
        Ok(())
    }

    /// Dá para mudar, mas o app ainda não faz isso com este firmware.
    fn set_light(&mut self, _: Light, _: bool) -> Result<Option<Light>, LinkError> {
        Ok(None)
    }

    fn set_auto_calibration(&mut self, _: bool) -> Result<Option<bool>, LinkError> {
        Ok(None)
    }

    fn select_profile(&mut self, profile: ProfileIndex) -> Result<(), LinkError> {
        self.send(Request::SelectProfile(profile))?;
        sleep(PROFILE_DELAY);
        Ok(())
    }

    fn begin(&mut self) -> Result<(), LinkError> {
        self.send(Request::DepthEvents(true))
    }

    fn end(&mut self) -> Result<(), LinkError> {
        self.send(Request::DepthEvents(false))
    }

    fn rest_time(&self) -> Duration {
        Duration::from_secs(2)
    }

    fn calibrate(&mut self, step: Calibrate) -> Result<(), LinkError> {
        match step {
            Calibrate::Rest => self.send(Request::CalibrateRest(true)),
            Calibrate::Bottom => {
                self.send(Request::CalibrateRest(false))?;
                wait_saved(self)?;
                self.send(Request::CalibrateBottom(true))
            }
            Calibrate::Save | Calibrate::Cancel => {
                self.send(Request::CalibrateBottom(false))?;
                wait_saved(self)
            }
        }
    }

    fn next_event(&mut self, known: &Snapshot) -> Result<Option<KeyEvent>, LinkError> {
        Ok(match Link::next_event(self)? {
            Some(KeyboardEvent::ConfigChanged) => Some(KeyEvent::Changed),
            Some(KeyboardEvent::Depth { slot, raw }) => {
                let units = Identity { version: known.version }.units_per_mm() as u32;
                let depth = (raw as u32 * 1000 / units).min(Um::MAX as u32) as Um;
                // Posições sem tecla física são ignoradas.
                KEYS.iter().position(|k| k.slot == slot).map(|key| KeyEvent::Depth(key, depth))
            }
            None => None,
        })
    }
}

/// `None` quando alguma resposta não é a do comando enviado.
fn read_akko(link: &mut impl Link) -> Result<Option<Snapshot>, LinkError> {
    let identity = link.query(Request::Identity)?;
    let profile = link.query(Request::Profile)?;
    let options = link.query(Request::Options)?;
    let polling = link.query(Request::PollingRate)?;
    let (Ok(identity), Some(options)) = (Identity::decode(&identity), Options::decode(&options)) else {
        return Ok(None);
    };
    let Some(polling_hz) = proto_akko::polling_hz(&polling) else { return Ok(None) };
    let (0x84, Some(profile)) = (profile[0], ProfileIndex::new(profile[1])) else { return Ok(None) };

    let actuation = table(link, Table::Actuation)?;
    let press = table(link, Table::RtPress)?;
    let release = table(link, Table::RtRelease)?;
    let bottom = table(link, Table::BottomDeadzone)?;
    let top = table(link, Table::TopDeadzone)?;
    let mode = table(link, Table::KeyMode)?;
    let switch = table(link, Table::SwitchType)?;

    let um = |raw: u16| (raw as u32 * 1000 / identity.units_per_mm() as u32).min(Um::MAX as u32) as Um;
    let keys = std::array::from_fn(|i| {
        let slot = KEYS[i].slot as usize;
        KeySettings {
            actuation: um(actuation[slot]),
            rapid_trigger: mode[slot] & RAPID_TRIGGER != 0,
            split: press[slot] != release[slot],
            press: um(press[slot]),
            release: um(release[slot]),
            continuous: false,
            top_deadzone: um(top[slot]),
            bottom_deadzone: um(bottom[slot]),
            switch: GENERIC_SWITCH,
            spacer: 0,
        }
    });
    let main = map(link, bank(Layer::Main, profile, options))?;
    let fn_layer = map(link, bank(Layer::Fn, profile, options))?;
    let first = switch[KEYS[0].slot as usize];
    Ok(Some(Snapshot {
        version: identity.version,
        profile,
        polling_hz,
        settings: Settings { keys, main, fn_layer, socd: Vec::new() },
        slots: Vec::new(),
        light: None,
        auto_calibration: None,
        firmware: Firmware::Akko(Akko {
            options,
            modes: std::array::from_fn(|i| mode[KEYS[i].slot as usize]),
            switch: KEYS.iter().all(|k| switch[k.slot as usize] == first).then_some(first),
        }),
    }))
}

/// Gravações necessárias para sair deste estado e chegar em `target`, só
/// com o que mudou. Cada lote termina no pacote que manda salvar. `None` se
/// algum valor não for aceitável.
pub(crate) fn changes(now: &Snapshot, akko: &Akko, target: &Settings) -> Option<Vec<Vec<Request>>> {
    let units = Identity { version: now.version }.units_per_mm() as u32;
    let raw = |um: Um| ((um as u32 * units + 500) / 1000) as u16;
    let fields = |k: &KeySettings, mode: u16| {
        let release = if k.split { k.release } else { k.press };
        [
            (Field::Actuation, raw(k.actuation)),
            (Field::TopDeadzone, raw(k.top_deadzone)),
            (Field::BottomDeadzone, raw(k.bottom_deadzone)),
            (Field::RtPress, raw(k.press)),
            (Field::RtRelease, raw(release)),
            (Field::KeyMode, mode & !RAPID_TRIGGER | if k.rapid_trigger { RAPID_TRIGGER } else { 0 }),
        ]
    };
    let mut travel = Vec::new();
    for (i, key) in KEYS.iter().enumerate() {
        let old = fields(&now.settings.keys[i], akko.modes[i]);
        for (old, (field, value)) in old.into_iter().zip(fields(&target.keys[i], akko.modes[i])) {
            if old.1 != value {
                travel.push(KeyWrite::new(field, key.slot, value)?);
            }
        }
    }
    let mut batches = Vec::new();
    if let Some(last) = travel.pop() {
        let writes = travel.into_iter().chain([last.saving()]);
        batches.push(writes.map(Request::Write).collect());
    }
    for layer in Layer::ALL {
        let bank = bank(layer, now.profile, akko.options);
        let mut writes = Vec::new();
        for (i, key) in KEYS.iter().enumerate() {
            let binding = target.map(layer)[i];
            if now.settings.map(layer)[i] != binding {
                writes.push(MapWrite::new(bank, key.slot, binding.0)?);
            }
        }
        if let Some(last) = writes.pop() {
            let writes = writes.into_iter().chain([last.saving()]);
            batches.push(writes.map(Request::WriteMap).collect());
        }
    }
    Some(batches)
}

/// Envia um lote e espera salvar. Devolve falso se o perfil mudou no meio:
/// gravar um mapa fora do perfil ativo copiaria um por cima do outro.
fn send(link: &mut impl Link, batch: &[Request], profile: ProfileIndex) -> Result<bool, LinkError> {
    for request in batch {
        if matches!(request, Request::WriteMap(_)) {
            let reply = link.query(Request::Profile)?;
            if reply[..2] != [0x84, profile.get()] {
                return Ok(false);
            }
        }
        link.send(*request)?;
        sleep(PACKET_DELAY);
    }
    wait_saved(link)?;
    Ok(true)
}

fn wait_saved(link: &mut impl Link) -> Result<(), LinkError> {
    let limit = Instant::now() + SAVE_WAIT;
    while Instant::now() < limit {
        if link.next_event()? == Some(KeyboardEvent::ConfigChanged) {
            break;
        }
    }
    Ok(())
}

/// O mapa em uso. É o único que pode ser gravado: ver `MapWrite`.
fn bank(layer: Layer, profile: ProfileIndex, options: Options) -> Bank {
    match layer {
        Layer::Main => Bank::Main(profile),
        Layer::Fn => Bank::Fn { second: options.second_fn },
    }
}

fn map(link: &mut impl Link, bank: Bank) -> Result<Map, LinkError> {
    let pages: Vec<Reply> =
        (0..Bank::PAGES).map(|page| link.query(Request::Map { bank, page })).collect::<Result<_, _>>()?;
    let configs = proto_akko::decode_map(&pages).expect("todas as páginas foram lidas");
    Ok(std::array::from_fn(|i| Binding(configs[KEYS[i].slot as usize])))
}

fn table(link: &mut impl Link, table: Table) -> Result<Vec<u16>, LinkError> {
    let pages: Vec<Reply> =
        (0..table.pages()).map(|page| link.query(Request::Table { table, page })).collect::<Result<_, _>>()?;
    Ok(table.decode(&pages).expect("todas as páginas foram lidas"))
}
