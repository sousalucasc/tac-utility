use model::{Binding, Layer, Light, Map, Settings, Um, GENERIC_SWITCH, KEYS, SWITCHES};
use proto_akko::{Options, ProfileIndex};

use crate::{akko, own, Keyboard, Problem};

/// Curso máximo na escala do firmware original, para o perfil genérico.
pub const NOMINAL_TRAVEL: Um = SWITCHES[GENERIC_SWITCH as usize].travel;
pub(crate) const RAPID_TRIGGER: u16 = 0x80;
const ATTEMPTS: usize = 4;

/// Configuração lida do teclado.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub version: u16,
    pub profile: ProfileIndex,
    pub polling_hz: u16,
    pub settings: Settings,
    /// `None` se o app não souber mudar a luz deste firmware.
    pub light: Option<Light>,
    /// Aprende o fundo das teclas no uso? `None` se o firmware não souber.
    pub auto_calibration: Option<bool>,
    pub firmware: Firmware,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Firmware {
    /// O original, da Akko.
    Akko(Akko),
    /// O nosso, em `firmware/libhmk`.
    Own { confirmed: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Akko {
    pub options: Options,
    /// Modo de cada tecla como veio, para não perder funções que o app não edita.
    pub(crate) modes: [u16; KEYS.len()],
    /// Código do switch escolhido no teclado, se for o mesmo em todas as teclas.
    pub switch: Option<u16>,
}

impl Snapshot {
    pub fn read(keyboard: &mut impl Keyboard) -> Result<Self, Problem> {
        let mut previous = None;
        for _ in 0..ATTEMPTS {
            let current = keyboard.read_once()?;
            if current.is_some() && (current == previous || !keyboard.needs_two_reads()) {
                return Ok(current.unwrap());
            }
            previous = current;
        }
        Err(Problem::Unstable)
    }

    pub fn is_own(&self) -> bool {
        matches!(self.firmware, Firmware::Own { .. })
    }

    /// O firmware conhece a lista completa de switches e o espaçador?
    pub fn all_switches(&self) -> bool {
        self.is_own() && self.version >= proto_hmk::ALL_SWITCHES
    }

    pub fn has_direct(&self) -> bool {
        self.is_own() && self.version >= proto_hmk::DIRECT_TRIGGER
    }

    /// Quantas gravações faltam para chegar em `target`. `None` se algum valor
    /// não for aceitável.
    pub fn changes_to(&self, target: &Settings) -> Option<usize> {
        match &self.firmware {
            Firmware::Akko(akko) => Some(akko::changes(self, akko, target)?.iter().map(Vec::len).sum()),
            Firmware::Own { .. } => Some(own::changes(self, target)?.len()),
        }
    }

    pub fn matches(&self, settings: &Settings) -> bool {
        self.settings.same_as(settings)
    }

    pub fn supports(&self, binding: Binding) -> bool {
        let since = match binding {
            Binding::LIGHT_TOGGLE => proto_hmk::LIGHT_TOGGLE,
            Binding::WIN_LOCK => proto_hmk::LIGHT,
            _ => 0,
        };
        match self.is_own() {
            true => self.version >= since && own::supports(binding),
            false => binding != Binding::LIGHT_TOGGLE,
        }
    }

    /// Mapa de fábrica neste firmware.
    pub fn factory(&self, layer: Layer) -> Map {
        let mut map = layer.defaults().map(|b| if self.supports(b) { b } else { Binding::NONE });
        if layer == Layer::Fn && self.supports(Binding::LIGHT_TOGGLE) {
            let l = KEYS.iter().position(|k| k.label == "L").unwrap();
            map[l] = Binding::LIGHT_TOGGLE;
        }
        map
    }

    /// Traz ajustes de um arquivo, que pode ser do outro firmware, para o que
    /// este sabe fazer.
    pub fn accept(&self, mut settings: Settings) -> Settings {
        for layer in Layer::ALL {
            let (defaults, factory) = (layer.defaults(), self.factory(layer));
            for (key, binding) in settings.map_mut(layer).iter_mut().enumerate() {
                // Quem nunca mexeu na tecla fica com a de fábrica deste firmware.
                if *binding == defaults[key] {
                    *binding = factory[key];
                } else if !self.supports(*binding) {
                    *binding = Binding::NONE;
                }
            }
        }
        for key in &mut settings.keys {
            if !self.has_direct() && key.direct {
                key.direct = false;
                *key = key.clamped(key.travel());
            }
            if self.is_own() {
                let known = self.all_switches() || key.switch < proto_hmk::OLD_SWITCHES;
                let spacer = if self.all_switches() { key.spacer } else { 0 };
                key.set_switch(if known { key.switch } else { GENERIC_SWITCH }, spacer);
            } else {
                (key.switch, key.spacer, key.continuous) = (GENERIC_SWITCH, 0, false);
            }
        }
        settings
    }

    /// Estado de exemplo para testes de interface, com o firmware original.
    pub fn example(mut settings: Settings) -> Self {
        settings.keys.iter_mut().for_each(|k| k.switch = GENERIC_SWITCH);
        Snapshot {
            version: 0x0503,
            profile: ProfileIndex::new(0).unwrap(),
            polling_hz: 8000,
            light: None,
            auto_calibration: None,
            firmware: Firmware::Akko(Akko {
                options: Options { second_fn: true, anti_mistouch: false, rt_stability: 0 },
                modes: settings.keys.map(|k| if k.rapid_trigger { RAPID_TRIGGER } else { 0 }),
                switch: Some(0),
            }),
            settings,
        }
    }

    /// O mesmo, com o firmware próprio.
    pub fn example_own(settings: Settings) -> Self {
        let firmware = Firmware::Own { confirmed: true };
        let version = crate::update::Image::OWN_VERSION;
        let light = Some(Light::OFF);
        let auto_calibration = Some(false);
        let mut snapshot = Snapshot { version, firmware, light, auto_calibration, ..Self::example(settings.clone()) };
        snapshot.settings = snapshot.accept(settings);
        snapshot
    }
}
