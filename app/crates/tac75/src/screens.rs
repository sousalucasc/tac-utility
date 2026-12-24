//! Conteúdo de cada tela, abaixo do teclado.

use gpui::{div, prelude::*, px, relative, Context, Div, Stateful};
use model::SWITCHES;

use crate::{
    studio::{Calibration, Field, Page, Studio, COUNT},
    theme as t,
    widgets::{button, card, card_title, heading, label, mm, notice, switch_drawing, text, toggle, Tone},
};

const ACTUATION_HELP: &str = "Distância que a tecla precisa descer para ser acionada.";
const RAPID_HELP: &str =
    "A tecla solta e volta a acionar conforme muda de direção, sem esperar passar por um ponto fixo.";
const SPLIT_HELP: &str = "Usa uma sensibilidade para apertar e outra para soltar.";
const DEADZONE_HELP: &str = "Faixas no começo e no fim do curso em que pequenos movimentos são ignorados.";

fn row() -> Div {
    div().flex().gap(px(16.)).w_full()
}

fn column() -> Div {
    div().flex().flex_col().min_w_0()
}

fn paragraph(value: &'static str) -> Div {
    text(value, 14.).mb(px(16.))
}

impl Studio {
    pub fn screen(&self, cx: &mut Context<Self>) -> Div {
        match self.page {
            Page::Quick => self.quick(cx),
            Page::Actuation => self.actuation(cx),
            Page::Rapid => self.rapid(cx),
            Page::Switches => self.switches(cx),
            page => planned(page),
        }
    }

    fn quick(&self, cx: &mut Context<Self>) -> Div {
        let enabled = self.has_selection();
        let performance = self.profile.performance;
        row()
            .child(
                self.selectable(
                    column()
                        .child(card_title("Ponto de Atuação", Some(ACTUATION_HELP), None))
                        .child(paragraph("Define a que profundidade as teclas selecionadas são acionadas."))
                        .child(self.actuation_control(enabled, cx)),
                ),
            )
            .child(
                self.selectable(
                    column()
                        .child(card_title("Rapid Trigger", Some(RAPID_HELP), Some(self.rapid_toggle(cx))))
                        .child(paragraph("Aciona e solta a tecla pela intenção do movimento, e não por um ponto fixo."))
                        .child(self.sensitivity(cx)),
                ),
            )
            .child(
                card()
                    .child(card_title(
                        "Modo Desempenho",
                        None,
                        Some(toggle("desempenho", performance, true).on_click(cx.listener(|this, _, _, cx| {
                            this.change(|this| this.profile.performance = !this.profile.performance);
                            cx.notify();
                        }))),
                    ))
                    .child(paragraph("Dá prioridade à leitura das teclas e desliga os efeitos de luz."))
                    .child(div().flex_1())
                    .child(notice("Depende do firmware novo. No firmware original, este controle ficará desativado.")),
            )
    }

