//! O que cada tecla faz: 4 bytes, no formato do firmware original.

use crate::KEYS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Binding(pub [u8; 4]);

pub type Map = [Binding; KEYS.len()];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Main,
    /// Vale enquanto Fn está apertada, em todos os perfis.
    Fn,
}

impl Layer {
    pub const ALL: [Layer; 2] = [Layer::Main, Layer::Fn];

    pub fn defaults(self) -> &'static Map {
        match self {
            Layer::Main => &MAIN,
            Layer::Fn => &FN,
        }
    }
}

const fn b(kind: u8, x: u8, y: u8, z: u8) -> Binding {
    Binding([kind, x, y, z])
}

const fn key(usage: u8) -> Binding {
    b(0, 0, usage, 0)
}

const fn media(usage: u16) -> Binding {
    b(3, 0, usage as u8, (usage >> 8) as u8)
}

impl Binding {
    /// Na camada principal a tecla não faz nada; na Fn, repete a principal.
    pub const NONE: Binding = b(0, 0, 0, 0);
    pub const FN_KEY: Binding = b(10, 1, 0, 0);
    /// Liga e desliga a trava das teclas Windows.
    pub const WIN_LOCK: Binding = b(10, 3, 0, 0);
    /// Liga e desliga a luz. Só existe no firmware próprio.
    pub const LIGHT_TOGGLE: Binding = b(0xFE, 1, 0, 0);
    /// Modo digitação: sem Rapid Trigger e sem SOCD. Só existe no firmware próprio.
    pub const TYPING: Binding = b(0xFE, 2, 0, 0);

    pub const fn profile(index: u8) -> Self {
        b(8, 0, 4, index)
    }

    /// Nome curto, para caber na tecla.
    pub fn label(self) -> String {
        if self == Self::NONE {
            return String::new();
        }
        if let Some((name, _)) = CATALOG.iter().flat_map(|(_, items)| *items).find(|(_, binding)| *binding == self) {
            return name.to_string();
        }
        match self.0 {
            // Combinação de até três teclas.
            [0, keys @ ..] => {
                let names: Vec<String> = keys.iter().filter(|u| **u != 0).map(|u| usage_name(*u)).collect();
                names.join("+")
            }
            [9, _, n, _] => format!("Macro {}", n + 1),
            _ => "Outra".into(),
        }
    }
}

fn usage_name(usage: u8) -> String {
    let named = CATALOG.iter().flat_map(|(_, items)| *items).find(|(_, binding)| *binding == key(usage));
    named.map_or_else(|| format!("{usage:#04x}"), |(name, _)| name.to_string())
}

