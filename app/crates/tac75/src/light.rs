//! Tela de luz: uma cor e um brilho para todas as teclas.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use device::Command;
use gpui::{
    canvas, div, linear_color_stop, linear_gradient, prelude::*, px, relative, Bounds, Context, Div, Hsla, MouseButton,
    MouseDownEvent, Pixels, Point, Stateful,
};
use model::{
    light::{full, hex, hue, saturation, tint},
    Binding, Layer, Light, KEYS,
};

use crate::{
    lang::tr,
    studio::{Studio, Target},
    theme as t,
    widgets::{card, card_title, label, notice, text},
};

/// O que o mouse arrasta nesta tela.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LightPart {
    /// Matiz na horizontal, saturação na vertical.
    Color,
    Brightness,
}

const PRESETS: [[u8; 3]; 10] = [
    [255, 255, 255],
    [255, 214, 153],
    [255, 0, 0],
    [255, 96, 0],
    [255, 208, 0],
    [0, 255, 0],
    [0, 255, 200],
    [0, 96, 255],
    [128, 0, 255],
    [255, 0, 144],
];

/// Brilho ao ligar pela primeira vez.
const FIRST_BRIGHTNESS: u8 = 50;

/// O que a tela de luz guarda.
pub struct Lighting {
    pub now: Light,
    /// O branco não tem matiz: sem isto, o marcador pularia para o vermelho.
    hue: f32,
    /// Brilho para voltar a ligar.
    last_on: u8,
    drag: Option<LightPart>,
    /// Número do último pedido ao teclado.
    pub id: u64,
    tracks: Rc<RefCell<HashMap<LightPart, Bounds<Pixels>>>>,
}

impl Default for Lighting {
    fn default() -> Self {
        Lighting { now: Light::OFF, hue: 0., last_on: FIRST_BRIGHTNESS, drag: None, id: 0, tracks: Rc::default() }
    }
}

impl Lighting {
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Mostra a luz que veio do teclado.
    pub fn show(&mut self, light: Light) {
        if self.is_dragging() {
            return;
        }
        self.now = light;
        self.hue = hue(light.color).unwrap_or(self.hue);
        if light.is_on() {
            self.last_on = light.brightness;
        }
    }

    #[cfg(test)]
    pub fn track(&self, part: LightPart) -> Option<Bounds<Pixels>> {
        self.tracks.borrow().get(&part).copied()
    }
}

fn paint(color: [u8; 3]) -> Hsla {
    let [r, g, b] = color.map(|c| c as f32 / 255.);
    gpui::Rgba { r, g, b, a: 1. }.into()
}

/// Cor de uma tecla no desenho, com a luz por baixo.
pub fn lit_key(light: Light) -> Hsla {
    let share = if light.is_on() { 0.3 + 0.7 * light.brightness as f32 / Light::MAX as f32 } else { 0. };
    t::mix(t::key_fill(), paint(light.color), share)
}

/// Texto legível em cima de `fill`.
pub fn ink(fill: Hsla) -> Hsla {
    let c = fill.to_rgb();
    if 0.299 * c.r + 0.587 * c.g + 0.114 * c.b > 0.55 {
        t::sunken()
    } else {
        t::text_strong()
    }
}

impl Studio {
    /// O teclado conectado deixa mudar a luz?
    pub fn has_light(&self) -> bool {
        self.keyboard_data().is_none_or(|k| k.snapshot.light.is_some())
    }

    /// O atalho de fábrica continua no lugar?
    fn has_light_shortcut(&self) -> bool {
        let map = self.profile.settings.map(Layer::Fn);
        KEYS.iter().zip(map).any(|(k, b)| k.label == "L" && *b == Binding::LIGHT_TOGGLE)
    }

    fn can_light(&self) -> bool {
        self.has_light() && self.can_edit()
    }

    /// Mostra a cor no teclado e, com `save`, grava.
    fn set_light(&mut self, light: Light, save: bool) {
        if !self.can_light() {
            return;
        }
        if light.is_on() {
            self.light.last_on = light.brightness;
        }
        self.light.now = light;
        self.light.id += 1;
        self.send(Command::Light { id: self.light.id, light, save });
    }

    /// Escolher uma cor com a luz apagada também a acende.
    fn with_color(&self, color: [u8; 3]) -> Light {
        let brightness = if self.light.now.is_on() { self.light.now.brightness } else { self.light.last_on };
        Light { color, brightness }
    }

    pub fn choose_color(&mut self, color: [u8; 3]) {
        if self.can_light() {
            let color = full(color);
            self.light.hue = hue(color).unwrap_or(self.light.hue);
            self.set_light(self.with_color(color), true);
        }
    }

