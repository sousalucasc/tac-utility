//! Teclas, ajustes e a regra de acionamento. Distâncias em micrômetros.

pub mod engine;
pub mod history;
pub mod layout;

pub use engine::KeyEngine;
pub use history::History;
pub use layout::{Key, KEYS};

pub type Um = u16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeySettings {
    pub actuation: Um,
    pub rapid_trigger: bool,
    /// Quando falso, `release` acompanha `press`.
    pub split: bool,
    pub press: Um,
    pub release: Um,
    pub continuous: bool,
    pub top_deadzone: Um,
    pub bottom_deadzone: Um,
}

impl Default for KeySettings {
    fn default() -> Self {
        KeySettings {
            actuation: 1600,
            rapid_trigger: false,
            split: false,
            press: 400,
            release: 400,
            continuous: false,
            top_deadzone: 0,
            bottom_deadzone: 0,
        }
    }
}

pub const MIN_STEP: Um = 100;
pub const MAX_SENSITIVITY: Um = 2350;
pub const MAX_DEADZONE: Um = 1000;

impl KeySettings {
    /// Traz os valores para combinações possíveis: a atuação nunca fica dentro
    /// de uma deadzone.
    pub fn clamped(mut self, travel: Um) -> Self {
        self.top_deadzone = self.top_deadzone.min(MAX_DEADZONE);
        self.bottom_deadzone = self.bottom_deadzone.min(MAX_DEADZONE);
        let min = self.top_deadzone.max(MIN_STEP);
        let max = travel - self.bottom_deadzone.max(MIN_STEP);
        self.actuation = self.actuation.clamp(min, max);
        self.press = self.press.clamp(MIN_STEP, MAX_SENSITIVITY);
        self.release = if self.split { self.release.clamp(MIN_STEP, MAX_SENSITIVITY) } else { self.press };
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switch {
    pub brand: &'static str,
    pub name: &'static str,
    pub travel: Um,
    /// Curva medida nesta placa. Sem ela, os milímetros são estimados.
    pub measured: bool,
}

pub const SWITCHES: &[Switch] = &[
    Switch { brand: "Wooting", name: "Lekker Tikken", travel: 4000, measured: false },
    Switch { brand: "Akko", name: "Astrolink", travel: 3400, measured: false },
    Switch { brand: "Akko", name: "Glare", travel: 3400, measured: false },
    Switch { brand: "Akko", name: "AstroAim", travel: 3500, measured: false },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atuacao_fica_fora_das_deadzones() {
        let s = KeySettings { actuation: 3950, bottom_deadzone: 300, ..Default::default() };
        assert_eq!(s.clamped(4000).actuation, 3700);
        let s = KeySettings { actuation: 100, top_deadzone: 500, ..Default::default() };
        assert_eq!(s.clamped(4000).actuation, 500);
    }

    #[test]
    fn sem_separar_a_soltura_acompanha() {
        let s = KeySettings { press: 700, release: 200, ..Default::default() };
        assert_eq!(s.clamped(4000).release, 700);
        assert_eq!(KeySettings { split: true, ..s }.clamped(4000).release, 200);
    }
}