/// Ações oferecidas na tela Remapear.
pub const CATALOG: &[(&str, &[(&str, Binding)])] = &[
    (
        "Letras e números",
        &[
            ("A", key(4)),
            ("B", key(5)),
            ("C", key(6)),
            ("D", key(7)),
            ("E", key(8)),
            ("F", key(9)),
            ("G", key(10)),
            ("H", key(11)),
            ("I", key(12)),
            ("J", key(13)),
            ("K", key(14)),
            ("L", key(15)),
            ("M", key(16)),
            ("N", key(17)),
            ("O", key(18)),
            ("P", key(19)),
            ("Q", key(20)),
            ("R", key(21)),
            ("S", key(22)),
            ("T", key(23)),
            ("U", key(24)),
            ("V", key(25)),
            ("W", key(26)),
            ("X", key(27)),
            ("Y", key(28)),
            ("Z", key(29)),
            ("1", key(30)),
            ("2", key(31)),
            ("3", key(32)),
            ("4", key(33)),
            ("5", key(34)),
            ("6", key(35)),
            ("7", key(36)),
            ("8", key(37)),
            ("9", key(38)),
            ("0", key(39)),
        ],
    ),
    (
        "Símbolos",
        &[
            ("-", key(45)),
            ("=", key(46)),
            ("[", key(47)),
            ("]", key(48)),
            ("\\", key(49)),
            (";", key(51)),
            ("'", key(52)),
            ("`", key(53)),
            (",", key(54)),
            (".", key(55)),
            ("/", key(56)),
            ("ISO", key(100)),
        ],
    ),
    (
        "Edição e navegação",
        &[
            ("Esc", key(41)),
            ("Tab", key(43)),
            ("Espaço", key(44)),
            ("Enter", key(40)),
            ("Backspace", key(42)),
            ("Del", key(76)),
            ("Ins", key(73)),
            ("Home", key(74)),
            ("End", key(77)),
            ("PgUp", key(75)),
            ("PgDn", key(78)),
            ("↑", key(82)),
            ("↓", key(81)),
            ("←", key(80)),
            ("→", key(79)),
            ("PrtSc", key(70)),
            ("ScrLk", key(71)),
            ("Pause", key(72)),
            ("Menu", key(101)),
        ],
    ),
    (
        "Modificadores",
        &[
            ("L-Ctrl", key(224)),
            ("L-Shift", key(225)),
            ("L-Alt", key(226)),
            ("L-Win", key(227)),
            ("R-Ctrl", key(228)),
            ("R-Shift", key(229)),
            ("AltGr", key(230)),
            ("R-Win", key(231)),
            ("Caps", key(57)),
            ("Fn", Binding::FN_KEY),
        ],
    ),
    (
        "Função",
        &[
            ("F1", key(58)),
            ("F2", key(59)),
            ("F3", key(60)),
            ("F4", key(61)),
            ("F5", key(62)),
            ("F6", key(63)),
            ("F7", key(64)),
            ("F8", key(65)),
            ("F9", key(66)),
            ("F10", key(67)),
            ("F11", key(68)),
            ("F12", key(69)),
            ("F13", key(104)),
            ("F14", key(105)),
            ("F15", key(106)),
            ("F16", key(107)),
            ("F17", key(108)),
            ("F18", key(109)),
            ("F19", key(110)),
            ("F20", key(111)),
            ("F21", key(112)),
            ("F22", key(113)),
            ("F23", key(114)),
            ("F24", key(115)),
        ],
    ),
    (
        "Teclado numérico",
        &[
            ("Num", key(83)),
            ("Num /", key(84)),
            ("Num *", key(85)),
            ("Num -", key(86)),
            ("Num +", key(87)),
            ("Num Ent", key(88)),
            ("Num 1", key(89)),
            ("Num 2", key(90)),
            ("Num 3", key(91)),
            ("Num 4", key(92)),
            ("Num 5", key(93)),
            ("Num 6", key(94)),
            ("Num 7", key(95)),
            ("Num 8", key(96)),
            ("Num 9", key(97)),
            ("Num 0", key(98)),
            ("Num .", key(99)),
        ],
    ),
    (
        "Mídia e atalhos",
        &[
            ("Tocar", media(0x00CD)),
            ("Próxima", media(0x00B5)),
            ("Anterior", media(0x00B6)),
            ("Parar", media(0x00B7)),
            ("Mudo", media(0x00E2)),
            ("Vol +", media(0x00E9)),
            ("Vol -", media(0x00EA)),
            ("Player", media(0x0183)),
            ("E-mail", media(0x018A)),
            ("Calc", media(0x0192)),
            ("PC", media(0x0194)),
            ("Buscar", media(0x0221)),
            ("Site", media(0x0223)),
        ],
    ),
    (
        "Mouse",
        &[
            ("Clique E", b(1, 0, 240, 0)),
            ("Clique D", b(1, 0, 241, 0)),
            ("Clique M", b(1, 0, 242, 0)),
            ("Voltar", b(1, 0, 243, 0)),
            ("Avançar", b(1, 0, 244, 0)),
            ("Rolar ↑", b(1, 0, 245, 1)),
            ("Rolar ↓", b(1, 0, 245, 255)),
        ],
    ),
    (
        "Teclado",
        &[
            ("Perfil 1", Binding::profile(0)),
            ("Perfil 2", Binding::profile(1)),
            ("Perfil 3", Binding::profile(2)),
            ("Perfil 4", Binding::profile(3)),
            ("Trava Win", Binding::WIN_LOCK),
            ("WASD", b(10, 10, 0, 0)),
            ("Digitar", Binding::TYPING),
            ("Luz", Binding::LIGHT_TOGGLE),
            ("Luz +", b(13, 2, 1, 0)),
            ("Luz -", b(13, 2, 2, 0)),
            ("Vel. +", b(13, 3, 2, 0)),
            ("Vel. -", b(13, 3, 1, 0)),
            ("Cor", b(13, 5, 1, 0)),
        ],
    ),
];

