//! Seletor de switches: um por tecla, com busca, marcas e espaçador.

use gpui::{deferred, div, prelude::*, px, Context, Div, MouseButton, Stateful};
use model::{LISTED, SPACER_STEP, SWITCHES};

use crate::{
    drawing::switch_top,
    icons::Icon,
    lang::{name, tr, trf},
    motion::Moving,
    remap::plain,
    studio::{Field, Studio},
    theme as t,
    widgets::{card, card_title, label, mm, notice, text},
};

const SPACER_HELP: &str = "Peça que encurta o curso. O tamanho dela é descontado do curso do switch.";
/// Espaçador que aparece ao ligar.
const FIRST_SPACER: u16 = 500;

/// Marcas, na ordem em que aparecem.
pub fn brands() -> Vec<&'static str> {
    let mut brands = Vec::new();
    for id in LISTED {
        let brand = SWITCHES[*id as usize].brand;
        if !brands.contains(&brand) {
            brands.push(brand);
        }
    }
    brands
}

/// Switches de uma marca que combinam com a busca, pelo nome ou pela marca.
pub fn find(query: &str, brand: Option<&str>) -> Vec<u8> {
    let query = plain(query);
    let wanted = |id: &u8| {
        let s = &SWITCHES[*id as usize];
        let name = plain(&format!("{} {}", name(s.brand), name(s.name)));
        brand.is_none_or(|b| b == s.brand) && query.split_whitespace().all(|word| name.contains(word))
    };
    LISTED.iter().copied().filter(wanted).collect()
}

impl Studio {
    /// Switches das teclas selecionadas ou, sem seleção, de todas.
    fn switches_in_use(&self) -> [bool; SWITCHES.len()] {
        let all = !self.has_selection();
        let mut used = [false; SWITCHES.len()];
        for (on, key) in self.selected.iter().zip(&self.profile.settings.keys) {
            used[key.switch as usize] |= *on || all;
        }
        used
    }

