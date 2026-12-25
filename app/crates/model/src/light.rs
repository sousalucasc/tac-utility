//! Luz do teclado: uma cor para todas as teclas.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Light {
    /// Vermelho, verde e azul.
    pub color: [u8; 3],
    /// De 0, apagada, a 100.
    pub brightness: u8,
}

impl Light {
    pub const MAX: u8 = 100;
    /// Como sai de fábrica no firmware próprio.
    pub const OFF: Light = Light { color: [255; 3], brightness: 0 };

    pub fn is_on(&self) -> bool {
        self.brightness > 0
    }
}

/// Cor pura do matiz, de 0 a 1, misturada com branco. Com a saturação em 0, é o
/// próprio branco. A força da luz fica por conta do brilho.
pub fn tint(hue: f32, saturation: f32) -> [u8; 3] {
    let sector = hue.rem_euclid(1.) * 6.;
    [5., 3., 1.].map(|offset| {
        let k = (offset + sector).rem_euclid(6.);
        let missing = k.min(4. - k).clamp(0., 1.);
        (255. * (1. - saturation.clamp(0., 1.) * missing)).round() as u8
    })
}

/// O contrário de `tint`. Branco não tem matiz: `None`.
pub fn hue(color: [u8; 3]) -> Option<f32> {
    let [r, g, b] = color.map(f32::from);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let range = max - min;
    if range == 0. {
        return None;
    }
    let sector = if max == r {
        (g - b) / range
    } else if max == g {
        (b - r) / range + 2.
    } else {
        (r - g) / range + 4.
    };
    Some((sector / 6.).rem_euclid(1.))
}

pub fn saturation(color: [u8; 3]) -> f32 {
    let (max, min) = (color.iter().max().unwrap(), color.iter().min().unwrap());
    if *max == 0 {
        0.
    } else {
        1. - *min as f32 / *max as f32
    }
}

/// A mesma cor na força máxima. Preto vira branco.
pub fn full(color: [u8; 3]) -> [u8; 3] {
    match *color.iter().max().unwrap() {
        0 => [255; 3],
        max => color.map(|c| (c as u32 * 255 / max as u32) as u8),
    }
}

pub fn hex(color: [u8; 3]) -> String {
    format!("{:02X}{:02X}{:02X}", color[0], color[1], color[2])
}

/// Aceita `#` na frente e a forma curta, de três dígitos.
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let digits: Option<Vec<u8>> =
        text.trim().trim_start_matches('#').chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect();
    match digits?.as_slice() {
        [r, g, b] => Some([r * 17, g * 17, b * 17]),
        [a, b, c, d, e, f] => Some([a * 16 + b, c * 16 + d, e * 16 + f]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cores_puras() {
        assert_eq!(tint(0., 1.), [255, 0, 0]);
        assert_eq!(tint(1. / 6., 1.), [255, 255, 0]);
        assert_eq!(tint(2. / 6., 1.), [0, 255, 0]);
        assert_eq!(tint(3. / 6., 1.), [0, 255, 255]);
        assert_eq!(tint(4. / 6., 1.), [0, 0, 255]);
        assert_eq!(tint(1., 1.), [255, 0, 0]);
        assert_eq!(tint(0.3, 0.), [255; 3]);
        assert_eq!(tint(0., 0.5), [255, 128, 128]);
    }

    #[test]
    fn matiz_e_saturacao_voltam() {
        for i in 0..60 {
            for s in [0.2, 0.6, 1.] {
                let color = tint(i as f32 / 60., s);
                let again = tint(hue(color).unwrap(), saturation(color));
                assert!(color.iter().zip(again).all(|(a, b)| a.abs_diff(b) <= 1), "{color:?} {again:?}");
            }
        }
        assert_eq!(hue([255; 3]), None);
        assert_eq!(saturation([0; 3]), 0.);
        assert_eq!(full([64, 0, 32]), [255, 0, 127]);
        assert_eq!(full([0; 3]), [255; 3]);
    }

    #[test]
    fn codigo_da_cor() {
        assert_eq!(parse_hex("#ff8000"), Some([255, 128, 0]));
        assert_eq!(parse_hex("F80"), Some([255, 136, 0]));
        for wrong in ["", "12", "12345", "gg0000", "1234567", "ção"] {
            assert_eq!(parse_hex(wrong), None, "{wrong}");
        }
        assert_eq!(hex([255, 128, 0]), "FF8000");
    }
}