    pub fn choose_brightness(&mut self, brightness: u8) {
        self.set_light(Light { brightness: brightness.min(Light::MAX), ..self.light.now }, true);
    }

    pub fn toggle_light(&mut self) {
        let brightness = if self.light.now.is_on() { 0 } else { self.light.last_on };
        self.choose_brightness(brightness);
    }

    /// Falso quando nada desta tela está sendo arrastado.
    pub fn drag_light(&mut self, position: Point<Pixels>) -> bool {
        let Some(part) = self.light.drag else { return false };
        let Some(track) = self.light.tracks.borrow().get(&part).copied() else { return true };
        let x = ((position.x - track.origin.x) / track.size.width).clamp(0., 1.);
        let y = ((position.y - track.origin.y) / track.size.height).clamp(0., 1.);
        let light = match part {
            LightPart::Color => {
                self.light.hue = x;
                self.with_color(tint(x, 1. - y))
            }
            LightPart::Brightness => Light { brightness: (x * Light::MAX as f32).round() as u8, ..self.light.now },
        };
        if light != self.light.now {
            self.set_light(light, false);
        }
        true
    }

    /// Só ao soltar a cor é gravada.
    pub fn end_light_drag(&mut self) {
        if self.light.drag.take().is_some() {
            self.set_light(self.light.now, true);
        }
    }

