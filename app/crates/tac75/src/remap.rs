//! Tela Remapear: camadas, teclas disponíveis e arrastar e soltar.

use gpui::{div, prelude::*, px, ClickEvent, Context, Div, MouseButton, MouseDownEvent, Render, Stateful, Window};
use model::{Binding, Layer, CATALOG, KEYS};

use crate::{
    icons::Icon,
    lang::{name, tr, trf},
    studio::Studio,
    theme as t,
    widgets::{button, card, card_title, fact, heading, label, notice, text, Tone},
};

const FN_HELP: &str = "Vale enquanto Fn está apertada. É a mesma para os quatro perfis.";
const OWN_FN_HELP: &str = "Vale enquanto Fn está apertada. Cada perfil tem a sua.";

/// O que acompanha o mouse no arraste.
pub struct Dragged(Binding);

impl Render for Dragged {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        tile_shape(self.0).font_family(t::FONT).border_color(t::accent()).text_color(t::text_strong())
    }
}

fn tile_shape(binding: Binding) -> Div {
    let name = if binding == Binding::NONE { tr("Nada").into() } else { name(&binding.label()) };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(px(38.))
        .h(px(38.))
        .px(px(8.))
        .rounded(px(5.))
        .border_1()
        .border_color(t::key_border())
        .bg(t::frame())
        .child(text(name, 12.).whitespace_nowrap())
}

fn layer_name(layer: Layer) -> &'static str {
    match layer {
        Layer::Main => tr("Camada Principal"),
        Layer::Fn => tr("Camada Fn"),
    }
}

/// Ignora maiúsculas e acentos, para "espaco" achar tr("Espaço").
pub fn plain(text: &str) -> String {
    let fold = |c: char| match c {
        'á' | 'à' | 'â' | 'ã' => 'a',
        'é' | 'ê' => 'e',
        'í' => 'i',
        'ó' | 'ô' | 'õ' => 'o',
        'ú' => 'u',
        'ç' => 'c',
        c => c,
    };
    text.to_lowercase().chars().map(fold).collect()
}

/// Categorias com o que combina com a busca. O nome da categoria também serve.
pub fn search(query: &str) -> Vec<(&'static str, Vec<Binding>)> {
    let query = plain(query.trim());
    CATALOG
        .iter()
        .map(|(category, items)| {
            let whole = plain(tr(category)).contains(&query);
            let found =
                items.iter().filter(|(label, _)| whole || plain(&name(label)).contains(&query)).map(|(_, b)| *b);
            (tr(category), found.collect::<Vec<_>>())
        })
        .filter(|(_, items)| !items.is_empty())
        .collect()
}

impl Studio {
    /// Lista de camadas, ao lado do teclado.
    pub fn layers(&self, cx: &mut Context<Self>) -> Div {
        let entries = Layer::ALL.map(|layer| {
            let chosen = self.layer == layer;
            div()
                .id(("camada", layer as usize))
                .flex()
                .items_center()
                .h(px(40.))
                .px(px(12.))
                .rounded(px(6.))
                .border_1()
                .border_color(if chosen { t::accent() } else { t::raised() })
                .bg(t::raised())
                .cursor_pointer()
                .hover(|s| s.bg(t::overlay()))
                .child(text(layer_name(layer), 13.).font_weight(t::BOLD).text_color(t::text_strong()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.layer = layer;
                    cx.notify();
                }))
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(170.))
            .gap(px(8.))
            .pt(px(24.))
            .child(label(tr("CAMADAS")))
            .children(entries)
            .when(self.layer == Layer::Fn, |el| {
                el.child(text(tr(if self.is_own() { OWN_FN_HELP } else { FN_HELP }), 12.).text_color(t::text_muted()))
            })
    }

    pub fn remap_screen(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .gap(px(16.))
            .w_full()
            .child(self.remap_details(cx).flex_none().w(px(320.)).h(px(380.)))
            .child(self.catalog(cx))
    }

