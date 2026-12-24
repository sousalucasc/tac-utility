//! Desenhos próprios dos switches: de lado, para a profundidade, e de cima, para
//! mostrar qual está em cada tecla.

use std::sync::{Arc, OnceLock};

use gpui::{div, img, prelude::*, px, Div, Image, ImageFormat, Img};
use model::SWITCHES;

fn picture(width: f32, height: f32, body: &str) -> Arc<Image> {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {width} {height}">{body}</svg>"#,
        2. * width,
        2. * height,
    );
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
}

/// Clareia ou escurece uma cor, de -1 a 1.
fn shade(color: u32, amount: f32) -> String {
    let to = if amount > 0. { 255. } else { 0. };
    let channel = |shift: u32| {
        let c = (color >> shift & 255) as f32;
        (c + (to - c) * amount.abs()).round() as u8
    };
    format!("#{:02x}{:02x}{:02x}", channel(16), channel(8), channel(0))
}

fn top_view(housing: u32, stem: u32) -> Arc<Image> {
    let (body, edge, inner, clear) =
        (shade(housing, 0.), shade(housing, -0.35), shade(housing, -0.5), shade(housing, 0.6));
    let (cap, light, cross) = (shade(stem, 0.), shade(stem, 0.35), shade(stem, -0.45));
    picture(
        40.,
        40.,
        &format!(
            r#"<path d="M4 3h7v2h18V3h7v8h-2v18h2v8h-7v-2H11v2H4v-8h2V11H4z" fill="{body}" stroke="{edge}" stroke-width="1"/>
<rect x="8.500" y="7" width="23" height="26" rx="2" fill="{edge}"/>
<rect x="10.500" y="8.500" width="19" height="5" rx="1" fill="{clear}"/>
<rect x="10.500" y="14.500" width="19" height="17" rx="1.500" fill="{inner}"/>
<rect x="12.500" y="16" width="15" height="13.500" rx="1.500" fill="{cap}"/>
<path d="M13 17.500a1.200 1.200 0 0 1 1.200-1.200h11.600" stroke="{light}" stroke-width="0.900" fill="none"/>
<path d="M20 18.700v8M16 22.700h8" stroke="{cross}" stroke-width="2.200" stroke-linecap="round"/>"#
        ),
    )
}

/// Um switch visto de cima.
pub fn switch_top(index: u8, size: f32) -> Img {
    static ALL: OnceLock<Vec<Arc<Image>>> = OnceLock::new();
    let all = ALL.get_or_init(|| SWITCHES.iter().map(|s| top_view(s.housing, s.stem)).collect());
    img(all[index as usize].clone()).size(px(size)).flex_none()
}

const WIDTH: f32 = 76.;
const HEIGHT: f32 = 92.;
/// Quanto a haste anda no desenho.
const TRAVEL: f32 = 13.;

const STEM: &str = r##"<defs><linearGradient id="h" x1="0" x2="1"><stop offset="0" stop-color="#4c9c86"/><stop offset=".45" stop-color="#7fd3ba"/><stop offset="1" stop-color="#4a9682"/></linearGradient></defs>
<rect x="28" y="1" width="20" height="24" rx="2" fill="url(#h)"/>
<path d="M33 1v7M43 1v7" stroke="#397c6a" stroke-width="1.200"/>
<path d="M20 22h36l3 6v13H17V28z" fill="url(#h)" opacity=".9"/>
<path d="M20 22h36" stroke="#a5e6d3" stroke-width="1"/>
<rect x="34" y="40" width="8" height="16" rx="1.500" fill="#5bb29a"/>"##;

const HOUSING: &str = r##"<defs>
<linearGradient id="a" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#e4e7ea" stop-opacity=".5"/><stop offset="1" stop-color="#9a9fa5" stop-opacity=".42"/></linearGradient>
<linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#c9cdd2" stop-opacity=".55"/><stop offset="1" stop-color="#84898f" stop-opacity=".72"/></linearGradient>
</defs>
<g fill="none" stroke="#d5d9dd" stroke-width="1.700" opacity=".85"><path d="M28 47c5 3 15 3 20 0M28 52c5 3 15 3 20 0M28 57c5 3 15 3 20 0M28 62c5 3 15 3 20 0M28 67c5 3 15 3 20 0"/></g>
<path d="M17 17h42l8 27H9z" fill="url(#a)" stroke="#d9dde1" stroke-opacity=".55"/>
<path d="M22 20l-6 22M54 20l6 22" stroke="#fff" stroke-opacity=".3" stroke-width="1.500"/>
<path d="M6 44h64v5l-3 2v21a2 2 0 0 1-2 2H11a2 2 0 0 1-2-2V51l-3-2z" fill="url(#b)" stroke="#d9dde1" stroke-opacity=".5"/>
<path d="M6 45.500h64" stroke="#f2f4f6" stroke-opacity=".55" stroke-width="1.500"/>
<path d="M9 55h9v29l-3 7h-2l-4-7zM67 55h-9v29l3 7h2l4-7z" fill="#a9adb2" fill-opacity=".75" stroke="#d9dde1" stroke-opacity=".5"/>
<rect x="33" y="74" width="10" height="7" rx="1.500" fill="#a9adb2" fill-opacity=".8"/>"##;

/// O switch de lado, transparente, com a haste na profundidade pedida, de 0 a 1.
pub fn switch_side(pressed: f32) -> Div {
    static PARTS: OnceLock<[Arc<Image>; 2]> = OnceLock::new();
    let [stem, housing] = PARTS.get_or_init(|| [STEM, HOUSING].map(|body| picture(WIDTH, HEIGHT, body)));
    let layer =
        |image: &Arc<Image>, top: f32| img(image.clone()).absolute().left_0().top(px(top)).w(px(WIDTH)).h(px(HEIGHT));
    div()
        .relative()
        .flex_none()
        .w(px(WIDTH))
        .h(px(HEIGHT))
        .child(layer(stem, TRAVEL * pressed.clamp(0., 1.)))
        .child(layer(housing, 0.))
}
