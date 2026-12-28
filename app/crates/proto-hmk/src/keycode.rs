//! Tradução entre as ações do app, no formato da Akko, e as da libhmk.

use model::{Binding, Layer};

const NO: u8 = 0;
const TRANSPARENT: u8 = 1;
const FN: u8 = 0xC1;
const PROFILE: u8 = 0xC8;
const WIN_LOCK: u8 = 0xD5;
const LIGHT_TOGGLE: u8 = 0xD6;
const TYPING: u8 = 0xD7;

/// Códigos HID de teclado, na ordem da libhmk a partir de 0x02.
const KEYBOARD: [u8; 105] = [
    4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33,
    34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62,
    63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91,
    92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 104, 105, 106, 107, 108, 109, 110,
];
/// De F20 a F24. O 0x66, entre Menu e F13, não existe na libhmk.
const F20: u8 = 0x6B;
const MODIFIERS: u8 = 0x7B;
/// Códigos HID de mídia, na ordem da libhmk a partir de 0x86.
const MEDIA: [u16; 17] = [
    0x00E2, 0x00E9, 0x00EA, 0x00B5, 0x00B6, 0x00B7, 0x00CD, 0x0183, 0x018A, 0x0192, 0x0194, 0x0221, 0x0223, 0x0224,
    0x0225, 0x0227, 0x022A,
];
const FIRST_MEDIA: u8 = 0x86;
const MOUSE: u8 = 0x9B;

/// Código da ação neste firmware. `None` para o que ele não faz: luzes,
/// combinações, macros e roda do mouse.
pub fn keycode(binding: Binding, layer: Layer) -> Option<u8> {
    if binding == Binding::NONE {
        return Some(if layer == Layer::Fn { TRANSPARENT } else { NO });
    }
    if binding == Binding::FN_KEY {
        return Some(FN);
    }
    (2..=u8::MAX).find(|code| self::binding(*code) == Some(binding))
}

/// Ação de um código. `None` se o app não souber mostrar.
pub fn binding(code: u8) -> Option<Binding> {
    let key = |usage| Some(Binding([0, 0, usage, 0]));
    match code {
        NO | TRANSPARENT => Some(Binding::NONE),
        2..F20 => key(KEYBOARD[code as usize - 2]),
        F20..=0x6F => key(code - F20 + 111),
        MODIFIERS..=0x82 => key(code - MODIFIERS + 224),
        FIRST_MEDIA..=0x96 => {
            let [lo, hi] = MEDIA[(code - FIRST_MEDIA) as usize].to_le_bytes();
            Some(Binding([3, 0, lo, hi]))
        }
        MOUSE..=0x9F => Some(Binding([1, 0, code - MOUSE + 240, 0])),
        FN => Some(Binding::FN_KEY),
        PROFILE..=0xCB => Some(Binding::profile(code - PROFILE)),
        WIN_LOCK => Some(Binding::WIN_LOCK),
        LIGHT_TOGGLE => Some(Binding::LIGHT_TOGGLE),
        TYPING => Some(Binding::TYPING),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::CATALOG;
    use std::collections::HashMap;

    /// Compara com a tabela que o firmware compila.
    #[test]
    fn codigos_batem_com_o_firmware() {
        let header = include_str!("../../../../firmware/libhmk/include/keycodes.h");
        let table = include_str!("../../../../firmware/libhmk/src/keycodes.c");
        let mut values = HashMap::new();
        for line in header.lines() {
            if let Some((name, value)) = line.trim().split_once(" = 0x") {
                let value = value.split(',').next().unwrap();
                values.insert(name.to_string(), u8::from_str_radix(value, 16).unwrap());
            }
        }
        // Linhas como `[KC_A] = HID_KEY_A,`: só a ordem dos códigos importa.
        assert!(table.contains("KC_A"));
        for (name, usage) in [
            ("KC_A", 4),
            ("KC_Z", 29),
            ("KC_1", 30),
            ("KC_0", 39),
            ("KC_ENTER", 40),
            ("KC_ESCAPE", 41),
            ("KC_BACKSPACE", 42),
            ("KC_TAB", 43),
            ("KC_SPACE", 44),
            ("KC_BACKSLASH", 49),
            ("KC_SEMICOLON", 51),
            ("KC_GRAVE", 53),
            ("KC_SLASH", 56),
            ("KC_CAPS_LOCK", 57),
            ("KC_F1", 58),
            ("KC_F12", 69),
            ("KC_PRINT_SCREEN", 70),
            ("KC_PAUSE", 72),
            ("KC_INSERT", 73),
            ("KC_DELETE", 76),
            ("KC_RIGHT", 79),
            ("KC_UP", 82),
            ("KC_NUM_LOCK", 83),
            ("KC_KP_1", 89),
            ("KC_KP_0", 98),
            ("KC_KP_DOT", 99),
            ("KC_NONUS_BACKSLASH", 100),
            ("KC_APPLICATION", 101),
            ("KC_F13", 104),
            ("KC_F19", 110),
            ("KC_F20", 111),
            ("KC_F24", 115),
            ("KC_LEFT_CTRL", 224),
            ("KC_RIGHT_GUI", 231),
        ] {
            assert_eq!(binding(values[name]), Some(Binding([0, 0, usage, 0])), "{name}");
        }
        assert_eq!(binding(values["KC_AUDIO_MUTE"]), Some(Binding([3, 0, 0xE2, 0])));
        assert_eq!(binding(values["KC_WWW_FAVORITES"]), Some(Binding([3, 0, 0x2A, 2])));
        assert_eq!(binding(values["SP_MOUSE_BUTTON_1"]), Some(Binding([1, 0, 240, 0])));
        assert_eq!(values["SP_MO_MIN"] | 1, FN);
        assert_eq!(values["SP_PF_MIN"], PROFILE);
        assert_eq!(values["SP_WIN_LOCK"], WIN_LOCK);
        assert_eq!(values["SP_LIGHT_TOGGLE"], LIGHT_TOGGLE);
        assert_eq!(values["SP_TYPING"], TYPING);
    }

    #[test]
    fn ida_e_volta() {
        for code in 2..=u8::MAX {
            if let Some(b) = binding(code) {
                assert_eq!(keycode(b, Layer::Main), Some(code));
            }
        }
        let missing: Vec<&str> = CATALOG
            .iter()
            .flat_map(|(_, items)| *items)
            .filter(|(_, b)| keycode(*b, Layer::Main).is_none())
            .map(|(name, _)| *name)
            .collect();
        println!("sem equivalente: {missing:?}");
        assert!(!missing.contains(&"A") && !missing.contains(&"Vol +") && !missing.contains(&"Perfil 4"));
        assert!(missing.contains(&"Luz +"));
    }
}
