//! Teclado com o firmware próprio (`firmware/libhmk`).

use std::{collections::VecDeque, thread::sleep, time::Duration};

use model::{Binding, KeySettings, Layer, Light, Map, Settings, Um, KEYS};
use proto_akko::ProfileIndex;
use proto_hmk::{position, RawSlot, Reply, Request, Slot, POSITIONS, SLOTS};

use crate::{
    keyboard::{Calibrate, KeyEvent, Keyboard},
    snapshot::Firmware,
    LinkError, Snapshot,
};

/// Pergunta e resposta. Existe como trait para os testes usarem o teclado virtual.
pub trait Exchange {
    /// Devolve a resposta deste comando, aceito ou recusado.
    fn exchange(&mut self, request: &Request) -> Result<Reply, LinkError>;
}

/// Intervalo entre leituras de profundidade.
const POLL: Duration = Duration::from_millis(16);
/// A cada quantas delas conferir o perfil e a calibração.
const SLOW_POLL: u32 = 8;
/// Marca uma ação que o app não conhece, para não perder o código dela.
const UNKNOWN: u8 = 0xFF;
const PART_ATTEMPTS: usize = 10;

pub struct Own<X> {
    link: X,
    events: VecDeque<KeyEvent>,
    depths: [Um; KEYS.len()],
    polls: u32,
    calibrating: bool,
    presses: [u8; KEYS.len()],
    /// O firmware diz a que posição cada resposta se refere.
    tells_part: bool,
}

impl<X: Exchange> Own<X> {
    pub fn new(link: X) -> Self {
        Own {
            link,
            events: VecDeque::new(),
            depths: [0; KEYS.len()],
            polls: 0,
            calibrating: false,
            presses: [0; KEYS.len()],
            tells_part: false,
        }
    }

    pub(crate) fn into_link(self) -> X {
        self.link
    }

    /// `None` se o firmware recusar.
    fn ask(&mut self, request: Request) -> Result<Option<Reply>, LinkError> {
        for _ in 0..PART_ATTEMPTS {
            let reply = self.link.exchange(&request)?;
            if !request.accepted(&reply) {
                return Ok(None);
            }
            // Outro programa pediu outra parte na mesma hora: pergunta de novo.
            if !self.tells_part || request.same_part(&reply) {
                return Ok(Some(reply));
            }
        }
        Ok(None)
    }

    fn profile(&mut self) -> Result<Option<ProfileIndex>, LinkError> {
        Ok(self.ask(Request::Profile)?.and_then(|r| ProfileIndex::new(r[1])))
    }

    fn light(&mut self, version: u16) -> Result<Option<Light>, LinkError> {
        if version < proto_hmk::LIGHT {
            return Ok(None);
        }
        Ok(self.ask(Request::Light)?.map(|r| proto_hmk::light(&r)))
    }

    fn map(&mut self, profile: u8, layer: Layer) -> Result<Option<Map>, LinkError> {
        let mut codes = Vec::new();
        while codes.len() < POSITIONS {
            let from = codes.len() as u8;
            let Some(reply) = self.ask(Request::Keymap { profile, layer, from })? else { return Ok(None) };
            codes.extend_from_slice(&reply[1..=Request::KEYMAP_CHUNK]);
        }
        Ok(Some(std::array::from_fn(|key| {
            let code = codes[position(key) as usize];
            proto_hmk::binding(code).unwrap_or(Binding([UNKNOWN, 0, code, 0]))
        })))
    }

    fn keys(&mut self, profile: u8) -> Result<Option<Vec<KeySettings>>, LinkError> {
        let mut all = Vec::new();
        while all.len() < POSITIONS {
            let Some(reply) = self.ask(Request::Actuation { profile, from: all.len() as u8 })? else {
                return Ok(None);
            };
            let left = POSITIONS - all.len();
            // Depois da última posição a resposta traz lixo.
            let mut valid = reply;
            valid[1 + 14 * left.min(Request::ACTUATION_CHUNK)..].fill(0);
            let Some(keys) = proto_hmk::actuations(&valid) else { return Ok(None) };
            all.extend(keys.into_iter().take(left));
        }
        Ok(Some(all))
    }

    /// Vazio nas versões sem os pares de SOCD.
    fn slots(&mut self, version: u16, profile: u8) -> Result<Option<Vec<RawSlot>>, LinkError> {
        let mut slots = Vec::new();
        while version >= proto_hmk::SOCD && slots.len() < SLOTS {
            let Some(reply) = self.ask(Request::Advanced { profile, slot: slots.len() as u8 })? else {
                return Ok(None);
            };
            // Depois do último a resposta traz lixo.
            slots.extend(proto_hmk::raw_slots(&reply).into_iter().take(SLOTS - slots.len()));
        }
        Ok(Some(slots))
    }