    /// Por que parte da tela está desativada.
    fn switch_limits(&self) -> Option<&'static str> {
        if !self.uses_switches() {
            Some(tr(
                "O firmware da Akko não usa o switch de cada tecla. Isto precisa do firmware próprio, em Firmware.",
            ))
        } else if !self.all_switches() {
            Some(tr("Os switches apagados e o espaçador precisam do firmware 1.04. Atualize na tela Firmware."))
        } else {
            None
        }
    }

    pub fn switches(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .gap(px(16.))
            .w_full()
            .child(self.switch_list(cx).h_full())
            .child(self.spacers(cx).flex_none().w(px(300.)).h(px(360.)))
    }

    fn switch_list(&self, cx: &mut Context<Self>) -> Div {
        let (field, query) = self.search_field(tr("Buscar um switch"), cx);
        let found = find(&query, self.brand);
        let used = self.switches_in_use();
        let nothing = found.is_empty();
        let tiles: Vec<_> = found.into_iter().map(|id| self.switch_tile(id, used[id as usize], cx)).collect();
        card()
            .pb(px(0.))
            .child(card_title(tr("Atribuir switches"), None, None))
            .child(
                text(
                    tr("Selecione teclas no desenho e escolha o switch que está nelas. Cada tecla pode ter um diferente."),
                    14.,
                )
                .mb(px(12.)),
            )
            .children(self.switch_limits().map(|limit| notice(limit).flex_none().mb(px(12.))))
            .child(div().flex().flex_none().gap(px(8.)).mb(px(12.)).child(field.flex_1()).child(self.brand_filter(cx)))
            .child(
                div()
                    .id("switches")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(div().grid().grid_cols(5).gap(px(8.)).children(tiles))
                    .when(nothing, |el| el.child(text(tr("Nenhum switch com esse nome."), 14.)))
                    .child(
                        notice(
                            tr("Não achou o seu? Use um com o mesmo curso, de preferência da mesma marca. Os milímetros \
                             de cada switch são estimados pelo curso."),
                        )
                        .my(px(12.)),
                    ),
            )
    }

    fn switch_tile(&self, id: u8, used: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let switch = &SWITCHES[id as usize];
        let known = self.knows_switch(id);
        let enabled = known && self.has_selection() && self.can_edit();
        let travel = if switch.published { format!("{} mm", mm(switch.travel)) } else { tr("curso suposto").into() };
        div()
            .id(("switch", id as usize))
            .debug_selector(|| format!("switch-{id}"))
            .flex()
            .flex_col()
            .items_center()
            .min_w_0()
            .h(px(124.))
            .pt(px(12.))
            .px(px(4.))
            .rounded(px(8.))
            .border_1()
            .border_color(if used { t::accent() } else { t::overlay() })
            .child(switch_top(id, 44.))
            .child(text(name(switch.brand), 11.).mt(px(6.)).text_color(t::text_muted()).whitespace_nowrap())
            .child(
                text(name(switch.name), 13.)
                    .max_w_full()
                    .truncate()
                    .font_weight(t::SEMIBOLD)
                    .text_color(t::text_strong()),
            )
            .child(text(travel, 11.).text_color(t::text_muted()))
            .when(!known, |el| el.opacity(0.35))
            .when(enabled, |el| {
                el.cursor_pointer().hover(|s| s.bg(t::overlay_weak())).on_click(cx.listener(move |this, _, _, cx| {
                    this.choose_switch(id);
                    cx.notify();
                }))
            })
    }

    fn brand_filter(&self, cx: &mut Context<Self>) -> Div {
        let row = |id: usize, caption: String, brand: Option<&'static str>, cx: &mut Context<Self>| {
            div()
                .id(("marca", id))
                .debug_selector(|| format!("marca-{id}"))
                .flex_none()
                .px(px(12.))
                .py(px(6.))
                .cursor_pointer()
                .when(self.brand == brand, |el| el.text_color(t::accent()))
                .hover(|s| s.bg(t::overlay()))
                .child(text(caption, 13.).whitespace_nowrap())
                .on_click(cx.listener(move |this, _, _, cx| {
                    (this.brand, this.brand_menu) = (brand, false);
                    cx.notify();
                }))
        };
        let mut rows = vec![row(0, tr("Todas as marcas").into(), None, cx)];
        rows.extend(brands().into_iter().enumerate().map(|(i, brand)| row(i + 1, name(brand), Some(brand), cx)));
        let open = self.brand_menu;
        let shown = self.motion.ease(Moving::Menu, open as u8 as f32);
        div()
            .relative()
            .flex_none()
            .w(px(200.))
            .child(
                div()
                    .id("filtro-marca")
                    .debug_selector(|| "filtro-marca".into())
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(40.))
                    .px(px(12.))
                    .rounded(px(6.))
                    .bg(t::overlay())
                    .cursor_pointer()
                    .hover(|s| s.bg(t::overlay_strong()))
                    .child(
                        text(self.brand.map_or_else(|| tr("Filtrar por marca").to_string(), name), 13.)
                            .font_weight(t::SEMIBOLD),
                    )
                    .child(Icon::Down.view(14.).text_color(t::text()))
                    // Ao apertar, e não ao soltar: o aperto fora do menu já o fecha,
                    // e o clique o abriria de novo.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.brand_menu = !open;
                            cx.notify();
                        }),
                    ),
            )
            .when(shown > 0., |el| {
                el.child(deferred(
                    div()
                        .id("marcas")
                        .when(open, |el| el.occlude())
                        .absolute()
                        .opacity(shown)
                        .top(px(36. + 8. * shown))
                        .left_0()
                        .w_full()
                        .max_h(px(220.))
                        .flex()
                        .flex_col()
                        .overflow_y_scroll()
                        .py(px(6.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(t::key_border())
                        .bg(t::sunken())
                        .shadow_md()
                        .children(rows)
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            this.brand_menu = false;
                            cx.notify();
                        })),
                ))
            })
    }

    fn spacers(&self, cx: &mut Context<Self>) -> Div {
        let spacer = self.common(|k| k.spacer);
        let on = self.has_selection() && spacer != Some(0);
        let ready = self.has_selection() && self.can_edit() && self.all_switches();
        let switch =
            self.switch("espacador", on, ready, false).debug_selector(|| "espacador".into()).when(ready, |el| {
                el.on_click(cx.listener(move |this, _, _, cx| {
                    this.set_spacer(if on { 0 } else { FIRST_SPACER });
                    cx.notify();
                }))
            });
        let active = on && ready;
        card().child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .when(!self.has_selection() || !self.all_switches(), |el| el.opacity(0.5))
                .child(card_title(tr("Espaçadores"), Some(tr(SPACER_HELP)), Some(switch)))
                .child(text(tr("Se você usa espaçadores, selecione essas teclas e informe o tamanho exato."), 14.))
                .child(label(tr("TAMANHO")).mt(px(16.)).mb(px(10.)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(16.))
                        .child(self.slider(Field::Spacer, 60., active, cx))
                        .child(self.number(Field::Spacer, active, cx)),
                )
                .child(
                    text(trf("Em passos de {} mm.", &[&mm(SPACER_STEP)]), 12.).mt(px(8.)).text_color(t::text_muted()),
                )
                .child(div().flex_1())
                .child(notice(tr("Depois de pôr ou tirar um espaçador, calibre essas teclas de novo."))),
        )
    }
}
