//! Desenho do teclado e seleção de teclas.

use gpui::{div, prelude::*, px, relative, rgb, Context, Div, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent};
use model::{layout, Binding, KEYS};

use crate::{
    drawing::switch_top,
    lang::{name, tr, trf},
    light::{ink, lit_key},
    motion::Moving,
    studio::{Calibration, Page, Studio},
    theme as t,
    widgets::{mm, text},
};

const UNIT: f32 = 40.;
const PAD: f32 = 12.;
const GAP: f32 = 1.;

/// Cores de cada coluna, lidas da referência.
const RAINBOW: [u32; 14] = [
    0xC40E96, 0x6711BC, 0x0E0FBF, 0x076AC7, 0x0BC0C7, 0x0BC467, 0x0EC312, 0x64C311, 0xAAC111, 0xC39911, 0xC59710,
    0xC1680E, 0xC33714, 0xBB120F,
];

fn rainbow(x: f32) -> Hsla {
    let column = x / (layout::WIDTH - 1.) * (RAINBOW.len() - 1) as f32;
    rgb(RAINBOW[column.round() as usize]).into()
}

impl Studio {
    pub fn keyboard(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .rounded(px(10.))
                    .bg(t::frame())
                    .border_1()
                    .border_color(t::key_border())
                    .p(px(PAD))
                    .pb(px(24.))
                    .shadow_md()
                    .child(
                        div()
                            .relative()
                            .w(px(UNIT * layout::WIDTH))
                            .h(px(UNIT * layout::HEIGHT))
                            .children((0..KEYS.len()).map(|i| self.key(i, cx))),
                    ),
            )
            .child(self.selection_hint())
    }

    fn key(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let key = &KEYS[index];
        let remapping = self.page == Page::Remap;
        let selected = match self.page {
            Page::Remap => self.remapping == Some(index),
            Page::Advanced => self.in_chosen_pair(index),
            _ => self.selecting() && self.selected[index],
        };
        // Na camada Fn, uma tecla sem ação própria repete a principal.
        let bound = if remapping { self.profile.settings.map(self.layer)[index] } else { Binding::NONE };
        let caption = name(&if bound == Binding::NONE { key.label.to_string() } else { bound.label() });
        let faded = remapping && bound == Binding::NONE;
        let size = if caption.chars().count() as f32 > 6. * key.w { 8. } else { 11. };
        let calibrated = matches!(&self.calibration, Calibration::Bottom(done) if done[index] >= self.presses_needed());
        let fill_in = |page: Page| match page {
            Page::Quick => rainbow(key.x),
            Page::Actuation => t::key_value(),
            Page::Rgb => lit_key(self.light.now),
            Page::Calibration if calibrated => t::success().opacity(0.45),
            Page::Remap if self.is_remapped(self.layer, index) => t::key_value(),
            Page::Advanced if self.profile.settings.pair_of(index).is_some() => t::key_value(),
            _ => t::key_fill(),
        };
        let chosen = self.motion.ease(Moving::Key(index), selected as u8 as f32);
        let fill = t::mix(fill_in(self.came_from), fill_in(self.page), self.motion.ease(Moving::Page, 1.));
        // Nas cores vivas, a borda não basta para ver a seleção.
        let dimmed = self.page == Page::Quick && self.has_selection();
        let dim = self.motion.ease(Moving::Dim, dimmed as u8 as f32) * (1. - chosen);
        let fill = t::mix(fill, t::key_fill(), 0.72 * dim);
        let border = t::mix(t::key_border(), t::accent(), chosen);
        let settings = &self.profile.settings.keys[index];
        let depth = self.keyboard_data().map_or(0., |k| k.depths[index] as f32 / self.travel_of(index) as f32).min(1.);
        let badge = match self.page {
            Page::Actuation => Some(mm(settings.actuation)),
            Page::Rapid if settings.rapid_trigger => Some(mm(settings.press)),
            Page::Calibration => match &self.calibration {
                Calibration::Bottom(done) if self.presses_needed() > 1 && done[index] > 0 && !calibrated => {
                    Some(format!("{}/{}", done[index], self.presses_needed()))
                }
                _ => None,
            },
            _ => None,
        };

        div()
            .id(("tecla", index))
            .debug_selector(|| format!("tecla-{}", key.label))
            .absolute()
            .left(px(UNIT * key.x + GAP))
            .top(px(UNIT * key.y + GAP))
            .w(px(UNIT * key.w - 2. * GAP))
            .h(px(UNIT - 2. * GAP))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(3.6))
            .border_1()
            .border_color(border)
            .bg(if self.page == Page::Switches { t::mix(fill, t::key_value(), chosen) } else { fill })
            .text_color(if self.page == Page::Rgb { ink(fill) } else { t::text_strong() })
            .cursor_pointer()
            .hover(|s| s.border_color(t::accent().opacity(0.6)))
            .overflow_hidden()
            .children((depth > 0.).then(|| {
                div().absolute().left_0().bottom_0().w_full().h(relative(depth)).bg(t::success().opacity(0.6))
            }))
            .map(|el| {
                if self.page == Page::Switches {
                    el.child(switch_top(settings.switch, 34.))
                } else {
                    el.child(text(caption, size).whitespace_nowrap().when(faded, |el| el.opacity(0.35)))
                }
            })
            .children(badge.map(|value| div().absolute().left(px(3.)).top(px(0.)).child(text(value, 9.))))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    if this.calibration_press(index) {
                        cx.notify();
                        return;
                    }
                    if this.page == Page::Remap {
                        this.remapping = (this.remapping != Some(index)).then_some(index);
                        cx.notify();
                        return;
                    }
                    if this.page == Page::Advanced {
                        this.pick_for_pair(index);
                        cx.notify();
                        return;
                    }
                    if !this.selecting() {
                        return;
                    }
                    let on = !this.selected[index];
                    this.painting = Some(on);
                    this.selected[index] = on;
                    cx.notify();
                }),
            )
            .when(remapping, |el| {
                el.drag_over::<Binding>(|s, _, _, _| s.border_color(t::accent()).bg(t::overlay_strong())).on_drop(
                    cx.listener(move |this, binding: &Binding, _, cx| {
                        this.remapping = Some(index);
                        this.remap(index, *binding);
                        cx.notify();
                    }),
                )
            })
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                if matches!(this.calibration, Calibration::Bottom(_)) {
                    this.calibration_press(index);
                    cx.notify();
                } else if let Some(on) = this.painting {
                    if this.selected[index] != on {
                        this.selected[index] = on;
                        cx.notify();
                    }
                }
            }))
    }

    fn selection_hint(&self) -> Div {
        let count = self.selection().count();
        let (message, color) = match (&self.calibration, count) {
            (Calibration::Bottom(_), _) if self.is_demo() => {
                (tr("CLIQUE NAS TECLAS PARA SIMULAR O APERTO ATÉ O FUNDO").to_string(), t::accent())
            }
            (Calibration::Bottom(_), _) => (tr("APERTE CADA TECLA DO TECLADO ATÉ O FUNDO").to_string(), t::accent()),
            _ if self.page == Page::Remap && self.remapping.is_none() => {
                (tr("ESCOLHA UMA TECLA PARA REMAPEAR").to_string(), t::text())
            }
            _ if self.page == Page::Advanced && self.has_socd() => match self.pairing {
                None => (tr("CLIQUE EM DUAS TECLAS PARA FORMAR UM PAR").to_string(), t::text()),
                Some(_) => (tr("AGORA CLIQUE NA OUTRA TECLA DO PAR").to_string(), t::accent()),
            },
            _ if !self.selecting() => (" ".to_string(), t::text()),
            (_, 0) if self.page == Page::Switches => {
                (tr("PARA AJUSTAR OS SWITCHES, SELECIONE ALGUMAS TECLAS PRIMEIRO").to_string(), t::text())
            }
            (_, 0) => (tr("PARA FAZER AJUSTES, SELECIONE ALGUMAS TECLAS PRIMEIRO").to_string(), t::text()),
            (_, 1) => (tr("1 TECLA SELECIONADA").to_string(), t::accent()),
            (_, n) => (trf("{} TECLAS SELECIONADAS", &[&n]), t::accent()),
        };
        text(message, 13.).mt(px(8.)).font_weight(t::BOLD).text_color(color)
    }
}
