//! Tela Meus perfis: os quatro perfis gravados no teclado e os arquivos.

use device::backup;
use gpui::{div, prelude::*, px, ClickEvent, Context, Div, Stateful};
use model::{Binding, KEYS};

use crate::{
    lang::{name, tr},
    studio::Studio,
    theme as t,
    widgets::{button, card, card_title, heading, notice, text, Tone},
};

const NAME_HELP: &str = "Os nomes ficam guardados neste computador. O teclado só conhece os números.";

pub fn tag(value: impl Into<gpui::SharedString>) -> Div {
    text(value, 12.).flex_none().px(px(8.)).py(px(2.)).rounded(px(6.)).bg(t::overlay()).font_weight(t::SEMIBOLD)
}

impl Studio {
    pub fn profiles(&self, cx: &mut Context<Self>) -> Div {
        let rows = [[0, 1], [2, 3]].map(|pair| {
            div().flex().gap(px(12.)).children(pair.map(|index| self.profile_slot(index, cx))).into_any_element()
        });
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .w_full()
            .child(
                card()
                    .flex_none()
                    .h_auto()
                    .child(card_title(tr("Perfis no teclado"), Some(tr(NAME_HELP)), None))
                    .child(
                        text(
                            tr("Clique em um perfil para ativar. O atalho ao lado do nome troca direto no teclado."),
                            14.,
                        )
                        .mb(px(16.)),
                    )
                    .child(div().flex().flex_col().gap(px(12.)).children(rows)),
            )
            .child(self.profile_files(cx))
    }

    /// Atalho da camada Fn que ativa o perfil.
    fn profile_shortcut(&self, index: usize) -> Option<String> {
        let key = self.profile.settings.fn_layer.iter().position(|b| *b == Binding::profile(index as u8))?;
        Some(format!("Fn + {}", name(KEYS[key].label)))
    }

    fn profile_slot(&self, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let active = index == self.active_profile();
        let enabled = self.can_switch() && !active;
        let renaming = self.renaming(index);
        let name = match renaming {
            Some(value) => text(format!("{value}|"), 16.)
                .px(px(8.))
                .py(px(3.))
                .rounded(px(6.))
                .border_1()
                .border_color(t::accent())
                .bg(t::sunken())
                .text_color(t::text_strong()),
            None => heading(self.profile_name(index), 16.),
        };
        let rename = button(("renomear", index), tr("Renomear"), Tone::Secondary, true).on_click(cx.listener(
            move |this, _: &ClickEvent, window, cx| {
                this.start_rename(index);
                window.focus(&this.focus, cx);
                cx.stop_propagation();
                cx.notify();
            },
        ));
        div()
            .id(("perfil", index))
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(12.))
            .h(px(64.))
            .px(px(14.))
            .rounded(px(8.))
            .border_1()
            .border_color(if active { t::accent() } else { t::overlay() })
            .bg(t::overlay_weak())
            .when(enabled, |el| {
                el.cursor_pointer().hover(|s| s.bg(t::overlay())).on_click(cx.listener(move |this, _, _, cx| {
                    this.select_profile(index);
                    cx.notify();
                }))
            })
            .child(tag((index + 1).to_string()))
            .child(name.min_w_0().overflow_hidden().whitespace_nowrap())
            .children(self.profile_shortcut(index).map(tag))
            .child(div().flex_1())
            .when(active, |el| el.child(tag(tr("ATIVO")).bg(t::accent()).text_color(t::on_accent())))
            .child(rename)
    }

    fn profile_files(&self, cx: &mut Context<Self>) -> Div {
        let editable = self.can_edit();
        let export = button("exportar", tr("Exportar perfil ativo"), Tone::Secondary, true).on_click(cx.listener(
            |this, _, _, cx| {
                this.export_to(&backup::app_dir().join("perfis"));
                cx.notify();
            },
        ));
        let import = button("importar", tr("Importar para o perfil ativo"), Tone::Secondary, editable)
            .when(editable, |el| el.on_click(cx.listener(|this, _, _, cx| this.choose_import(cx))));
        card()
            .flex_none()
            .h_auto()
            .child(card_title(tr("Arquivos"), None, None))
            .child(
                text(
                    if self.is_own() {
                        tr("Um arquivo guarda os ajustes, os switches e as duas camadas de teclas do perfil.")
                    } else {
                        tr("Um arquivo guarda os ajustes e o mapa das teclas. Importar também troca a camada Fn, \
                         que vale para os quatro perfis.")
                    },
                    14.,
                )
                .mb(px(16.)),
            )
            .child(div().flex().gap(px(8.)).child(export).child(import))
            .children(self.file_message.clone().map(|message| notice(message).mt(px(16.))))
    }
}
