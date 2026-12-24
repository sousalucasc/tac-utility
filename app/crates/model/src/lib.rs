//! Teclas, ajustes e a regra de acionamento. Distâncias em micrômetros.

pub mod binding;
pub mod engine;
pub mod history;
pub mod layout;

pub use binding::{Binding, Layer, Map, CATALOG};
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
    /// Índice em `SWITCHES`.
    pub switch: u8,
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
            switch: 0,
        }
    }
}

pub const MIN_STEP: Um = 100;
pub const MAX_SENSITIVITY: Um = 2350;
pub const MAX_DEADZONE: Um = 1000;

impl KeySettings {
    pub fn travel(&self) -> Um {
        SWITCHES[self.switch as usize].travel
    }

    /// Traz os valores para combinações possíveis: a atuação nunca fica dentro
    /// de uma deadzone.
    pub fn clamped(mut self, travel: Um) -> Self {
        self.top_deadzone = self.top_deadzone.min(MAX_DEADZONE);
        self.bottom_deadzone = self.bottom_deadzone.min(MAX_DEADZONE);
        let min = self.top_deadzone.max(MIN_STEP);
        // Dentro da folga do fundo a posição não muda mais: a atuação fica antes.
        let max = travel - self.bottom_deadzone - MIN_STEP;
        self.actuation = self.actuation.clamp(min, max);
        // Com o Rapid Trigger desligado, a sensibilidade guardada não muda.
        if self.rapid_trigger {
            self.press = self.press.clamp(MIN_STEP, MAX_SENSITIVITY);
            self.release = if self.split { self.release.clamp(MIN_STEP, MAX_SENSITIVITY) } else { self.press };
        }
        self
    }

    /// Liga ou desliga o Rapid Trigger. Uma tecla que nunca teve sensibilidade
    /// recebe a padrão.
    pub fn set_rapid_trigger(&mut self, on: bool) {
        self.rapid_trigger = on;
        if on && self.press == 0 {
            let default = KeySettings::default();
            (self.press, self.release, self.split) = (default.press, default.release, false);
        }
    }

    /// Mesmo ajuste para o teclado, ainda que o app o mostre de outro jeito.
    pub fn same_as(&self, other: &Self) -> bool {
        let plain = |k: &Self| {
            let release = if k.split { k.release } else { k.press };
            KeySettings { split: release != k.press, release, ..*k }
        };
        plain(self) == plain(other)
    }
}

pub type Keys = [KeySettings; KEYS.len()];

/// Tudo o que o app edita em um perfil. A camada Fn é comum aos perfis.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub keys: Keys,
    pub main: Map,
    pub fn_layer: Map,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            keys: [KeySettings::default(); KEYS.len()],
            main: *Layer::Main.defaults(),
            fn_layer: *Layer::Fn.defaults(),
        }
    }
}

impl Settings {
    pub fn map(&self, layer: Layer) -> &Map {
        match layer {
            Layer::Main => &self.main,
            Layer::Fn => &self.fn_layer,
        }
    }

    pub fn map_mut(&mut self, layer: Layer) -> &mut Map {
        match layer {
            Layer::Main => &mut self.main,
            Layer::Fn => &mut self.fn_layer,
        }
    }

    pub fn same_as(&self, other: &Self) -> bool {
        self.main == other.main
            && self.fn_layer == other.fn_layer
            && self.keys.iter().zip(&other.keys).all(|(a, b)| a.same_as(b))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switch {
    pub brand: &'static str,
    pub name: &'static str,
    pub travel: Um,
    /// Sem medição, os milímetros são estimados.
    pub measured: bool,
}

/// Na ordem de `firmware/nucleo/curvas.h`. As curvas medidas são as que a Akko
/// usa para cada família de switch.
pub const SWITCHES: &[Switch] = &[
    Switch { brand: "Wooting", name: "Lekker Tikken", travel: 4000, measured: false },
    Switch { brand: "Gateron", name: "Genérico", travel: 3500, measured: true },
    Switch { brand: "Kailh", name: "Magnetic Jade", travel: 3550, measured: true },
    Switch { brand: "TTC", name: "King", travel: 3450, measured: true },
    Switch { brand: "Ketai", name: "Ketai", travel: 3500, measured: true },
    Switch { brand: "Akko", name: "Astrolink", travel: 3500, measured: true },
    Switch { brand: "Outros", name: "Magnetic White", travel: 3500, measured: true },
    Switch { brand: "Outros", name: "Uranus", travel: 3450, measured: true },
];

/// O que o firmware da Akko usa neste teclado, para qualquer switch.
pub const GENERIC_SWITCH: u8 = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atuacao_fica_fora_das_deadzones() {
        let s = KeySettings { actuation: 3950, bottom_deadzone: 300, ..Default::default() };
        assert_eq!(s.clamped(4000).actuation, 3600);
        let s = KeySettings { actuation: 100, top_deadzone: 500, ..Default::default() };
        assert_eq!(s.clamped(4000).actuation, 500);
    }

    #[test]
    fn sem_separar_a_soltura_acompanha() {
        let s = KeySettings { rapid_trigger: true, press: 700, release: 200, ..Default::default() };
        assert_eq!(s.clamped(4000).release, 700);
        assert_eq!(KeySettings { split: true, ..s }.clamped(4000).release, 200);
    }

    #[test]
    fn rapid_trigger_desligado_preserva_a_sensibilidade() {
        let mut s = KeySettings { press: 0, release: 0, ..Default::default() };
        assert_eq!(s.clamped(4000), s);
        s.set_rapid_trigger(true);
        assert_eq!((s.press, s.release), (400, 400));
    }

    #[test]
    fn separar_com_valores_iguais_nao_e_mudanca() {
        let s = KeySettings::default();
        assert!(s.same_as(&KeySettings { split: true, ..s }));
        assert!(!s.same_as(&KeySettings { split: true, release: 300, ..s }));
    }
}
