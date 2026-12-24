//! Tela Firmware: instalar o firmware próprio e, se preciso, voltar ao da Akko.

use device::update::{Image, Step, Target, UpdateError};
use gpui::{div, prelude::*, px, relative, Context, Div, PathPromptOptions};

use crate::{
    studio::{version, Studio},
    theme as t,
    widgets::{button, card, card_title, fact, heading, label, notice, text, Tone},
};

pub enum Update {
    Idle,
    Confirm(Image),
    Running(Step, f32),
    Done(Target),
    Failed(UpdateError),
}

fn explain(error: UpdateError) -> &'static str {
    match error {
        UpdateError::Busy => {
            "O Akko Cloud Driver está aberto e fala com o teclado. Feche-o também na bandeja do Windows e tente de \
             novo. Nada foi mudado."
        }
        UpdateError::NotAlone => "Deixe só um TAC75 HE conectado, pelo cabo. Nada foi mudado.",
        UpdateError::Backup => "Não deu para copiar os ajustes para Documentos. Nada foi mudado.",
        UpdateError::OtherBoard => "Os sensores deste teclado não estão onde este firmware espera. Nada foi mudado.",
        UpdateError::NotEntered => {
            "O teclado não entrou em atualização. Tire e ponha o cabo. Se ele não voltar a digitar, instale de novo."
        }
        UpdateError::Transfer => {
            "A gravação não terminou. O teclado continua em atualização e não digita: tente de novo."
        }
        UpdateError::NotBack => {
            "O firmware foi gravado, mas o teclado não respondeu. Tire e ponha o cabo. Se precisar, repita até 4 \
             vezes: ele volta sozinho para atualização."
        }
        UpdateError::WrongBoard => {
            "O firmware foi gravado, mas os sensores não batem e ele não foi aprovado. Ligando e desligando 4 vezes, \
             o teclado volta para atualização."
        }
    }
}

impl Studio {
    pub fn is_updating(&self) -> bool {
        matches!(self.update, Update::Running(..))
    }

    /// O teclado tem uma versão anterior do firmware próprio?
    fn is_outdated(&self) -> bool {
        self.keyboard_data().is_some_and(|k| k.snapshot.is_own() && k.snapshot.version < Image::OWN_VERSION)
    }

