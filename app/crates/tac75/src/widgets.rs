//! Componentes sem estado próprio.

use gpui::{div, prelude::*, px, AnyView, App, Context, Div, ElementId, Render, SharedString, Stateful, Window};

use crate::{
    icons::Icon,
    lang::{self, Lang},
    theme as t,
};

pub fn text(value: impl Into<SharedString>, size: f32) -> Div {
    let value = value.into();
    lang::check(&value);
    div().text_size(px(size)).line_height(px((size * 1.4).round())).child(value)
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
                .min_w_0()
                .gap(px(8.))
                .child(heading(title, 20.).line_height(px(24.)).min_w_0())
                .children(help.map(|text| help_icon(title, text))),
        )
        .children(action)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Primary,
    Secondary,
    /// Para o que não tem volta.
    Danger,
}

pub fn button(id: impl Into<ElementId>, caption: impl Into<SharedString>, tone: Tone, enabled: bool) -> Stateful<Div> {
    let caption = caption.into();
    lang::check(&caption);
    let (height, size) = if tone == Tone::Secondary { (32., 14.) } else { (40., 16.) };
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
                .active(|s| s.opacity(0.75))
                .hover(|s| s.bg(t::accent().opacity(0.88))),
            (true, Tone::Danger) => el
                .bg(t::danger())
                .text_color(gpui::white())
                .cursor_pointer()
                .active(|s| s.opacity(0.75))
                .hover(|s| s.bg(t::danger().opacity(0.88))),
            (true, Tone::Secondary) => el
                .bg(t::overlay())
                .text_color(t::text_strong())
                .cursor_pointer()
                .active(|s| s.opacity(0.75))
                .hover(|s| s.bg(t::overlay_strong())),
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
        .when(enabled, |el| el.cursor_pointer().hover(|s| s.bg(t::overlay())).active(|s| s.opacity(0.7)))
        .child(icon.view(20.).text_color(if enabled { t::text() } else { t::text_muted().opacity(0.5) }))
}

/// `slide` vai de 0, desligado, a 1, ligado. `faded` apaga o controle. Um valor só
/// de leitura fica desativado e legível.
pub fn toggle(id: &'static str, slide: f32, enabled: bool, faded: bool) -> Stateful<Div> {
    const TRAVEL: f32 = 24.;
    let mark = |icon: Icon, color, shown: f32| {
        div()
            .absolute()
            .top(px(3.))
            .flex()
            .size(px(18.))
            .items_center()
            .justify_center()
            .opacity(shown)
            .child(icon.view(14.).text_color(color))
    };
    div()
        .id(id)
        .relative()
        .flex_none()
        .w(px(48.))
        .h(px(24.))
        .rounded_full()
        .bg(t::mix(t::text_muted(), t::accent(), slide))
        .when(faded, |el| el.opacity(0.4))
        .when(enabled, |el| el.cursor_pointer().active(|s| s.opacity(0.8)))
        .child(mark(Icon::Check, t::on_accent(), slide).left(px(3.)))
        .child(mark(Icon::Close, t::sunken(), 1. - slide).right(px(3.)))
        .child(div().absolute().top(px(3.)).left(px(3. + TRAVEL * slide)).size(px(18.)).rounded_full().bg(t::sunken()))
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
        .child(text(name, 14.).flex_none())
        .child(text(value, 14.).min_w_0().truncate().font_weight(t::SEMIBOLD).text_color(t::text_strong()))
}

pub fn tooltip(message: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView {
    lang::check(message);
    move |_, cx| cx.new(|_| Tooltip(message.into())).into()
}

pub fn help_icon(id: &'static str, message: &'static str) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("ajuda-{id}")))
        .child(Icon::Help.view(16.).text_color(t::text_muted()))
        .tooltip(tooltip(message))
}

/// Micrômetros como "1,60" ou, em inglês, "1.60".
pub fn mm(um: model::Um) -> String {
    let value = format!("{:.2}", um as f32 / 1000.);
    if lang::now() == Lang::Portuguese {
        value.replace('.', ",")
    } else {
        value
    }
}
