//! Desenho do teclado e seleção de teclas.

use gpui::{div, prelude::*, px, rgb, Context, Div, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent};
use model::{layout, KEYS};

use crate::{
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
        let selected = self.page.uses_selection() && self.selected[index];
        let calibrated = matches!(&self.calibration, Calibration::Bottom(done) if done[index]);
        let fill = match self.page {
            Page::Quick => rainbow(key.x),
            Page::Actuation => t::key_value(),
            Page::Switches if calibrated => t::success().opacity(0.45),
            _ => t::key_fill(),
        };
        let border = if selected { t::accent() } else { t::key_border() };
        let settings = &self.profile.keys[index];
        let badge = match self.page {
            Page::Actuation => Some(mm(settings.actuation)),
            Page::Rapid if settings.rapid_trigger => Some(mm(settings.press)),
            _ => None,
        };

        div()
            .id(("tecla", index))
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
            .bg(fill)
            .text_color(t::text_strong())
            .cursor_pointer()
            .hover(|s| s.border_color(t::accent().opacity(0.6)))
            .child(text(key.label, 11.).whitespace_nowrap())
            .children(badge.map(|value| div().absolute().left(px(3.)).top(px(0.)).child(text(value, 9.))))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    if this.calibration_press(index) {
                        cx.notify();
                        return;
                    }
                    if !this.page.uses_selection() {
                        return;
                    }
                    let on = !this.selected[index];
                    this.painting = Some(on);
                    this.selected[index] = on;
                    cx.notify();
                }),
            )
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
            (Calibration::Bottom(_), _) => {
                ("CLIQUE NAS TECLAS PARA SIMULAR O APERTO ATÉ O FUNDO".to_string(), t::accent())
            }
            _ if !self.page.uses_selection() => (" ".to_string(), t::text()),
            (_, 0) => ("PARA FAZER AJUSTES, SELECIONE ALGUMAS TECLAS PRIMEIRO".to_string(), t::text()),
            (_, 1) => ("1 TECLA SELECIONADA".to_string(), t::accent()),
            (_, n) => (format!("{n} TECLAS SELECIONADAS"), t::accent()),
        };
        text(message, 13.).mt(px(8.)).font_weight(t::BOLD).text_color(color)
    }
}