/// Mapas de fábrica, na ordem de `KEYS`.
#[rustfmt::skip]
const MAIN: Map = [
    b(0, 0, 41, 0), b(0, 0, 58, 0), b(0, 0, 59, 0), b(0, 0, 60, 0), b(0, 0, 61, 0), b(0, 0, 62, 0),
    b(0, 0, 63, 0), b(0, 0, 64, 0), b(0, 0, 65, 0), b(0, 0, 66, 0), b(0, 0, 67, 0), b(0, 0, 68, 0),
    b(0, 0, 69, 0), b(0, 0, 76, 0), b(0, 0, 73, 0), b(0, 0, 53, 0), b(0, 0, 30, 0), b(0, 0, 31, 0),
    b(0, 0, 32, 0), b(0, 0, 33, 0), b(0, 0, 34, 0), b(0, 0, 35, 0), b(0, 0, 36, 0), b(0, 0, 37, 0),
    b(0, 0, 38, 0), b(0, 0, 39, 0), b(0, 0, 45, 0), b(0, 0, 46, 0), b(0, 0, 42, 0), b(0, 0, 74, 0),
    b(0, 0, 43, 0), b(0, 0, 20, 0), b(0, 0, 26, 0), b(0, 0, 8, 0), b(0, 0, 21, 0), b(0, 0, 23, 0),
    b(0, 0, 28, 0), b(0, 0, 24, 0), b(0, 0, 12, 0), b(0, 0, 18, 0), b(0, 0, 19, 0), b(0, 0, 47, 0),
    b(0, 0, 48, 0), b(0, 0, 49, 0), b(0, 0, 75, 0), b(0, 0, 57, 0), b(0, 0, 4, 0), b(0, 0, 22, 0),
    b(0, 0, 7, 0), b(0, 0, 9, 0), b(0, 0, 10, 0), b(0, 0, 11, 0), b(0, 0, 13, 0), b(0, 0, 14, 0),
    b(0, 0, 15, 0), b(0, 0, 51, 0), b(0, 0, 52, 0), b(0, 0, 40, 0), b(0, 0, 78, 0), b(0, 0, 225, 0),
    b(0, 0, 29, 0), b(0, 0, 27, 0), b(0, 0, 6, 0), b(0, 0, 25, 0), b(0, 0, 5, 0), b(0, 0, 17, 0),
    b(0, 0, 16, 0), b(0, 0, 54, 0), b(0, 0, 55, 0), b(0, 0, 56, 0), b(0, 0, 229, 0), b(0, 0, 77, 0),
    b(0, 0, 82, 0), b(0, 0, 224, 0), b(0, 0, 227, 0), b(0, 0, 226, 0), b(0, 0, 44, 0), b(0, 0, 230, 0),
    b(10, 1, 0, 0), b(0, 0, 228, 0), b(0, 0, 80, 0), b(0, 0, 81, 0), b(0, 0, 79, 0),
];

#[rustfmt::skip]
const FN: Map = [
    b(0, 0, 53, 0), b(3, 0, 148, 1), b(3, 0, 138, 1), b(3, 0, 33, 2), b(3, 0, 35, 2), b(3, 0, 131, 1),
    b(3, 0, 205, 0), b(3, 0, 182, 0), b(3, 0, 181, 0), b(8, 0, 4, 0), b(8, 0, 4, 1), b(0, 0, 68, 0),
    b(0, 0, 69, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(10, 2, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0),
    b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0),
    b(13, 3, 1, 0), b(13, 3, 2, 0), b(0, 0, 76, 0), b(13, 1, 4, 0), b(0, 0, 0, 0), b(0, 0, 0, 0),
    b(10, 10, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 73, 0),
    b(0, 0, 0, 0), b(0, 0, 70, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(13, 5, 1, 0), b(13, 1, 5, 0), b(0, 0, 0, 0),
    b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(8, 0, 4, 0), b(8, 0, 4, 1), b(8, 0, 4, 2),
    b(8, 0, 4, 3), b(10, 12, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(13, 1, 6, 0), b(0, 0, 0, 0),
    b(0, 0, 0, 0), b(0, 0, 0, 0), b(3, 0, 146, 1), b(0, 0, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0),
    b(3, 0, 226, 0), b(3, 0, 234, 0), b(3, 0, 233, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(13, 1, 7, 0),
    b(13, 2, 1, 0), b(0, 0, 0, 0), b(10, 3, 0, 0), b(0, 0, 0, 0), b(0, 0, 0, 0), b(10, 11, 0, 0),
    b(0, 0, 0, 0), b(10, 23, 0, 0), b(13, 5, 0, 2), b(13, 2, 2, 0), b(13, 5, 0, 1),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalogo_sem_repeticao() {
        let all: Vec<_> = CATALOG.iter().flat_map(|(_, items)| *items).collect();
        assert_eq!(all.iter().map(|(name, _)| name).collect::<HashSet<_>>().len(), all.len());
        assert_eq!(all.iter().map(|(_, binding)| binding).collect::<HashSet<_>>().len(), all.len());
    }

    /// O mapa de fábrica veio do driver; as legendas, das fotos da placa.
    #[test]
    fn mapa_de_fabrica_bate_com_as_legendas() {
        for (k, binding) in KEYS.iter().zip(MAIN) {
            assert_eq!(binding.label(), k.label);
        }
    }

    #[test]
    fn nomes() {
        assert_eq!(b(0, 224, 6, 0).label(), "L-Ctrl+C");
        assert_eq!(b(9, 0, 2, 0).label(), "Macro 3");
        assert_eq!(b(10, 23, 0, 0).label(), "Outra");
        assert_eq!(Binding::NONE.label(), "");
    }
}