    fn remap_details(&self, cx: &mut Context<Self>) -> Div {
        let (layer, editable) = (self.layer, self.can_edit());
        let map = self.profile.settings.map(layer);
        let changed = (0..KEYS.len()).filter(|i| self.is_remapped(layer, *i)).count();
        let action = |binding: Binding| match (binding == Binding::NONE, layer) {
            (false, _) => name(&binding.label()),
            (true, Layer::Main) => tr("Nada").into(),
            (true, Layer::Fn) => tr("Igual à principal").into(),
        };
        let resettable = editable && changed > 0;
        let reset_all =
            button("camada-padrao", tr("Restaurar camada"), Tone::Secondary, resettable).when(resettable, |el| {
                el.on_click(cx.listener(|this, _, _, cx| {
                    this.reset_layer();
                    cx.notify();
                }))
            });
        let body = card().child(card_title(tr("Remapear Teclas"), None, None));
        let body = match self.remapping {
            None => body.child(text(
                tr("Clique em uma tecla do teclado e escolha ao lado o que ela faz. Também dá para arrastar."),
                14.,
            )),
            Some(key) => {
                let own = editable && self.is_remapped(layer, key);
                let reset = button("tecla-padrao", tr("Restaurar tecla"), Tone::Secondary, own).when(own, |el| {
                    el.on_click(cx.listener(move |this, _, _, cx| {
                        this.remap(key, this.factory(this.layer)[key]);
                        cx.notify();
                    }))
                });
                body.child(heading(trf("Tecla {}", &[&name(KEYS[key].label)]), 18.))
                    .child(fact(tr("Agora"), action(map[key])))
                    .child(fact(tr("De fábrica"), action(self.factory(layer)[key])))
                    .child(div().flex().mt(px(12.)).child(reset))
            }
        };
        let changed = match changed {
            0 => tr("Camada de fábrica").to_string(),
            1 => tr("1 tecla alterada").into(),
            n => trf("{} teclas alteradas", &[&n]),
        };
        let no_fn = !self.profile.settings.main.contains(&Binding::FN_KEY);
        body.child(div().flex_1())
            .when(no_fn, |el| {
                el.child(notice(tr("Nenhuma tecla é Fn: os atalhos da camada Fn deixam de funcionar.")).mb(px(12.)))
            })
            .child(div().flex().items_center().justify_between().child(text(changed, 13.)).child(reset_all))
    }

    /// Campo de busca e o que está escrito nele.
    pub fn search_field(&self, placeholder: &'static str, cx: &mut Context<Self>) -> (Stateful<Div>, String) {
        let typing = self.searching();
        let query = typing.unwrap_or(&self.search).to_string();
        let (shown, color) = match (typing, query.is_empty()) {
            (Some(value), _) => (format!("{value}|"), t::text_strong()),
            (None, true) => (placeholder.to_string(), t::text_muted()),
            (None, false) => (query.clone(), t::text_strong()),
        };
        let field = div()
            .id("busca")
            .debug_selector(|| "busca".into())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .h(px(40.))
            .px(px(12.))
            .rounded(px(6.))
            .border_1()
            .border_color(if typing.is_some() { t::accent() } else { t::overlay() })
            .bg(t::sunken())
            .cursor_text()
            .child(Icon::Search.view(16.).text_color(t::text()))
            .child(text(shown, 14.).text_color(color))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.start_search();
                    window.focus(&this.focus, cx);
                    cx.stop_propagation();
                    cx.notify();
                }),
            );
        (field, query)
    }

    fn catalog(&self, cx: &mut Context<Self>) -> Div {
        let (field, query) = self.search_field(tr("Buscar uma tecla"), cx);
        let found = search(&query);
        let nothing = found.is_empty();
        let mut id = 0;
        let mut sections = Vec::new();
        for (category, items) in found {
            let mut tiles = Vec::new();
            let items: Vec<Binding> = items.into_iter().filter(|b| self.supports(*b)).collect();
            if items.is_empty() {
                continue;
            }
            for binding in items {
                tiles.push(self.tile(id, binding, cx));
                id += 1;
            }
            sections.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .mt(px(16.))
                    .child(text(category, 14.).font_weight(t::SEMIBOLD).text_color(t::text_strong()))
                    .child(div().flex().flex_wrap().gap(px(6.)).children(tiles)),
            );
        }
        card().h(px(380.)).child(field).child(
            div()
                .id("catalogo")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .when(nothing, |el| el.child(text(tr("Nenhuma tecla com esse nome."), 14.).mt(px(16.))))
                .children(sections),
        )
    }

    fn tile(&self, id: usize, binding: Binding, cx: &mut Context<Self>) -> Stateful<Div> {
        let enabled = self.can_edit();
        let current = self.remapping.is_some_and(|key| self.profile.settings.map(self.layer)[key] == binding);
        tile_shape(binding)
            .id(("opcao", id))
            .debug_selector(|| format!("opcao-{id}"))
            .when(current, |el| el.border_color(t::accent()))
            .when(!enabled, |el| el.opacity(0.4))
            .when(enabled, |el| {
                el.cursor_pointer()
                    .hover(|s| s.bg(t::overlay_strong()))
                    .on_drag(binding, |binding, _, _, cx| cx.new(|_| Dragged(*binding)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(key) = this.remapping {
                            this.remap(key, binding);
                            cx.notify();
                        }
                    }))
            })
    }
}
