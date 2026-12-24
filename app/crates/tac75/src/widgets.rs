//! Componentes sem estado próprio.

use gpui::{div, prelude::*, px, AnyView, App, Context, Div, ElementId, Render, SharedString, Stateful, Window};

use crate::{icons::Icon, theme as t};

pub fn text(value: impl Into<SharedString>, size: f32) -> Div {
    div().text_size(px(size)).line_height(px((size * 1.4).round())).child(value.into())
}

pub fn heading(value: impl Into<SharedString>, size: f32) -> Div {
    text(value, size).font_weight(t::BOLD).text_color(t::text_strong())
}

pub fn label(value: impl Into<SharedString>) -> Div {
    text(value, 14.).font_weight(t::BOLD)
}

pub fn card() -> Div {
    div().flex().flex_col().flex_1().min_w_0().h(px(360.)).p(px(24.)).rounded(px(8.)).bg(t::raised())
}

/// Título do cartão, com ajuda e um controle opcional à direita.
pub fn card_title(title: &'static str, help: Option<&'static str>, action: Option<Stateful<Div>>) -> Div {
    div()
        .flex()
        .justify_between()
        .items_start()
        .gap_2()
        .mb(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(heading(title, 20.).line_height(px(24.)))
                .children(help.map(|text| help_icon(title, text))),
        )
        .children(action)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Primary,
    Secondary,
}

pub fn button(id: impl Into<ElementId>, caption: &'static str, tone: Tone, enabled: bool) -> Stateful<Div> {
    let (height, size) = if tone == Tone::Primary { (40., 16.) } else { (32., 14.) };
    let id = id.into();
    div()
        .debug_selector(|| id.to_string())
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(height))
        .px(px(12.))
        .rounded(px(6.))
        .text_size(px(size))
        .font_weight(t::SEMIBOLD)
        .whitespace_nowrap()
        .map(|el| match (enabled, tone) {
            (false, _) => el.bg(t::overlay_weak()).text_color(t::text_muted()),
            (true, Tone::Primary) => el
                .bg(t::accent())
                .text_color(t::on_accent())
                .cursor_pointer()
                .hover(|s| s.bg(t::accent().opacity(0.88))),
            (true, Tone::Secondary) => {
                el.bg(t::overlay()).text_color(t::text_strong()).cursor_pointer().hover(|s| s.bg(t::overlay_strong()))
            }
        })
        .child(caption)
}

pub fn icon_button(id: &'static str, icon: Icon, enabled: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(40.))
        .rounded(px(6.))
        .text_color(if enabled { t::text() } else { t::text_muted().opacity(0.5) })
        .when(enabled, |el| el.cursor_pointer().hover(|s| s.bg(t::overlay())))
        .child(icon.view(20.).text_color(if enabled { t::text() } else { t::text_muted().opacity(0.5) }))
}

/// `faded` apaga o controle. Um valor só de leitura fica desativado e legível.
pub fn toggle(id: &'static str, on: bool, enabled: bool, faded: bool) -> Stateful<Div> {
    let knob = div().size(px(18.)).rounded_full().bg(t::sunken());
    let (icon, color) = if on { (Icon::Check, t::on_accent()) } else { (Icon::Close, t::sunken()) };
    let mark = div().flex().size(px(18.)).items_center().justify_center().child(icon.view(14.).text_color(color));
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .w(px(48.))
        .h(px(24.))
        .px(px(3.))
        .rounded_full()
        .bg(if on { t::accent() } else { t::text_muted() })
        .when(faded, |el| el.opacity(0.4))
        .when(enabled, |el| el.cursor_pointer())
        .map(|el| if on { el.child(mark).child(knob) } else { el.child(knob).child(mark) })
}

/// Aviso com ícone, dentro de um cartão.
pub fn notice(message: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .p(px(12.))
        .rounded(px(8.))
        .bg(t::overlay_weak())
        .child(
            div()
                .flex()
                .flex_none()
                .size(px(24.))
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(t::info())
                .child(Icon::Info.view(18.).text_color(t::sunken())),
        )
        .child(text(message, 13.).flex_1().min_w_0())
}

struct Tooltip(SharedString);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(300.))
            .p(px(12.))
            .rounded(px(6.))
            .bg(t::sunken())
            .border_1()
            .border_color(t::key_border())
            .font_family(t::FONT)
            .text_color(t::text())
            .child(text(self.0.clone(), 13.))
    }
}

/// Linha de nome e valor.
pub fn fact(name: &'static str, value: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .justify_between()
        .gap(px(16.))
        .py(px(9.))
        .border_b_1()
        .border_color(t::overlay_weak())
        .child(text(name, 14.))
        .child(text(value, 14.).font_weight(t::SEMIBOLD).text_color(t::text_strong()))
}

pub fn tooltip(message: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView {
    move |_, cx| cx.new(|_| Tooltip(message.into())).into()
}

pub fn help_icon(id: &'static str, message: &'static str) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("ajuda-{id}")))
        .child(Icon::Help.view(16.).text_color(t::text_muted()))
        .tooltip(tooltip(message))
}

/// Desenho próprio do switch, com a haste na profundidade indicada (0 a 1).
pub fn switch_drawing(pressed: f32) -> Div {
    let drop = 18. * pressed.clamp(0., 1.);
    let body = t::text().opacity(0.35);
    div()
        .relative()
        .flex_none()
        .w(px(92.))
        .h(px(104.))
        .child(div().absolute().left(px(33.)).top(px(2. + drop)).w(px(26.)).h(px(44.)).rounded(px(4.)).bg(t::stem()))
        .child(
            div()
                .absolute()
                .left(px(20.))
                .top(px(26. + drop))
                .w(px(52.))
                .h(px(18.))
                .rounded(px(3.))
                .bg(t::stem().opacity(0.75)),
        )
        .child(div().absolute().left(px(12.)).top(px(30.)).w(px(68.)).h(px(24.)).rounded(px(6.)).bg(body))
        .child(
            div()
                .absolute()
                .left(px(4.))
                .top(px(52.))
                .w(px(84.))
                .h(px(32.))
                .rounded(px(5.))
                .bg(t::text().opacity(0.55)),
        )
        .children((0..4).map(|i| {
            div()
                .absolute()
                .left(px(34.))
                .top(px(56. + 6. * i as f32))
                .w(px(24.))
                .h(px(2.))
                .rounded_full()
                .bg(t::raised())
        }))
        .child(div().absolute().left(px(14.)).top(px(84.)).w(px(6.)).h(px(16.)).rounded(px(2.)).bg(body))
        .child(div().absolute().left(px(72.)).top(px(84.)).w(px(6.)).h(px(16.)).rounded(px(2.)).bg(body))
}

/// Micrômetros como "1,60".
pub fn mm(um: model::Um) -> String {
    format!("{:.2}", um as f32 / 1000.).replace('.', ",")
}
