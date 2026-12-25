//! Tela Firmware: instalar o firmware próprio e, se preciso, voltar ao da Akko.

use std::time::Duration;

use device::{
    backup,
    update::{keep_official, Image, Step, Target, UpdateError},
    Command,
};
use gpui::{div, prelude::*, px, relative, Context, Div, PathPromptOptions};

use crate::{
    lang::{tr, trf},
    studio::{version, Studio},
    theme as t,
    widgets::{button, card, card_title, fact, heading, label, notice, text, Tone},
};

pub enum Update {
    Idle,
    /// Buscando a 5.02 da Akko.
    Fetching,
    /// O aviso, e quantos passos de `TICK` faltam para poder confirmar.
    Confirm {
        image: Image,
        left: u8,
    },
    Running(Step, f32),
    Done(Target),
    Failed(UpdateError),
}

const TICK: Duration = Duration::from_millis(250);
const TICKS_PER_SECOND: u8 = 4;
/// Tempo para ler o aviso antes de poder apagar o firmware, em segundos.
const READING_TIME: u8 = 5;

impl Update {
    pub fn confirm(image: Image) -> Self {
        Update::Confirm { image, left: READING_TIME * TICKS_PER_SECOND }
    }
}

fn explain(error: UpdateError) -> String {
    let text = match error {
        UpdateError::OtherVersion(found) => {
            return trf(
                "Este teclado tem a versão {} da Akko, que o TEC não conhece. Ela pode ser de uma placa diferente, \
                 então o firmware próprio não pode ser instalado. Nada foi mudado.",
                &[&version(found)],
            )
        }
        UpdateError::Unverified => {
            tr("O teclado entrou em atualização, e nesse estado ele não diz o modelo. Nada foi mudado. Tente de novo.")
        }
        UpdateError::NoRescue => {
            tr("Não deu para baixar a 5.02 da Akko, e sem ela não há como voltar. Confira a internet, ou use um \
             arquivo. Nada foi mudado.")
        }
        UpdateError::Busy => {
            tr("O Akko Cloud Driver está aberto e fala com o teclado. Feche-o também na bandeja do Windows e tente de \
             novo. Nada foi mudado.")
        }
        UpdateError::NotAlone => tr("Deixe só um TAC75 HE conectado, pelo cabo. Nada foi mudado."),
        UpdateError::Backup => tr("Não deu para copiar os ajustes para Documentos. Nada foi mudado."),
        UpdateError::OtherBoard => {
            tr("Os sensores deste teclado não estão onde este firmware espera. Nada foi mudado.")
        }
        UpdateError::NotEntered => tr(
            "O teclado não entrou em atualização. Tire e ponha o cabo. Se ele não voltar a digitar, instale de novo.",
        ),
        UpdateError::Transfer => {
            tr("A gravação não terminou. O teclado continua em atualização e não digita: tente de novo.")
        }
        UpdateError::NotBack => {
            tr("O firmware foi gravado, mas o teclado não respondeu. Tire e ponha o cabo. Se precisar, repita até 4 \
             vezes: ele volta sozinho para atualização.")
        }
        UpdateError::WrongBoard => tr(
            "O firmware foi gravado, mas os sensores não batem e ele não foi aprovado. Ligando e desligando 4 vezes, \
             o teclado volta para atualização.",
        ),
    };
    text.into()
}

impl Studio {
    pub fn is_updating(&self) -> bool {
        matches!(self.update, Update::Running(..))
    }

    /// O teclado tem uma versão anterior do firmware próprio?
    fn is_outdated(&self) -> bool {
        self.keyboard_data().is_some_and(|k| k.snapshot.is_own() && k.snapshot.version < Image::OWN_VERSION)
    }

    /// O firmware da Akko está no teclado e funcionando. Se a troca parou no meio,
    /// ele já foi apagado, e não há mais o que conferir.
    fn has_stock(&self) -> bool {
        self.is_akko() && !self.is_waiting_firmware()
    }

    /// Mostra o aviso. Partindo da Akko, também confere se é o teclado exato.
    pub fn ask_install(&mut self) {
        self.checked = None;
        self.file_message = None;
        self.update = Update::confirm(Image::own());
        if self.has_stock() {
            self.send(Command::Check);
        }
    }