    fn choose_official(&mut self, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: true, directories: false, multiple: false, prompt: None };
        let chosen = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await {
                let _ = this.update(cx, |this, cx| {
                    let image = paths.first().and_then(|p| std::fs::read(p).ok()).and_then(|b| Image::official(&b));
                    match image {
                        Some(image) => this.update = Update::Confirm(image),
                        None => {
                            this.file_message = Some("Este arquivo não é a 5.02 oficial do TAC75 HE.".into());
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn firmware(&self, cx: &mut Context<Self>) -> Div {
        div().flex().gap(px(16.)).w_full().child(self.install_card(cx)).child(self.firmware_card(cx))
    }

    fn install_card(&self, cx: &mut Context<Self>) -> Div {
        let act = |id: &'static str, caption, tone, enabled, next: fn(&mut Studio), cx: &mut Context<Self>| {
            button(id, caption, tone, enabled).when(enabled, |el| {
                el.on_click(cx.listener(move |this, _, _, cx| {
                    next(this);
                    cx.notify();
                }))
            })
        };
        let ready = self.can_install();
        let ask: fn(&mut Studio) = |this| this.update = Update::Confirm(Image::own());
        let leave: fn(&mut Studio) = |this| this.update = Update::Idle;
        let body = card().child(card_title("Firmware próprio", None, None));
        let caption = match (self.is_waiting_firmware(), self.is_own()) {
            (true, _) => "Concluir a instalação",
            (_, true) if self.is_outdated() => "Atualizar",
            (_, true) => "Instalar de novo",
            _ => "Instalar",
        };
        match &self.update {
            Update::Idle => body
                .child(text(
                    "Folga no fundo que funciona em qualquer velocidade, curva para o seu switch, calibração por \
                     aperto e Rapid Trigger contínuo.",
                    14.,
                ))
                .child(text("Não tem luzes, trava da tecla Windows, troca WASD nem roda do mouse.", 14.).mt(px(12.)))
                .child(div().flex_1())
                .when(self.is_waiting_firmware(), |el| {
                    el.child(notice("O teclado está em atualização e não digita até receber um firmware.").mb(px(12.)))
                })
                .child(div().flex().child(act("instalar", caption, Tone::Primary, ready, ask, cx))),
            Update::Confirm(image) => {
                let official = image.target() == Target::Official;
                // De uma versão nossa para outra, o bootloader não toca nos ajustes.
                let update = !official && self.is_own();
                let title = match (official, update) {
                    (true, _) => "Voltar para a 5.02 da Akko?",
                    (_, true) => "Atualizar o firmware próprio?",
                    _ => "Instalar o firmware próprio?",
                };
                let losses: &[&str] = if update {
                    &["• Ajustes, perfis e calibração continuam no teclado."]
                } else {
                    &[
                        "• O firmware atual é apagado, e não dá para copiá-lo antes.",
                        "• Os quatro perfis são apagados. O app só traz de volta o ativo: exporte os outros antes.",
                        "• A calibração continua no teclado.",
                    ]
                };
                body.child(heading(title, 20.).mb(px(8.)).text_color(t::accent()))
                    .children(losses.iter().map(|line| text(*line, 14.)))
                    .child(text("• Não tire o cabo nem desligue o PC até terminar.", 14.))
                    .child(text("• Tenha outro teclado ou o mouse à mão: este para de digitar.", 14.))
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(act("confirmar", "Apagar e gravar", Tone::Primary, ready, Studio::install, cx))
                            .child(act("desistir", "Cancelar", Tone::Secondary, true, leave, cx).h(px(40.))),
                    )
            }
            Update::Running(step, ratio) => {
                let name = match step {
                    Step::Saving => "Copiando ajustes e calibração",
                    Step::Entering => "Entrando em atualização",
                    Step::Sending => "Gravando",
                    Step::Restarting => "Esperando o teclado voltar",
                };
                body.child(heading("Não tire o cabo", 20.).mt(px(16.)).text_color(t::accent()))
                    .child(label(name).mt(px(16.)))
                    .child(
                        div()
                            .mt(px(10.))
                            .h(px(8.))
                            .w_full()
                            .rounded_full()
                            .bg(t::sunken())
                            .child(div().h_full().rounded_full().bg(t::success()).w(relative(*ratio))),
                    )
            }
            Update::Done(target) => {
                let message = match target {
                    Target::Own if self.was_own => {
                        "Os sensores foram conferidos. Seus ajustes, perfis e calibração continuam no teclado."
                    }
                    Target::Own => {
                        "Os sensores foram conferidos e a calibração da Akko foi aproveitada. Para trazer seus \
                         ajustes, use Configurações gerais, em Voltar aos ajustes da cópia. Depois, faça a \
                         calibração guiada."
                    }
                    Target::Official => "O teclado está com a 5.02 da Akko.",
                };
                body.child(heading("Pronto", 20.).mt(px(16.)).text_color(t::success()))
                    .child(text(message, 14.))
                    .child(div().flex_1())
                    .child(div().flex().child(act("fechar", "Fechar", Tone::Secondary, true, leave, cx)))
            }
            Update::Failed(error) => body
                .child(heading("Não terminou", 20.).mt(px(16.)).text_color(t::danger()))
                .child(text(explain(*error), 14.))
                .child(div().flex_1())
                .child(div().flex().child(act("de-novo", "Tentar de novo", Tone::Primary, true, leave, cx))),
        }
    }

    fn firmware_card(&self, cx: &mut Context<Self>) -> Div {
        let now = match self.keyboard_data() {
            Some(k) if k.lost.is_some() => "Desconectado".into(),
            Some(k) => format!("{} {}", if self.is_own() { "Próprio" } else { "Akko" }, version(k.snapshot.version)),
            None if self.is_waiting_firmware() => "Nenhum, em atualização".into(),
            None => "Nenhum teclado conectado".to_string(),
        };
        let ready = self.can_install() && (self.is_own() || self.is_waiting_firmware());
        let choose = button("oficial", "Escolher o arquivo da 5.02", Tone::Secondary, ready)
            .when(ready, |el| el.on_click(cx.listener(|this, _, _, cx| this.choose_official(cx))));
        card()
            .child(card_title("Neste teclado", None, None))
            .child(fact("Firmware", now))
            .child(fact("Vem com o app", format!("Próprio {}", version(Image::OWN_VERSION))))
            .child(div().flex_1())
            .child(label("SAÍDA DE EMERGÊNCIA"))
            .child(
                text(
                    "Só se o firmware próprio der problema. A 5.03 original não pode ser copiada; a única que dá \
                     para gravar de volta é a 5.02 oficial.",
                    13.,
                )
                .my(px(8.))
                .text_color(t::text_muted()),
            )
            .child(div().flex().child(choose))
            .children(self.file_message.clone().map(|message| notice(message).mt(px(12.))))
    }
}
