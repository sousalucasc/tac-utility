//! Comandos do firmware próprio (`firmware/libhmk`). Só monta e lê bytes.

mod keycode;

pub use keycode::{binding, keycode};

use model::{KeySettings, Layer, Light, Rule, Socd, Um, KEYS, SPACER_STEP, SWITCHES};

pub const VID: u16 = 0xAB50;
pub const PID: u16 = 0xAB75;
pub const USAGE_PAGE: u16 = 0xFFAB;
pub const USAGE: u16 = 0xAB;

/// O número do relatório, sempre zero, e o conteúdo.
pub type Packet = [u8; 65];
pub type Reply = [u8; 64];

/// Posições da matriz, 7 delas sem tecla.
pub const POSITIONS: usize = 90;
/// Apertos completos para a calibração aceitar a tecla.
pub const PRESSES: u8 = 1;
/// Primeira versão que diz a posição nas leituras em partes.
pub const TELLS_PART: u16 = 0x0103;
/// Primeira versão com a lista completa de switches e o espaçador.
pub const ALL_SWITCHES: u16 = 0x0104;
/// Primeira versão com a luz e a trava da tecla Windows.
pub const LIGHT: u16 = 0x0108;
/// Primeira versão com o atalho que liga e desliga a luz.
pub const LIGHT_TOGGLE: u16 = 0x0109;
/// Primeira versão que aprende o fundo das teclas no uso.
pub const AUTO_CALIBRATION: u16 = 0x0120;
/// Primeira versão com os pares de SOCD prontos para usar. As anteriores prendem
/// uma tecla apertada na troca de perfil.
pub const SOCD: u16 = 0x0210;
/// Primeira versão com o modo digitação.
pub const TYPING: u16 = 0x0220;
/// Primeira versão em que o app oferece 0,05 mm.
pub const FINE_STEP: u16 = 0x0220;
/// Lugares para teclas avançadas em cada perfil, e o tamanho de cada um.
pub const SLOTS: usize = 16;
pub const SLOT_SIZE: usize = 12;
pub type RawSlot = [u8; SLOT_SIZE];
/// Switches que as versões anteriores conhecem.
pub const OLD_SWITCHES: u8 = 8;

const ACTUATION_SIZE: usize = 14;
const ACTUATIONS: usize = 4;
const KEYCODES: usize = 59;
const DEPTHS: usize = 31;
const FAILED: u8 = 255;

/// Posição da tecla no firmware próprio. `slot` é a posição no da Akko, que
/// percorre a mesma matriz por coluna.
pub fn position(key: usize) -> u8 {
    let slot = KEYS[key].slot;
    slot % 6 * 15 + slot / 6
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Identity,
    /// Liga de novo, e mede o repouso das teclas. Não responde.
    Reboot,
    Profile,
    Options,
    /// Os 16 bits de `options`, com o que o app não conhece como veio.
    SetOptions(u16),
    SelectProfile(u8),
    /// Aprova o firmware: sem isto, ele volta para atualização em 3 partidas.
    Confirm,
    Keymap {
        profile: u8,
        layer: Layer,
        from: u8,
    },
    /// Até 59 posições seguidas.
    SetKeymap {
        profile: u8,
        layer: Layer,
        from: u8,
        keycodes: Vec<u8>,
    },
    Actuation {
        profile: u8,
        from: u8,
    },
    /// Até 4 posições seguidas.
    SetActuation {
        profile: u8,
        from: u8,
        keys: Vec<KeySettings>,
    },
    /// Teclas avançadas, a partir deste lugar.
    Advanced {
        profile: u8,
        slot: u8,
    },
    SetAdvanced {
        profile: u8,
        slot: u8,
        raw: RawSlot,
    },
    Depths {
        from: u8,
    },
    /// Leitura crua dos sensores.
    Sensors {
        from: u8,
    },
    Light,
    /// Sem `save`, a cor vale até desligar o teclado.
    SetLight {
        light: Light,
        save: bool,
    },
    /// Reinicia no modo de atualização do bootloader original. Não responde.
    UpdateMode,

    StartCalibration,
    CalibrationStatus,
    FinishCalibration,
    CancelCalibration,
}