    fn actuation(&self, cx: &mut Context<Self>) -> Div {
        let enabled = self.has_selection();
        let deadzone = |name: &'static str, field: Field, cx: &mut Context<Self>| {
            div().flex().flex_col().gap(px(6.)).mb(px(14.)).child(label(name)).child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(self.slider(field, 150., enabled, cx))
                    .child(self.number(field, enabled, cx)),
            )
        };
        row()
            .child(
                self.selectable(
                    column()
                        .child(card_title("Definir o ponto de atuação", Some(ACTUATION_HELP), None))
                        .child(paragraph("Profundidade exata em que a tecla passa a contar como apertada."))
                        .child(label("MUDANDO O PONTO DE ATUAÇÃO DE"))
                        .child(label(self.count_label()).text_color(t::accent()).mb(px(16.)))
                        .child(self.actuation_control(enabled, cx)),
                ),
            )
            .child(
                self.selectable(
                    column()
                        .child(card_title("Deadzones", Some(DEADZONE_HELP), None))
                        .child(paragraph("Evita acionar sem querer no topo e soltar sem querer no fundo."))
                        .child(deadzone("NO TOPO", Field::TopDeadzone, cx))
                        .child(deadzone("NO FUNDO", Field::BottomDeadzone, cx))
                        .child(div().flex_1())
                        .child(notice("No firmware original, a do fundo só vale em apertos lentos.")),
                ),
            )
            .child(self.simulation(cx))
    }

    fn simulation(&self, cx: &mut Context<Self>) -> Div {
        const HEIGHT: f32 = 190.;
        let travel = self.switch().travel as f32;
        let key = self.simulated_key();
        let share = |um: u16| um as f32 / travel;
        let zone = || div().absolute().right_0().w(px(10.)).bg(t::danger().opacity(0.8));
        let pressed = self.engine.is_pressed();
        let (state, color) = if pressed { ("ACIONADA", t::success()) } else { ("SOLTA", t::text_muted()) };

        card()
            .child(card_title("Feedback Visual", None, None))
            .child(paragraph("Arraste o controle para descer a tecla e ver quando ela aciona e solta."))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(20.))
                    .child(self.slider(Field::Simulation, HEIGHT, true, cx))
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .w(px(40.))
                            .h(px(HEIGHT))
                            .rounded(px(6.))
                            .overflow_hidden()
                            .bg(t::sunken())
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .w_full()
                                    .h(relative(share(self.depth)))
                                    .bg(if pressed { t::success() } else { t::overlay_strong() }),
                            )
                            .child(zone().top_0().h(relative(share(key.top_deadzone))))
                            .child(zone().bottom_0().h(relative(share(key.bottom_deadzone))))
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .w_full()
                                    .h(px(2.))
                                    .top(relative(share(key.actuation)))
                                    .bg(t::accent()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(heading(format!("{} mm", mm(self.depth)), 24.))
                            .child(label(state).text_color(color))
                            .child(text("Amarelo: atuação", 12.).mt(px(12.)).text_color(t::text_muted()))
                            .child(text("Vermelho: deadzones", 12.).text_color(t::text_muted())),
                    ),
            )
    }

    fn rapid(&self, cx: &mut Context<Self>) -> Div {
        let active = self.profile.keys.iter().filter(|k| k.rapid_trigger).count();
        let on = self.rapid_on();
        let continuous = self.common(|k| k.continuous) == Some(true);
        row()
            .child(self.selectable(
                column()
                    .child(card_title("Ativar o Rapid Trigger", None, Some(self.rapid_toggle(cx))))
                    .child(paragraph("A tecla solta assim que você começa a levantar o dedo e aciona de novo assim que volta a descer. Começa depois do ponto de atuação."))
                    .child(
                        div()
                            .flex()
                            .gap(px(4.))
                            .child(label("ATIVO EM"))
                            .child(label(active.to_string()).text_color(t::accent()))
                            .child(label(if active == 1 { "TECLA" } else { "TECLAS" })),
                    ),
            ))
            .child(self.selectable(
                column()
                    .child(card_title("Sensibilidade", Some("Quanto menor a distância, mais cedo a tecla reage."), None))
                    .child(self.sensitivity(cx)),
            ))
            .child(self.selectable(
                column()
                    .when(!on && self.has_selection(), |el| el.opacity(0.5))
                    .child(card_title(
                        "Rapid Trigger Contínuo",
                        None,
                        Some(toggle("continuo", continuous, on).when(on, |el| {
                            el.on_click(cx.listener(move |this, _, _, cx| {
                                this.change_selected(|k| k.continuous = !continuous);
                                cx.notify();
                            }))
                        })),
                    ))
                    .child(paragraph("Ligado, o Rapid Trigger só termina quando a tecla é solta por completo. Desligado, termina no ponto de atuação."))
                    .child(div().flex_1())
                    .child(notice("Útil para toques rápidos e repetidos sem se preocupar com o ponto de atuação.")),
            ))
    }

    fn switches(&self, cx: &mut Context<Self>) -> Div {
        let grid = div().flex().gap(px(12.)).children(SWITCHES.iter().enumerate().map(|(i, s)| {
            let chosen = i == self.profile.switch;
            div()
                .id(("switch", i))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .flex_1()
                .min_w_0()
                .h(px(112.))
                .rounded(px(8.))
                .border_1()
                .border_color(if chosen { t::accent() } else { t::overlay() })
                .cursor_pointer()
                .hover(|s| s.bg(t::overlay_weak()))
                .child(text(s.brand, 12.).text_color(t::text_muted()))
                .child(text(s.name, 14.).font_weight(t::SEMIBOLD).text_color(t::text_strong()))
                .child(text(format!("{} mm", mm(s.travel)), 12.).mt(px(6.)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.choose_switch(i);
                    cx.notify();
                }))
        }));
        row()
            .child(
                card()
                    .child(card_title("Switch instalado", None, None))
                    .child(paragraph("Define o curso total usado para mostrar os valores em milímetros."))
                    .child(grid)
                    .child(div().flex_1())
                    .when(!self.switch().measured, |el| {
                        el.child(notice("Escala estimada: a curva deste switch ainda não foi medida nesta placa."))
                    }),
            )
            .child(self.calibration_card(cx))
    }

    fn calibration_card(&self, cx: &mut Context<Self>) -> Div {
        let start = |caption, cx: &mut Context<Self>| {
            button("iniciar", caption, Tone::Primary, true).on_click(cx.listener(|this, _, _, cx| {
                this.start_calibration(cx);
                cx.notify();
            }))
        };
        let cancel = button("cancelar", "Cancelar", Tone::Secondary, true).on_click(cx.listener(|this, _, _, cx| {
            this.calibration = Calibration::Idle;
            cx.notify();
        }));
        let body = card().child(card_title("Calibração guiada", None, None));
        match &self.calibration {
            Calibration::Idle => body
                .child(paragraph("Mede cada tecla solta e no fundo, para que os valores correspondam ao seu teclado."))
                .child(step(1, "Teclado solto por 2 segundos"))
                .child(step(2, "Apertar cada tecla até o fundo"))
                .child(step(3, "Conferir o resultado e salvar"))
                .child(div().flex_1())
                .child(div().flex().child(start("Simular calibração", cx))),
            Calibration::Rest => body
                .child(heading("Não encoste no teclado", 20.).mt(px(16.)).text_color(t::accent()))
                .child(paragraph("Medindo a posição de repouso das teclas."))
                .child(div().flex_1())
                .child(div().flex().child(cancel)),
            Calibration::Bottom(done) => {
                let count = done.iter().filter(|d| **d).count();
                body.child(heading("Aperte cada tecla até o fundo", 20.).mt(px(16.)).text_color(t::accent()))
                    .child(paragraph("As teclas prontas ficam verdes. Na demonstração, clique ou arraste no desenho."))
                    .child(label(format!("{count} DE {COUNT} TECLAS")))
                    .child(
                        div().mt(px(10.)).h(px(8.)).w_full().rounded_full().bg(t::sunken()).child(
                            div().h_full().rounded_full().bg(t::success()).w(relative(count as f32 / COUNT as f32)),
                        ),
                    )
                    .child(div().flex_1())
                    .child(div().flex().child(cancel))
            }
            Calibration::Done => body
                .child(heading("Simulação concluída", 20.).mt(px(16.)).text_color(t::success()))
                .child(paragraph(
                    "Nada foi gravado. Com o teclado conectado, o resultado aparece aqui antes de salvar.",
                ))
                .child(div().flex_1())
                .child(div().flex().child(start("Repetir", cx))),
        }
    }

    // Controles compartilhados

    /// Cartão que depende de haver teclas selecionadas. Sem elas, só o conteúdo
    /// fica apagado.
    fn selectable(&self, content: Div) -> Div {
        card().child(content.flex_1().when(!self.has_selection(), |el| el.opacity(0.5)))
    }

    fn count_label(&self) -> String {
        match self.selection().count() {
            0 => "nenhuma tecla".into(),
            1 => "1 tecla".into(),
            n => format!("{n} teclas"),
        }
    }

    fn actuation_control(&self, enabled: bool, cx: &mut Context<Self>) -> Div {
        let travel = self.switch().travel as f32;
        let pressed = self.value(Field::Actuation).map_or(0.4, |v| v as f32 / travel);
        div()
            .flex()
            .items_center()
            .gap(px(24.))
            .child(switch_drawing(pressed))
            .child(div().w(px(24.)))
            .child(self.slider(Field::Actuation, 100., enabled, cx))
            .child(self.number(Field::Actuation, enabled, cx))
    }

    fn rapid_on(&self) -> bool {
        self.has_selection() && self.common(|k| k.rapid_trigger) == Some(true)
    }

    fn rapid_toggle(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let (on, enabled) = (self.rapid_on(), self.has_selection());
        toggle("rapid", on, enabled).when(enabled, |el| {
            el.on_click(cx.listener(move |this, _, _, cx| {
                this.change_selected(|k| k.rapid_trigger = !on);
                cx.notify();
            }))
        })
    }

    fn sensitivity(&self, cx: &mut Context<Self>) -> Div {
        let on = self.rapid_on();
        let split = self.common(|k| k.split) == Some(true);
        let line = |name: &'static str, field: Field, cx: &mut Context<Self>| {
            div().flex().flex_col().gap(px(6.)).mt(px(10.)).child(label(name)).child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(self.slider(field, 150., on, cx))
                    .child(self.number(field, on, cx)),
            )
        };
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(text("Separar apertar e soltar", 14.).font_weight(t::SEMIBOLD))
                            .child(crate::widgets::help_icon("separar", SPLIT_HELP)),
                    )
                    .child(toggle("separar", split, on).when(on, |el| {
                        el.on_click(cx.listener(move |this, _, _, cx| {
                            this.change_selected(|k| k.split = !split);
                            cx.notify();
                        }))
                    })),
            )
            .map(|el| {
                if split {
                    el.child(line("APERTAR", Field::Press, cx)).child(line("SOLTAR", Field::Release, cx))
                } else {
                    el.child(line("SENSIBILIDADE", Field::Press, cx))
                }
            })
            .child(
                div().flex().justify_between().w(px(150.)).mt(px(4.)).children(
                    ["ALTA", "BAIXA"]
                        .map(|name| text(name, 11.).px(px(5.)).rounded(px(4.)).bg(t::overlay()).font_weight(t::BOLD)),
                ),
            )
    }
}

fn step(number: u8, name: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .mb(px(8.))
        .child(
            div()
                .flex()
                .size(px(24.))
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(t::overlay())
                .child(text(number.to_string(), 12.).font_weight(t::BOLD)),
        )
        .child(text(name, 14.))
}

fn planned(page: Page) -> Div {
    let step = page.planned().unwrap_or_default();
    row().child(
        card()
            .items_center()
            .justify_center()
            .child(heading(format!("{} chega na etapa {step}", page.title()), 20.))
            .child(text("Esta tela ainda não existe. A ordem das etapas está em plano/README.md.", 14.).mt(px(8.))),
    )
}
