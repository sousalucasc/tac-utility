//! Medidas e cores lidas do Wootility 5.4.3.

use gpui::{rgb, rgba, FontWeight, Hsla};

/// TAC Enhanced Control
pub const APP_NAME: &str = "TEC";
pub const FONT: &str = "Nunito Sans";

pub const REGULAR: FontWeight = FontWeight::NORMAL;
pub const SEMIBOLD: FontWeight = FontWeight::SEMIBOLD;
pub const BOLD: FontWeight = FontWeight::BOLD;

macro_rules! colors {
    ($($name:ident = $make:ident($value:expr);)*) => {
        $(pub fn $name() -> Hsla { $make($value).into() })*
    };
}

colors! {
    background = rgb(0x181A1B);
    sunken = rgb(0x111213);
    raised = rgb(0x222426);
    accent = rgb(0xFFD45C);
    on_accent = rgb(0x333333);
    text = rgb(0xCCD1D6);
    text_strong = rgb(0xE8EBED);
    text_muted = rgb(0x7C848D);
    key_border = rgb(0x393D41);
    key_fill = rgb(0x25282A);
    key_value = rgb(0x403D75);
    frame = rgb(0x303234);
    info = rgb(0x3B82F6);
    success = rgb(0x22C55E);
    danger = rgb(0xEF4444);
    profile_glow = rgb(0x1C1E44);
    stem = rgb(0x63B79F);
    overlay = rgba(0xB6C4D229);
    overlay_weak = rgba(0xAFBDCB14);
    overlay_strong = rgba(0xB6C4D266);
}

/// Cor entre `from` e `to`, de 0 a 1.
pub fn mix(from: Hsla, to: Hsla, share: f32) -> Hsla {
    let (a, b) = (from.to_rgb(), to.to_rgb());
    let at = |a: f32, b: f32| a + (b - a) * share.clamp(0., 1.);
    gpui::Rgba { r: at(a.r, b.r), g: at(a.g, b.g), b: at(a.b, b.b), a: at(a.a, b.a) }.into()
}