impl Request {
    /// Quantas posições cabem em uma resposta ou gravação.
    pub const KEYMAP_CHUNK: usize = KEYCODES;
    pub const ACTUATION_CHUNK: usize = ACTUATIONS;
    pub const DEPTH_CHUNK: usize = DEPTHS;
    pub const SLOT_CHUNK: usize = 5;

    fn id(&self) -> u8 {
        match self {
            Request::Identity => 0,
            Request::Reboot => 1,
            Request::Sensors { .. } => 5,
            Request::Profile => 8,
            Request::Options => 9,
            Request::SetOptions(_) => 10,
            Request::UpdateMode => 64,
            Request::Confirm => 65,
            Request::StartCalibration => 66,
            Request::CalibrationStatus => 67,
            Request::FinishCalibration => 68,
            Request::CancelCalibration => 69,
            Request::Depths { .. } => 70,
            Request::SelectProfile(_) => 71,
            Request::Light => 73,
            Request::SetLight { .. } => 74,
            Request::Keymap { .. } => 128,
            Request::SetKeymap { .. } => 129,
            Request::Actuation { .. } => 130,
            Request::SetActuation { .. } => 131,
            Request::Advanced { .. } => 132,
            Request::SetAdvanced { .. } => 133,
        }
    }

    pub fn encode(&self) -> Packet {
        let mut bytes = vec![0, self.id()];
        match self {
            Request::SelectProfile(p) => bytes.push(*p),
            Request::SetOptions(raw) => bytes.extend(raw.to_le_bytes()),
            Request::SetLight { light, save } => {
                bytes.extend(light.color);
                bytes.extend([light.brightness, *save as u8]);
            }
            Request::Keymap { profile, layer, from } => bytes.extend([*profile, *layer as u8, *from]),
            Request::SetKeymap { profile, layer, from, keycodes } => {
                bytes.extend([*profile, *layer as u8, *from, keycodes.len() as u8]);
                bytes.extend(keycodes);
            }
            Request::Actuation { profile, from } => bytes.extend([*profile, *from]),
            Request::SetActuation { profile, from, keys } => {
                bytes.extend([*profile, *from, keys.len() as u8]);
                keys.iter().for_each(|k| bytes.extend(encode_key(k)));
            }
            Request::Advanced { profile, slot } => bytes.extend([*profile, slot_offset(*slot), 0]),
            Request::SetAdvanced { profile, slot, raw } => {
                bytes.extend([*profile, slot_offset(*slot), 0, SLOT_SIZE as u8]);
                bytes.extend(raw);
            }
            Request::Depths { from } | Request::Sensors { from } => bytes.push(*from),
            _ => {}
        }
        let mut packet = [0; 65];
        packet[..bytes.len()].copy_from_slice(&bytes);
        packet
    }

    /// O firmware repete o número do comando que deu certo.
    pub fn accepted(&self, reply: &Reply) -> bool {
        reply[0] == self.id()
    }

    /// A resposta é da posição pedida? Só a partir da versão 1.03 o firmware diz
    /// a posição, no último byte.
    pub fn same_part(&self, reply: &Reply) -> bool {
        match self {
            Request::Depths { from } | Request::Keymap { from, .. } | Request::Actuation { from, .. } => {
                reply[63] == *from
            }
            Request::Advanced { slot, .. } => reply[63] == slot_offset(*slot),
            _ => true,
        }
    }
}

/// O firmware entendeu, mas não aceitou.
pub fn refused(reply: &Reply) -> bool {
    reply[0] == FAILED
}

fn slot_offset(slot: u8) -> u8 {
    slot * SLOT_SIZE as u8
}

/// O que há em um lugar de tecla avançada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Empty,
    Socd(Socd),
    /// Algo que o app não edita, e por isso não mexe.
    Other,
}

const NO_TYPE: u8 = 0;
const SOCD_TYPE: u8 = 1;