    fn poll(&mut self, known: &Snapshot) -> Result<(), LinkError> {
        let mut raw = Vec::new();
        while raw.len() < POSITIONS {
            let Some(reply) = self.ask(Request::Depths { from: raw.len() as u8 })? else { return Ok(()) };
            raw.extend(proto_hmk::depths(&reply));
        }
        for key in 0..KEYS.len() {
            let depth = raw[position(key) as usize];
            if self.depths[key] != depth {
                self.depths[key] = depth;
                self.events.push_back(KeyEvent::Depth(key, depth));
            }
        }
        self.polls += 1;
        if self.polls % SLOW_POLL != 0 {
            return Ok(());
        }
        if self.calibrating {
            match self.ask(Request::CalibrationStatus)? {
                Some(reply) => {
                    let presses = proto_hmk::presses(&reply);
                    if presses != self.presses {
                        self.presses = presses;
                        self.events.push_back(KeyEvent::Presses(Box::new(presses)));
                    }
                }
                None => {
                    self.calibrating = false;
                    self.events.push_back(KeyEvent::CalibrationEnded);
                }
            }
        } else if self.profile()? != Some(known.profile) || self.light(known.version)? != known.light {
            // Um atalho do teclado trocou o perfil, ou ligou ou desligou a luz.
            self.events.push_back(KeyEvent::Changed);
        }
        Ok(())
    }
}

/// O que este firmware faz com a ação, ou `None` se não fizer nada.
fn code(binding: Binding, layer: Layer) -> Option<u8> {
    match binding.0 {
        [UNKNOWN, 0, code, 0] => Some(code),
        _ => proto_hmk::keycode(binding, layer),
    }
}

pub(crate) fn supports(binding: Binding) -> bool {
    code(binding, Layer::Main).is_some()
}

/// A mesma regra de `key_config_valid`, no firmware.
fn valid(k: &KeySettings) -> bool {
    let ceiling = k.travel().saturating_sub(k.bottom_deadzone);
    let release = if k.split { k.release } else { k.press };
    let sensitivity = 1..ceiling.max(1);
    k.actuation > 0
        && k.actuation >= k.top_deadzone
        && k.actuation < ceiling
        && (!k.rapid_trigger || sensitivity.contains(&k.press) && sensitivity.contains(&release))
}

/// Junta em blocos as posições seguidas que mudaram.
fn runs<T>(mut changed: Vec<(u8, T)>, limit: usize) -> Vec<(u8, Vec<T>)> {
    changed.sort_by_key(|(at, _)| *at);
    let mut runs: Vec<(u8, Vec<T>)> = Vec::new();
    for (at, value) in changed {
        match runs.last_mut() {
            Some((from, run)) if *from as usize + run.len() == at as usize && run.len() < limit => run.push(value),
            _ => runs.push((at, vec![value])),
        }
    }
    runs
}

/// Gravações para sair de `now` e chegar em `target`. `None` se o firmware não
/// aceitar algum valor.
pub(crate) fn changes(now: &Snapshot, target: &Settings) -> Option<Vec<Request>> {
    let profile = now.profile.get();
    let mut keys = Vec::new();
    for (key, (old, new)) in now.settings.keys.iter().zip(&target.keys).enumerate() {
        if !old.same_as(new) {
            let known = now.all_switches() || new.switch < proto_hmk::OLD_SWITCHES && new.spacer == 0;
            keys.push((position(key), (known && valid(new)).then_some(*new)?));
        }
    }
    let mut requests: Vec<Request> = runs(keys, Request::ACTUATION_CHUNK)
        .into_iter()
        .map(|(from, keys)| Request::SetActuation { profile, from, keys })
        .collect();
    for layer in Layer::ALL {
        let mut codes = Vec::new();
        for (key, (old, new)) in now.settings.map(layer).iter().zip(target.map(layer)).enumerate() {
            if old != new {
                codes.push((position(key), code(*new, layer)?));
            }
        }
        requests.extend(runs(codes, Request::KEYMAP_CHUNK).into_iter().map(|(from, keycodes)| Request::SetKeymap {
            profile,
            layer,
            from,
            keycodes,
        }));
    }
    requests.extend(socd_changes(now, target)?);
    Some(requests)
}

/// Os pares ocupam, em ordem, os lugares que não têm outra função.
fn socd_changes(now: &Snapshot, target: &Settings) -> Option<Vec<Request>> {
    if now.settings.socd == target.socd {
        return Some(Vec::new());
    }
    let free: Vec<usize> = (0..now.slots.len()).filter(|at| proto_hmk::slot(&now.slots[*at]) != Slot::Other).collect();
    if target.socd.len() > free.len() || model::socd::without_repeats(&target.socd) != target.socd {
        return None;
    }
    let profile = now.profile.get();
    let wanted = free.into_iter().enumerate().map(|(n, at)| (at, proto_hmk::raw_socd(target.socd.get(n))));
    let changed = wanted.filter(|(at, raw)| proto_hmk::slot(&now.slots[*at]) != proto_hmk::slot(raw));
    Some(changed.map(|(at, raw)| Request::SetAdvanced { profile, slot: at as u8, raw }).collect())
}