    fn light_track(&self, part: LightPart, enabled: bool, body: Div, cx: &mut Context<Self>) -> Stateful<Div> {
        let tracks = self.light.tracks.clone();
        let measure = canvas(
            move |bounds, _, _| {
                tracks.borrow_mut().insert(part, bounds);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        div().id(("luz", part as usize)).child(body.child(measure)).when(!enabled, |el| el.opacity(0.4)).when(
            enabled,
            |el| {
                el.cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.commit_edit();
                        this.light.drag = Some(part);
                        this.drag_light(event.position);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
            },
        )
    }

    fn color_field(&self, enabled: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        const STRIPS: usize = 6;
        const KNOB: f32 = 20.;
        let color = self.light.now.color;
        let strips = (0..STRIPS).map(|i| {
            let at = |i: usize| paint(tint(i as f32 / STRIPS as f32, 1.));
            div()
                .h_full()
                .w(relative(1. / STRIPS as f32))
                .bg(linear_gradient(90., linear_color_stop(at(i), 0.), linear_color_stop(at(i + 1), 1.)))
                // O recorte de quem está em volta não segue os cantos redondos.
                .when(i == 0, |el| el.rounded_l(px(8.)))
                .when(i == STRIPS - 1, |el| el.rounded_r(px(8.)))
        });
        let white = paint([255; 3]);
        let fade = div().absolute().top_0().left_0().size_full().rounded(px(8.)).bg(linear_gradient(
            180.,
            linear_color_stop(white.opacity(0.), 0.),
            linear_color_stop(white, 1.),
        ));
        let knob = div()
            .absolute()
            .left(relative(self.light.hue))
            .top(relative(1. - saturation(color)))
            .ml(px(-KNOB / 2.))
            .mt(px(-KNOB / 2.))
            .size(px(KNOB))
            .rounded_full()
            .border_3()
            .border_color(t::sunken())
            .bg(paint(color))
            .shadow_md();
        let body = div()
            .relative()
            .h(px(150.))
            .w_full()
            .child(div().flex().size_full().children(strips))
            .child(fade)
            .child(knob);
        self.light_track(LightPart::Color, enabled, body, cx)
    }

    fn brightness_slider(&self, enabled: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        const KNOB: f32 = 16.;
        let ratio = self.light.now.brightness as f32 / Light::MAX as f32;
        let color = if enabled { t::accent() } else { t::text_muted() };
        let body = div()
            .relative()
            .h(px(KNOB))
            .w_full()
            .child(div().absolute().rounded_full().bg(t::text_muted().opacity(0.6)).top(px(6.)).h(px(4.)).w_full())
            .child(div().absolute().rounded_full().bg(color).top(px(6.)).h(px(4.)).w(relative(ratio)))
            .child(
                div()
                    .absolute()
                    .size(px(KNOB))
                    .rounded_full()
                    .bg(t::background())
                    .border_2()
                    .border_color(color)
                    .left(relative(ratio))
                    .ml(px(-KNOB / 2.)),
            );
        self.light_track(LightPart::Brightness, enabled, body, cx).flex_1()
    }

    /// Campo que aceita digitar.
    fn light_input(&self, target: Target, shown: String, width: f32, enabled: bool, cx: &mut Context<Self>) -> Div {
        let typing = self.typing(target);
        let shown = typing.map_or(shown, |value| format!("{value}|"));
        let id = if target == Target::Color { "codigo-da-cor" } else { "brilho" };
        div().flex_none().when(!enabled, |el| el.opacity(0.4)).child(
            div()
                .id(id)
                .debug_selector(move || id.into())
                .flex()
                .items_center()
                .justify_center()
                .w(px(width))
                .h(px(32.))
                .rounded(px(6.))
                .border_1()
                .border_color(if typing.is_some() { t::accent() } else { t::overlay() })
                .bg(t::sunken())
                .child(text(shown, 12.))
                .when(enabled, |el| {
                    el.cursor_text().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            this.start_typing(target);
                            window.focus(&this.focus, cx);
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                }),
        )
    }

    pub fn light_screen(&self, cx: &mut Context<Self>) -> Div {
        let (now, enabled) = (self.light.now, self.can_light());
        let presets: Vec<_> = PRESETS
            .into_iter()
            .enumerate()
            .map(|(index, color)| {
                let chosen = now.is_on() && now.color == color;
                div()
                    .id(("cor", index))
                    .debug_selector(move || format!("cor-{index}"))
                    .size(px(26.))
                    .flex_none()
                    .rounded_full()
                    .border_2()
                    .border_color(if chosen { t::accent() } else { t::key_border() })
                    .bg(paint(color))
                    .when(!enabled, |el| el.opacity(0.4))
                    .when(enabled, |el| {
                        el.cursor_pointer()
                            .hover(|s| s.border_color(t::text_strong()))
                            .active(|s| s.opacity(0.7))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.commit_edit();
                                this.choose_color(color);
                                cx.notify();
                            }))
                    })
            })
            .collect();
        let color = card()
            .h(px(380.))
            .child(card_title(tr("Cor"), None, None))
            .child(text(tr("Uma cor só para todas as teclas. Embaixo, ela fica mais clara, até o branco."), 14.))
            .child(self.color_field(enabled, cx).mt(px(16.)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.))
                    .mt(px(20.))
                    .child(div().flex().flex_wrap().gap(px(6.)).children(presets))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(8.))
                            .child(text("#", 13.).font_weight(t::SEMIBOLD))
                            .child(self.light_input(Target::Color, hex(now.color), 76., enabled, cx)),
                    ),
            );

        let toggle = self.switch("luz-ligada", now.is_on(), enabled, !enabled).debug_selector(|| "luz-ligada".into());
        let toggle = toggle.when(enabled, |el| {
            el.on_click(cx.listener(|this, _, _, cx| {
                this.commit_edit();
                this.toggle_light();
                cx.notify();
            }))
        });
        let brightness = card()
            .h(px(380.))
            .child(card_title(tr("Brilho"), Some(tr(BRIGHTNESS_HELP)), Some(toggle)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .mt(px(8.))
                    .child(self.brightness_slider(enabled, cx))
                    .child(self.light_input(Target::Brightness, now.brightness.to_string(), 48., enabled, cx))
                    .child(text("%", 13.).font_weight(t::SEMIBOLD)),
            )
            .when(self.has_light(), |el| {
                el.children(self.has_light_shortcut().then(|| {
                    text(tr("Fn + L liga e desliga a luz no teclado."), 13.).mt(px(12.)).text_color(t::text_muted())
                }))
                .child(label(tr("LEDs brancos")).mt(px(28.)).mb(px(4.)))
                .child(indicator("Caps Lock", tr("Aceso com o Caps Lock ligado")))
                .child(indicator("Scroll Lock", tr("Aceso com o Scroll Lock ligado")))
                .child(indicator(tr("Trava do Windows"), tr("Fn + Win liga e desliga")))
            })
            .child(div().flex_1())
            .children(self.light_notice().map(notice));
        div().flex().gap(px(16.)).w_full().child(color).child(brightness)
    }

    fn light_notice(&self) -> Option<&'static str> {
        match self.keyboard_data() {
            Some(k) if k.snapshot.light.is_some() => None,
            Some(k) if k.snapshot.is_own() => Some(tr("Precisa do firmware 1.08. Atualize na tela Firmware.")),
            Some(_) => Some(tr("Com o firmware da Akko, a luz é ajustada no programa dela ou pelos atalhos com Fn.")),
            None => None,
        }
    }
}

const BRIGHTNESS_HELP: &str =
    "Em 100%, a luz é igual à máxima do firmware da Akko. A cor troca aos poucos, para não mexer com os sensores.";

fn indicator(name: &'static str, what: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .py(px(8.))
        .border_b_1()
        .border_color(t::overlay_weak())
        .child(div().flex_none().size(px(8.)).rounded_full().bg(t::text_strong()))
        .child(text(name, 14.).flex_none().font_weight(t::SEMIBOLD).text_color(t::text_strong()))
        .child(div().flex_1())
        .child(text(what, 13.).min_w_0().text_color(t::text_muted()))
}