/// Os lugares de uma resposta de `Advanced`.
pub fn raw_slots(r: &Reply) -> [RawSlot; Request::SLOT_CHUNK] {
    std::array::from_fn(|i| std::array::from_fn(|b| r[2 + i * SLOT_SIZE + b]))
}

pub fn slot(raw: &RawSlot) -> Slot {
    let key = |at: u8| (0..KEYS.len()).find(|k| position(*k) == at);
    match *raw {
        [_, _, NO_TYPE, ..] => Slot::Empty,
        // O zero depois da regra é o ponto em que valeriam as duas, que o app não usa.
        [0, a, SOCD_TYPE, b, rule, 0, ..] if a != b => match (key(a), key(b), Rule::ALL.get(rule as usize)) {
            (Some(a), Some(b), Some(rule)) => Slot::Socd(Socd { keys: [a, b], rule: *rule }),
            _ => Slot::Other,
        },
        _ => Slot::Other,
    }
}

pub fn raw_socd(pair: Option<&Socd>) -> RawSlot {
    let mut raw = [0; SLOT_SIZE];
    if let Some(Socd { keys: [a, b], rule }) = pair {
        raw[1..5].copy_from_slice(&[position(*a), SOCD_TYPE, position(*b), *rule as u8]);
    }
    raw
}

fn encode_key(k: &KeySettings) -> [u8; ACTUATION_SIZE] {
    let release = if k.split { k.release } else { k.press };
    let mut bytes = [0; ACTUATION_SIZE];
    for (at, um) in [k.actuation, k.top_deadzone, k.bottom_deadzone, k.press, release].into_iter().enumerate() {
        bytes[2 * at..2 * at + 2].copy_from_slice(&um.to_le_bytes());
    }
    bytes[10] = k.rapid_trigger as u8;
    bytes[11] = k.continuous as u8;
    bytes[12] = k.switch;
    bytes[13] = (k.spacer / SPACER_STEP) as u8;
    bytes
}

fn decode_key(b: &[u8]) -> Option<KeySettings> {
    let um = |at: usize| u16::from_le_bytes([b[2 * at], b[2 * at + 1]]);
    let flag = |v: u8| (v <= 1).then_some(v == 1);
    let mut key = KeySettings {
        actuation: um(0),
        top_deadzone: um(1),
        bottom_deadzone: um(2),
        press: um(3),
        release: um(4),
        split: um(3) != um(4),
        // Até a 2.1, 2 era o Direct Trigger. Vale como o Rapid.
        rapid_trigger: (b[10] <= 2).then_some(b[10] > 0)?,
        continuous: flag(b[11])?,
        switch: ((b[12] as usize) < SWITCHES.len()).then_some(b[12])?,
        spacer: 0,
    };
    // Um espaçador grande demais não vale, como no firmware.
    let spacer = b[13] as Um * SPACER_STEP;
    key.spacer = if spacer <= key.max_spacer() { spacer } else { 0 };
    Some(key)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub version: u16,
    pub confirmed: bool,
    /// Por que ligou desta vez. Ver `reset_reason`.
    pub reset_flags: u8,
    pub uptime_ms: u32,
}

impl Identity {
    pub fn reset_reason(&self) -> &'static str {
        match self.reset_flags {
            f if f & 0x20 != 0 => "cão de guarda: o firmware travou",
            f if f & 0x10 != 0 => "reinício pedido pelo firmware",
            f if f & 0x08 != 0 => "energia ligada",
            f if f & 0x04 != 0 => "pino de reset",
            _ => "desconhecido",
        }
    }
}

pub fn identity(r: &Reply) -> Option<Identity> {
    (r[0] == 0 && &r[3..11] == b"TAC75HE\0").then_some(Identity {
        version: u16::from_le_bytes([r[1], r[2]]),
        confirmed: r[11] == 1,
        reset_flags: r[12],
        uptime_ms: u32::from_le_bytes([r[13], r[14], r[15], r[16]]),
    })
}

pub fn polling_hz(r: &Reply) -> u16 {
    if r[1] & 0b100 != 0 {
        8000
    } else {
        1000
    }
}