    /// Traz a 5.02 da Akko. O aviso aparece quando ela chegar.
    pub fn ask_official(&mut self) {
        self.checked = None;
        self.file_message = None;
        self.update = Update::Fetching;
        self.send(Command::Official);
    }

    /// Conta os segundos do aviso. Só desenhar não faria o tempo passar na tela.
    pub fn count_down(&mut self, cx: &mut Context<Self>) {
        // Desistir e pedir de novo não pode deixar duas contagens correndo.
        self.countdown += 1;
        let mine = self.countdown;
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(TICK).await;
            let waiting = this.update(cx, |this, cx| {
                if this.countdown != mine {
                    return false;
                }
                cx.notify();
                match &mut this.update {
                    Update::Confirm { left, .. } => {
                        *left = left.saturating_sub(1);
                        *left > 0
                    }
                    update => matches!(update, Update::Fetching),
                }
            });
            if !waiting.unwrap_or(false) {
                break;
            }
        })
        .detach();
    }

    /// O aviso já pôde ser lido, e nada impede a troca.
    pub fn may_erase(&self) -> bool {
        let read = matches!(self.update, Update::Confirm { left: 0, .. });
        let right = !self.has_stock() || matches!(self.checked, Some(Ok(_)));
        self.can_install() && read && right
    }

    fn choose_official(&mut self, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: true, directories: false, multiple: false, prompt: None };
        let chosen = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await {
                let _ = this.update(cx, |this, cx| {
                    let file = paths.first().and_then(|p| std::fs::read(p).ok());
                    let image = file.and_then(|file| keep_official(&backup::default_dir(), &file));
                    match image {
                        // Na Akko, ela só fica guardada para depois.
                        Some(_) if this.is_akko() => {
                            this.update = Update::Idle;
                            this.file_message = Some(tr("A 5.02 da Akko está guardada no PC.").into());
                        }
                        Some(image) => {
                            this.update = Update::confirm(image);
                            this.count_down(cx);
                        }
                        None => {
                            this.file_message = Some(tr("Este arquivo não é a 5.02 oficial do TAC75 HE.").into());
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn firmware(&self, cx: &mut Context<Self>) -> Div {
        if let Update::Confirm { image, left } = &self.update {
            return div().w_full().child(self.danger_card(image.target(), *left, cx));
        }
        div().flex().gap(px(16.)).w_full().child(self.install_card(cx)).child(self.firmware_card(cx))
    }

    /// O aviso ocupa a tela inteira: apagar o firmware é o maior risco do app.
    fn danger_card(&self, target: Target, left: u8, cx: &mut Context<Self>) -> Div {
        let official = target == Target::Official;
        let update = !official && self.is_own();
        let mut dangers = vec![match (official, update) {
            (true, _) => tr("O FIRMWARE ATUAL SERÁ APAGADO E TROCADO PELA 5.02 OFICIAL DA AKKO."),
            (_, true) => tr("O FIRMWARE ATUAL SERÁ APAGADO E TROCADO PELA VERSÃO NOVA."),
            _ => tr("O FIRMWARE ORIGINAL DA AKKO SERÁ APAGADO, E NÃO DÁ PARA COPIÁ-LO ANTES."),
        }];
        if self.is_waiting_firmware() {
            dangers.push(tr(
                "NESTE ESTADO O TECLADO NÃO DIZ O MODELO. SÓ CONTINUE SE ELE FOR O AKKO TAC75 HE COM FIO: EM OUTRO \
                 TECLADO, ISTO PODE INUTILIZÁ-LO.",
            ));
        }
        dangers.push(tr("SE ALGO DER MUITO ERRADO, SÓ ABRINDO O TECLADO PARA RECUPERAR."));
        if official {
            dangers.push(tr("ESTA VOLTA NUNCA FOI TESTADA EM UM TECLADO DE VERDADE, SÓ EM UM SIMULADO."));
        } else if !update {
            dangers.push(tr("ESTE FIRMWARE SÓ FOI TESTADO EM UM TECLADO."));
        }
        dangers.push(if update {
            tr("AJUSTES, PERFIS E CALIBRAÇÃO CONTINUAM NO TECLADO.")
        } else {
            tr("OS QUATRO PERFIS SERÃO APAGADOS. O APP SÓ TRAZ DE VOLTA O ATIVO: EXPORTE OS OUTROS ANTES.")
        });
        dangers.push(tr("NÃO TIRE O CABO NEM DESLIGUE O PC ATÉ TERMINAR. O TECLADO NÃO DIGITA NESSE TEMPO."));

        let check = self.has_stock().then(|| match &self.checked {
            None => (tr("Conferindo se é o teclado certo…").to_string(), t::text()),
            Some(Ok(found)) => (
                trf(
                    "Teclado reconhecido: Akko TAC75 HE, ID 2782, firmware {}, com as 83 teclas no lugar certo.",
                    &[&version(*found)],
                ),
                t::success(),
            ),
            Some(Err(error)) => (explain(*error), t::danger()),
        });
        let ready = self.may_erase();
        let caption = match left {
            0 => tr("ENTENDI OS RISCOS: APAGAR E GRAVAR").to_string(),
            left => trf("LEIA O AVISO: {} s", &[&left.div_ceil(TICKS_PER_SECOND)]),
        };
        let erase = button("confirmar", caption, Tone::Danger, ready).when(ready, |el| {
            el.on_click(cx.listener(|this, _, _, cx| {
                this.install();
                cx.notify();
            }))
        });
        let leave = button("desistir", tr("Cancelar"), Tone::Secondary, true).h(px(40.)).on_click(cx.listener(
            |this, _, _, cx| {
                this.update = Update::Idle;
                cx.notify();
            },
        ));
        card()
            .h_auto()
            .min_h(px(380.))
            .w_full()
            .border_2()
            .border_color(t::danger())
            .child(
                heading(tr("ATENÇÃO: ISTO PODE INUTILIZAR O SEU TECLADO"), 30.)
                    .line_height(px(38.))
                    .mb(px(12.))
                    .text_color(t::danger()),
            )
            .children(dangers.into_iter().map(|danger| {
                div()
                    .flex()
                    .gap(px(12.))
                    .py(px(5.))
                    .child(text("•", 16.).flex_none().font_weight(t::BOLD).text_color(t::danger()))
                    .child(text(danger, 16.).min_w_0().font_weight(t::BOLD).text_color(t::text_strong()))
            }))
            .children(
                check.map(|(message, color)| text(message, 15.).mt(px(14.)).font_weight(t::SEMIBOLD).text_color(color)),
            )
            .child(div().flex_1().min_h(px(16.)))
            .child(div().flex().flex_none().gap(px(8.)).child(erase).child(leave))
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
        let leave: fn(&mut Studio) = |this| this.update = Update::Idle;
        let body = card().child(card_title(tr("Firmware próprio"), None, None));
        let caption = match (self.is_waiting_firmware(), self.is_own()) {
            (true, _) => tr("Concluir a instalação"),
            (_, true) if self.is_outdated() => tr("Atualizar"),
            (_, true) => tr("Instalar de novo"),
            _ => tr("Instalar"),
        };
        match &self.update {
            Update::Idle => body
                .child(text(
                    tr("Folga no fundo que funciona em qualquer velocidade, curva para o seu switch, calibração por \
                     aperto e Rapid Trigger contínuo."),
                    14.,
                ))
                .child(
                    text(tr("A luz é de uma cor só, sem efeitos. Não tem troca WASD nem roda do mouse."), 14.)
                        .mt(px(12.)),
                )
                .child(div().flex_1())
                .when(self.is_waiting_firmware(), |el| {
                    el.child(
                        notice(tr("O teclado está em atualização e não digita até receber um firmware.")).mb(px(12.)),
                    )
                })
                .child(div().flex().child(button("instalar", caption, Tone::Primary, ready).when(ready, |el| {
                    el.on_click(cx.listener(|this, _, _, cx| {
                        this.ask_install();
                        this.count_down(cx);
                        cx.notify();
                    }))
                }))),
            // Tem a sua própria tela.
            Update::Confirm { .. } => body,
            Update::Fetching => body
                .child(heading(tr("Baixando a 5.02 da Akko"), 20.).mt(px(16.)).text_color(t::accent()))
                .child(text(tr("Ela vem do servidor da própria Akko, e o TEC confere se é a oficial."), 14.))
                .child(div().flex_1())
                .child(div().flex().child(act("desistir", tr("Cancelar"), Tone::Secondary, true, leave, cx))),
            Update::Running(step, ratio) => {
                let name = match step {
                    Step::Rescue => tr("Guardando a 5.02 da Akko, para poder voltar"),
                    Step::Saving => tr("Copiando ajustes e calibração"),
                    Step::Entering => tr("Entrando em atualização"),
                    Step::Sending => tr("Gravando"),
                    Step::Restarting => tr("Esperando o teclado voltar"),
                };
                body.child(heading(tr("Não tire o cabo"), 20.).mt(px(16.)).text_color(t::accent()))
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
                        tr("Os sensores foram conferidos. Seus ajustes, perfis e calibração continuam no teclado.")
                    }
                    Target::Own => {
                        tr("Os sensores foram conferidos e a calibração da Akko foi aproveitada. Para trazer seus \
                         ajustes, use Configurações gerais, em Voltar aos ajustes da cópia. Depois, faça a \
                         calibração guiada.")
                    }
                    Target::Official => {
                        tr("O teclado está com a 5.02 da Akko. Para trazer seus ajustes, use Configurações gerais, em \
                         Voltar aos ajustes da cópia.")
                    }
                };
                body.child(heading(tr("Pronto"), 20.).mt(px(16.)).text_color(t::success()))
                    .child(text(message, 14.))
                    .child(div().flex_1())
                    .child(div().flex().child(act("fechar", tr("Fechar"), Tone::Secondary, true, leave, cx)))
            }
            Update::Failed(error) => body
                .child(heading(tr("Não terminou"), 20.).mt(px(16.)).text_color(t::danger()))
                .child(text(explain(*error), 14.))
                .child(div().flex_1())
                .child(div().flex().child(act("de-novo", tr("Tentar de novo"), Tone::Primary, true, leave, cx))),
        }
    }

    fn firmware_card(&self, cx: &mut Context<Self>) -> Div {
        let now = match self.keyboard_data() {
            Some(k) if k.lost.is_some() => tr("Desconectado").into(),
            Some(k) => {
                format!("{} {}", if self.is_own() { tr("Próprio") } else { "Akko" }, version(k.snapshot.version))
            }
            None if self.is_waiting_firmware() => tr("Nenhum, em atualização").into(),
            None => tr("Nenhum teclado conectado").to_string(),
        };
        let ready = self.can_install() && (self.is_own() || self.is_waiting_firmware());
        let back = button("voltar-akko", tr("Voltar ao firmware da Akko"), Tone::Secondary, ready).when(ready, |el| {
            el.on_click(cx.listener(|this, _, _, cx| {
                this.ask_official();
                this.count_down(cx);
                cx.notify();
            }))
        });
        let any = self.can_install();
        let choose = button("oficial", tr("Usar um arquivo"), Tone::Secondary, any)
            .when(any, |el| el.on_click(cx.listener(|this, _, _, cx| this.choose_official(cx))));
        card()
            .child(card_title(tr("Neste teclado"), None, None))
            .child(fact("Firmware", now))
            .child(fact(tr("Vem com o app"), format!("{} {}", tr("Próprio"), version(Image::OWN_VERSION))))
            .child(div().flex_1())
            .child(label(tr("VOLTAR À AKKO")))
            .child(
                text(
                    tr("Grava a 5.02 oficial, que o TEC baixa do servidor da Akko e guarda no PC. A 5.03 original não \
                     pode ser copiada nem baixada."),
                    13.,
                )
                .my(px(8.))
                .text_color(t::text_muted()),
            )
            .child(div().flex().gap(px(8.)).child(back).child(choose))
            .children(self.file_message.clone().map(|message| notice(message).mt(px(12.))))
    }
}
