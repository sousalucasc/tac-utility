//! Teclas, ajustes e a regra de acionamento. Distâncias em micrômetros.

pub mod binding;
pub mod engine;
pub mod history;
pub mod layout;
pub mod light;
mod switches;

pub use binding::{Binding, Layer, Map, CATALOG};
pub use engine::KeyEngine;
pub use history::History;
pub use layout::{Key, KEYS};
pub use light::Light;
pub use switches::{LISTED, SWITCHES};

pub type Um = u16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeySettings {
    pub actuation: Um,
    pub rapid_trigger: bool,
    /// Direct Trigger: reage à velocidade do dedo. Só vale com o Rapid Trigger.
    pub direct: bool,
    /// Quando falso, `release` acompanha `press`.
    pub split: bool,
    pub press: Um,
    pub release: Um,
    pub continuous: bool,
    pub top_deadzone: Um,
    pub bottom_deadzone: Um,
    /// Índice em `SWITCHES`.
    pub switch: u8,
    /// Quanto um espaçador tira do curso. Múltiplo de `SPACER_STEP`.
    pub spacer: Um,
}

impl Default for KeySettings {
    fn default() -> Self {
        KeySettings {
            actuation: 1600,
            rapid_trigger: false,
            direct: false,
            split: false,
            press: 400,
            release: 400,
            continuous: false,
            top_deadzone: 0,
            bottom_deadzone: 150,
            switch: 0,
            spacer: 0,
        }
    }
}

pub const MIN_STEP: Um = 100;
/// Menor sensibilidade com o Direct Trigger.
pub const DIRECT_STEP: Um = 50;
pub const MAX_SENSITIVITY: Um = 2350;
pub const MAX_DEADZONE: Um = 1000;
pub const SPACER_STEP: Um = 50;
/// Maior espaçador, se sobrar curso.
pub const MAX_SPACER: Um = 3000;
/// Menor curso que um espaçador pode deixar.
pub const MIN_TRAVEL: Um = 2000;

impl KeySettings {
    /// Curso que a tecla faz, já com o espaçador.
    pub fn travel(&self) -> Um {
        SWITCHES[self.switch as usize].travel - self.spacer
    }

    pub fn max_spacer(&self) -> Um {
        MAX_SPACER.min(SWITCHES[self.switch as usize].travel - MIN_TRAVEL)
    }

    /// Troca o espaçador, ou o switch com o espaçador que já havia, sem deixar
    /// a tecla quase sem curso.
    pub fn set_switch(&mut self, switch: u8, spacer: Um) {
        self.switch = switch;
        self.spacer = (spacer / SPACER_STEP * SPACER_STEP).min(self.max_spacer());
        *self = self.clamped(self.travel());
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
            let (least, limit) = (self.least_sensitivity(), MAX_SENSITIVITY.min(max));
            self.press = self.press.clamp(least, limit);
            self.release = if self.split { self.release.clamp(least, limit) } else { self.press };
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

    pub fn is_direct(&self) -> bool {
        self.rapid_trigger && self.direct
    }

    pub fn least_sensitivity(&self) -> Um {
        if self.is_direct() {
            DIRECT_STEP
        } else {
            MIN_STEP
        }
    }

    /// Mesmo ajuste para o teclado, ainda que o app o mostre de outro jeito.
    pub fn same_as(&self, other: &Self) -> bool {
        let plain = |k: &Self| {
            let release = if k.split { k.release } else { k.press };
            KeySettings { split: release != k.press, release, direct: k.is_direct(), ..*k }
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
    /// A curva é a deste switch. Sem isso, os milímetros são estimados.
    pub measured: bool,
    /// O curso vem do fabricante ou de uma loja. Sem isso, é suposto.
    pub published: bool,
    /// Cores aproximadas, para o desenho.
    pub housing: u32,
    pub stem: u32,
}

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
    fn espacador_deixa_curso_e_ajusta_o_resto() {
        for switch in 0..SWITCHES.len() as u8 {
            let mut k = KeySettings {
                actuation: 3400,
                rapid_trigger: true,
                press: 2350,
                bottom_deadzone: 1000,
                ..Default::default()
            };
            k.set_switch(switch, 60_000);
            assert_eq!(k.travel(), MIN_TRAVEL.max(SWITCHES[switch as usize].travel - MAX_SPACER));
            let ceiling = k.travel() - k.bottom_deadzone;
            assert!(k.actuation < ceiling && k.press < ceiling, "{k:?}");
        }
    }

    #[test]
    fn a_lista_da_tela_tem_todos_uma_vez() {
        let mut ids = LISTED.to_vec();
        ids.sort();
        assert_eq!(ids, (0..SWITCHES.len() as u8).collect::<Vec<_>>());
    }

    #[test]
    fn rapid_trigger_desligado_preserva_a_sensibilidade() {
        let mut s = KeySettings { press: 0, release: 0, ..Default::default() };
        assert_eq!(s.clamped(4000), s);
        s.set_rapid_trigger(true);
        assert_eq!((s.press, s.release), (400, 400));
    }

    #[test]
    fn direct_trigger_desce_mais_e_so_vale_com_o_rapid() {
        let mut s = KeySettings { rapid_trigger: true, direct: true, press: 10, ..Default::default() };
        assert_eq!(s.clamped(4000).press, 50);
        s.direct = false;
        assert_eq!(s.clamped(4000).press, 100, "sem ele, volta ao mínimo de antes");
        let off = KeySettings { direct: true, ..Default::default() };
        assert!(!off.is_direct() && off.same_as(&KeySettings::default()));
    }

    #[test]
    fn separar_com_valores_iguais_nao_e_mudanca() {
        let s = KeySettings::default();
        assert!(s.same_as(&KeySettings { split: true, ..s }));
        assert!(!s.same_as(&KeySettings { split: true, release: 300, ..s }));
    }
}