const AUTO_CALIBRATION_BIT: u16 = 1 << 3;

pub fn options(r: &Reply) -> u16 {
    u16::from_le_bytes([r[1], r[2]])
}

pub fn auto_calibration(options: u16) -> bool {
    options & AUTO_CALIBRATION_BIT != 0
}

pub fn with_auto_calibration(options: u16, on: bool) -> u16 {
    options & !AUTO_CALIBRATION_BIT | if on { AUTO_CALIBRATION_BIT } else { 0 }
}

pub fn light(r: &Reply) -> Light {
    Light { color: [r[1], r[2], r[3]], brightness: r[4] }
}

/// Teclas de uma resposta de `Actuation`. `None` se algum valor não existir.
pub fn actuations(r: &Reply) -> Option<Vec<KeySettings>> {
    r[1..][..ACTUATION_SIZE * ACTUATIONS].chunks_exact(ACTUATION_SIZE).map(decode_key).collect()
}

pub fn depths(r: &Reply) -> [u16; DEPTHS] {
    std::array::from_fn(|i| u16::from_le_bytes([r[1 + 2 * i], r[2 + 2 * i]]))
}

const SENSORS: usize = 21;

pub fn sensors(r: &Reply) -> [u16; SENSORS] {
    std::array::from_fn(|i| u16::from_le_bytes([r[1 + 3 * i], r[2 + 3 * i]]))
}

/// As 7 posições sem tecla leem quase o máximo, de 3470 a 3930 no teclado do
/// usuário, e as teclas soltas ficam entre 1400 e 1850. Outra ligação dos sensores tiraria os vazios do lugar. Tolera
/// algumas teclas apertadas.
pub fn board_matches(sensors: &[u16]) -> bool {
    let keys: Vec<usize> = (0..KEYS.len()).map(|k| position(k) as usize).collect();
    let empty_ok = (0..POSITIONS).filter(|p| !keys.contains(p)).all(|p| sensors[p] > 3000);
    let strange = keys.iter().filter(|p| !(700..2000).contains(&sensors[**p])).count();
    sensors.len() == POSITIONS && empty_ok && strange <= 6
}