impl<X: Exchange> Keyboard for Own<X> {
    fn read_once(&mut self) -> Result<Option<Snapshot>, LinkError> {
        let Some(identity) = self.ask(Request::Identity)?.as_ref().and_then(proto_hmk::identity) else {
            return Ok(None);
        };
        self.tells_part = identity.version >= proto_hmk::TELLS_PART;
        let (Some(profile), Some(options)) = (self.profile()?, self.ask(Request::Options)?) else { return Ok(None) };
        let at = profile.get();
        let (Some(keys), Some(main), Some(fn_layer)) =
            (self.keys(at)?, self.map(at, Layer::Main)?, self.map(at, Layer::Fn)?)
        else {
            return Ok(None);
        };
        let Some(slots) = self.slots(identity.version, at)? else { return Ok(None) };
        let socd = slots.iter().filter_map(|raw| match proto_hmk::slot(raw) {
            Slot::Socd(pair) => Some(pair),
            _ => None,
        });
        let settings = Settings {
            keys: std::array::from_fn(|k| keys[position(k) as usize]),
            main,
            fn_layer,
            socd: socd.collect(),
        };
        let light = self.light(identity.version)?;
        // Um atalho do teclado pode ter trocado o perfil no meio.
        if self.profile()? != Some(profile) {
            return Ok(None);
        }
        Ok(Some(Snapshot {
            version: identity.version,
            profile,
            polling_hz: proto_hmk::polling_hz(&options),
            settings,
            light,
            auto_calibration: (identity.version >= proto_hmk::AUTO_CALIBRATION)
                .then(|| proto_hmk::auto_calibration(proto_hmk::options(&options))),
            firmware: Firmware::Own { confirmed: identity.confirmed },
            slots,
        }))
    }

    fn needs_two_reads(&self) -> bool {
        false
    }

    fn settle(&self) -> Duration {
        Duration::ZERO
    }

    fn send_changes(&mut self, now: &Snapshot, target: &Settings) -> Result<(), LinkError> {
        for request in changes(now, target).unwrap_or_default() {
            // Uma recusa aparece na releitura, que nunca vai bater.
            self.ask(request)?;
        }
        Ok(())
    }

    fn select_profile(&mut self, profile: ProfileIndex) -> Result<(), LinkError> {
        self.ask(Request::SelectProfile(profile.get())).map(|_| ())
    }

    fn set_light(&mut self, light: Light, save: bool) -> Result<Option<Light>, LinkError> {
        if self.ask(Request::SetLight { light, save })?.is_none() {
            return Ok(None);
        }
        Ok(self.ask(Request::Light)?.map(|r| proto_hmk::light(&r)))
    }

    fn set_auto_calibration(&mut self, on: bool) -> Result<Option<bool>, LinkError> {
        let Some(now) = self.ask(Request::Options)? else { return Ok(None) };
        let raw = proto_hmk::with_auto_calibration(proto_hmk::options(&now), on);
        if self.ask(Request::SetOptions(raw))?.is_none() {
            return Ok(None);
        }
        Ok(self.ask(Request::Options)?.map(|r| proto_hmk::auto_calibration(proto_hmk::options(&r))))
    }

    /// Ler tudo prova que dá para falar com o firmware e, portanto, atualizá-lo.
    /// Falta só a placa ser a certa.
    fn begin(&mut self) -> Result<(), LinkError> {
        crate::update::approve(&mut self.link).map(|_| ())
    }

    fn end(&mut self) -> Result<(), LinkError> {
        Ok(())
    }

    fn rest_time(&self) -> Duration {
        Duration::ZERO
    }

    fn calibrate(&mut self, step: Calibrate) -> Result<(), LinkError> {
        let request = match step {
            Calibrate::Rest => return Ok(()),
            Calibrate::Bottom => Request::StartCalibration,
            Calibrate::Save => Request::FinishCalibration,
            Calibrate::Cancel => Request::CancelCalibration,
        };
        self.calibrating = step == Calibrate::Bottom;
        self.presses = [0; KEYS.len()];
        self.ask(request).map(|_| ())
    }

    fn next_event(&mut self, known: &Snapshot) -> Result<Option<KeyEvent>, LinkError> {
        if self.events.is_empty() {
            sleep(POLL);
            self.poll(known)?;
        }
        Ok(self.events.pop_front())
    }
}
