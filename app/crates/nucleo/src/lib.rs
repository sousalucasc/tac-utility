//! Acesso à lógica em C do firmware novo (`firmware/nucleo`), para testar no PC.

use std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Calibration {
    pub rest: u16,
    pub bottom: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub actuation: u16,
    pub top_deadzone: u16,
    pub bottom_deadzone: u16,
    pub press: u16,
    pub release: u16,
    pub rapid_trigger: bool,
    pub continuous: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    extremum: u16,
    phase: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct BottomCalibration {
    rest: u16,
    floor: u16,
    minimum: u16,
    noise: u16,
    hold: u16,
    reference: u16,
    steady: u16,
    settled: u16,
    shallowest: u16,
    deepest: u16,
    presses: u8,
}

extern "C" {
    fn switch_at(index: u8) -> *const c_void;
    fn switch_travel(switch: *const c_void, spacer: u8) -> u16;
    fn switch_depth(switch: *const c_void, spacer: u8, calibration: Calibration, reading: u16) -> u16;
    fn key_shown(config: *const Config, depth: u16, travel: u16) -> u16;
    fn key_update(state: *mut State, config: *const Config, depth: u16, travel: u16) -> bool;
    fn direct_filter(direct: *mut Direct, reading: u16, resting: bool) -> u16;
    fn direct_margin(direct: *const Direct) -> u16;
    fn key_update_direct(
        state: *mut State,
        direct: *mut Direct,
        config: *const Config,
        depth: u16,
        travel: u16,
        margin: u16,
    ) -> bool;
    fn key_config_valid(config: *const Config, travel: u16) -> bool;
    fn bottom_start(b: *mut BottomCalibration, rest: u16, floor: u16, minimum: u16, noise: u16, hold: u16);
    fn bottom_feed(b: *mut BottomCalibration, reading: u16) -> bool;
    fn bottom_result(b: *const BottomCalibration) -> u16;
    fn learn_feed(l: *mut Learn, offset: u16, resting: bool, span: u16, least: u16) -> u16;
}

/// Fundo aprendido no uso.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Learn {
    reference: u16,
    settled: u16,
    top: u16,
    deficit: u16,
    steady: u8,
    hits: u8,
    misses: u8,
}

impl Learn {
    pub fn feed(&mut self, offset: u16, resting: bool, span: u16, least: u16) -> Option<u16> {
        // SAFETY: referência válida, com o mesmo formato da struct em C.
        let found = unsafe { learn_feed(self, offset, resting, span, least) };
        (found != 0).then_some(found)
    }
}

/// Filtro e rastro do Direct Trigger.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Direct {
    last: [u16; 2],
    value: u32,
    trail: u32,
    noise: u16,
    mask: u8,
    started: bool,
    quick: bool,
}

impl Direct {
    pub fn filter(&mut self, reading: u16, resting: bool) -> u16 {
        // SAFETY: referência válida, com o mesmo formato da struct em C.
        unsafe { direct_filter(self, reading, resting) }
    }

    pub fn margin(&self) -> u16 {
        // SAFETY: referência válida; a função só lê.
        unsafe { direct_margin(self) }
    }
}

/// Um switch da tabela, com ou sem espaçador.
#[derive(Clone, Copy)]
pub struct Curve(*const c_void, u8);

impl Curve {
    pub fn new(index: u8) -> Option<Self> {
        // SAFETY: `switch_at` aceita qualquer índice e devolve nulo fora da tabela.
        let switch = unsafe { switch_at(index) };
        (!switch.is_null()).then_some(Curve(switch, 0))
    }

    /// `units` de 0,05 mm.
    pub fn with_spacer(self, units: u8) -> Self {
        Curve(self.0, units)
    }

    pub fn depth(self, calibration: Calibration, reading: u16) -> u16 {
        // SAFETY: o ponteiro veio de `switch_at`, não é nulo e aponta para constante.
        unsafe { switch_depth(self.0, self.1, calibration, reading) }
    }

    pub fn travel(self) -> u16 {
        // SAFETY: idem.
        unsafe { switch_travel(self.0, self.1) }
    }
}

impl Config {
    pub fn shown(&self, depth: u16, travel: u16) -> u16 {
        // SAFETY: referência válida; a função só lê.
        unsafe { key_shown(self, depth, travel) }
    }

    pub fn is_valid(&self, travel: u16) -> bool {
        // SAFETY: referência válida; a função só lê.
        unsafe { key_config_valid(self, travel) }
    }
}

impl State {
    pub fn update(&mut self, config: &Config, depth: u16, travel: u16) -> bool {
        // SAFETY: referências válidas, com o mesmo formato das structs em C.
        unsafe { key_update(self, config, depth, travel) }
    }

    pub fn update_direct(
        &mut self,
        direct: &mut Direct,
        config: &Config,
        depth: u16,
        travel: u16,
        margin: u16,
    ) -> bool {
        // SAFETY: idem.
        unsafe { key_update_direct(self, direct, config, depth, travel, margin) }
    }
}

impl BottomCalibration {
    pub fn new(rest: u16, minimum: u16, noise: u16, hold: u16) -> Self {
        let mut b = BottomCalibration::default();
        // SAFETY: referência válida, com o mesmo formato da struct em C.
        unsafe { bottom_start(&mut b, rest, 500, minimum, noise, hold) };
        b
    }

    pub fn feed(&mut self, reading: u16) -> bool {
        // SAFETY: idem.
        unsafe { bottom_feed(self, reading) }
    }

    pub fn result(&self) -> Option<u16> {
        // SAFETY: idem.
        let bottom = unsafe { bottom_result(self) };
        (bottom != 0).then_some(bottom)
    }
}

#[cfg(test)]
mod tests;