/// Apertos completos de cada tecla, na ordem de `KEYS`.
pub fn presses(r: &Reply) -> [u8; KEYS.len()] {
    std::array::from_fn(|key| {
        let at = position(key);
        r[1 + at as usize / 2] >> (at % 2 * 4) & 15
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn posicoes_batem_com_o_levantamento_da_placa() {
        let table = include_str!("../../../../tac75-specs/dados/matriz-teclas.csv");
        let rows: Vec<(u8, u8)> = table
            .lines()
            .skip(1)
            .map(|line| {
                // A tecla da vírgula aparece entre aspas.
                let mut f = line.rsplit(',');
                let (_, akko, _, _, own) = (f.next(), f.next(), f.next(), f.next(), f.next());
                (akko.unwrap().parse().unwrap(), own.unwrap().parse::<u8>().unwrap() - 1)
            })
            .collect();
        assert_eq!(rows.len(), KEYS.len());
        for (key, k) in KEYS.iter().enumerate() {
            assert!(rows.contains(&(k.slot, position(key))), "{}", k.label);
        }
        assert_eq!((0..KEYS.len()).map(position).collect::<HashSet<_>>().len(), KEYS.len());
    }

    #[test]
    fn tecla_vai_e_volta() {
        let k = KeySettings {
            actuation: 1234,
            rapid_trigger: true,
            split: true,
            press: 100,
            release: 250,
            continuous: true,
            top_deadzone: 50,
            bottom_deadzone: 150,
            switch: 40,
            spacer: 450,
        };
        let request = Request::SetActuation { profile: 2, from: 7, keys: vec![k; 4] };
        let packet = request.encode();
        assert_eq!(packet[..5], [0, 131, 2, 7, 4]);
        let mut reply = [0; 64];
        reply[1..57].copy_from_slice(&packet[5..61]);
        assert_eq!(actuations(&reply).unwrap(), [k; 4]);
        reply[1 + 10] = 2;
        assert_eq!(actuations(&reply).unwrap(), [k; 4], "era o Direct Trigger");
        reply[1 + 13] = 255;
        assert_eq!(actuations(&reply).unwrap()[0].spacer, 0);
        reply[1 + 12] = 200;
        assert_eq!(actuations(&reply), None);
    }

    #[test]
    fn sensores_reais_sao_aceitos_e_trocados_nao() {
        let csv = include_str!("../../../../tac75-specs/dados/sensores-firmware-proprio-2026-12-24.csv");
        let real: Vec<u16> = csv.lines().skip(1).map(|l| l.split(',').nth(1).unwrap().parse().unwrap()).collect();
        assert!(board_matches(&real));
        // Trocar duas linhas ou duas colunas que tenham vazios é percebido.
        let row = |r: usize| (0..15).map(move |c| r * 15 + c);
        let mut swapped = real.clone();
        row(4).zip(row(0)).for_each(|(a, b)| swapped.swap(a, b));
        assert!(!board_matches(&swapped));
        let mut swapped = real.clone();
        (0..6).for_each(|r| swapped.swap(r * 15 + 1, r * 15 + 2));
        assert!(!board_matches(&swapped));
        // Algumas teclas apertadas não atrapalham.
        let mut held = real;
        [0, 16, 48].into_iter().for_each(|p| held[p] = 2600);
        assert!(board_matches(&held));
    }

    #[test]
    fn so_aceita_o_nosso_firmware() {
        let mut reply = [0; 64];
        reply[1..12].copy_from_slice(b"\x00\x01TAC75HE\0\x01");
        let id = identity(&reply).unwrap();
        assert_eq!((id.version, id.confirmed), (0x0100, true));
        // A libhmk comum, com o mesmo VID e PID, só manda a versão.
        reply[3..].fill(0);
        assert_eq!(identity(&reply), None);
    }

    #[test]
    fn resposta_de_outra_posicao_e_recusada() {
        let mut reply = [0; 64];
        (reply[0], reply[63]) = (70, 31);
        assert!(Request::Depths { from: 31 }.same_part(&reply));
        assert!(!Request::Depths { from: 62 }.same_part(&reply));
        assert!(Request::Profile.same_part(&reply));
    }

    #[test]
    fn par_vai_e_volta() {
        for (n, rule) in Rule::ALL.into_iter().enumerate() {
            let pair = Socd { keys: [3, 70], rule };
            let raw = raw_socd(Some(&pair));
            assert_eq!(raw[..6], [0, position(3), 1, position(70), n as u8, 0]);
            assert_eq!(slot(&raw), Slot::Socd(pair));
        }
        assert_eq!(slot(&raw_socd(None)), Slot::Empty);
        // Outra função, outra camada e uma posição sem tecla ficam como estão.
        let empty = (0..POSITIONS as u8).find(|p| (0..KEYS.len()).all(|k| position(k) != *p)).unwrap();
        for raw in [[0, 1, 2, 5, 0, 0], [1, 1, 1, 5, 0, 0], [0, 1, 1, empty, 0, 0], [0, 1, 1, 5, 9, 0]] {
            let mut full = [0; SLOT_SIZE];
            full[..6].copy_from_slice(&raw);
            assert_eq!(slot(&full), Slot::Other, "{raw:?}");
        }
        let request = Request::SetAdvanced { profile: 2, slot: 15, raw: [7; SLOT_SIZE] };
        assert_eq!(request.encode()[..7], [0, 133, 2, 180, 0, 12, 7]);
    }

    #[test]
    fn gravacao_cheia_cabe_no_pacote() {
        let full = Request::SetKeymap { profile: 3, layer: Layer::Fn, from: 0, keycodes: vec![7; KEYCODES] };
        assert_eq!(full.encode()[..6], [0, 129, 3, 1, 0, 59]);
        let mut failed = [0; 64];
        failed[0] = 255;
        assert!(!full.accepted(&failed));
    }
}
