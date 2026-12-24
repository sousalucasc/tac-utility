//! Conteúdo de cada tela, abaixo do teclado.

use gpui::{div, prelude::*, px, relative, Context, Div, Stateful};
use model::{KeySettings, KEYS, SWITCHES};

use device::Firmware;

use crate::{
    studio::{explain, version, Calibration, Field, Keyboard, Page, Studio, COUNT},
    theme as t,
    widgets::{button, card, card_title, fact, heading, label, mm, notice, switch_drawing, text, toggle, Tone},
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
            Page::General => self.general(cx),
            Page::Profiles => self.profiles(cx),
            Page::Remap => self.remap_screen(cx),
            Page::Firmware => self.firmware(cx),
            page => planned(page),
        }
    }

    fn quick(&self, cx: &mut Context<Self>) -> Div {
        let enabled = self.selection_editable();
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
                        Some(toggle("desempenho", performance, self.is_demo(), !self.is_demo()).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.change(|this| this.profile.performance = !this.profile.performance);
                                cx.notify();
                            },
                        ))),
                    ))
                    .child(paragraph("Dá prioridade à leitura das teclas e desliga os efeitos de luz."))
                    .child(div().flex_1())
                    .child(notice(if self.is_own() {
                        "Este firmware já funciona assim: ele não tem efeitos de luz."
                    } else {
                        "Depende do firmware novo. No firmware original, este controle ficará desativado."
                    })),
            )
    }

    fn actuation(&self, cx: &mut Context<Self>) -> Div {
        let enabled = self.selection_editable();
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
                        .child(notice(self.deadzone_warning())),
                ),
            )
            .child(match self.keyboard_data() {
                Some(keyboard) => self.live(keyboard),
                None => self.simulation(cx),
            })
    }

    /// O firmware original troca a deadzone do fundo em apertos rápidos. Ver
    /// `tac75-specs/04-deadzone-e-calibracao.md`.
    fn deadzone_warning(&self) -> String {
        match self.keyboard_data().map(|k| &k.snapshot.firmware) {
            Some(Firmware::Akko(akko)) => {
                let fixed = mm(100 + 50 * akko.options.rt_stability as u16);
                let when = if akko.options.anti_mistouch { "Em todo aperto" } else { "Em aperto rápido" };
                format!("{when}, este firmware usa {fixed} mm no lugar da deadzone do fundo.")
            }
            Some(Firmware::Own { .. }) => {
                "A deadzone do fundo é a folga: dentro dela a tecla marca o curso inteiro e não solta.".into()
            }
            None => "No firmware original, a do fundo só vale em apertos lentos.".into(),
        }
    }

    /// Barra de profundidade, com as deadzones e a atuação da tecla.
    fn depth_bar(&self, key: KeySettings, depth: u16, active: bool, height: f32) -> Div {
        let travel = key.travel() as f32;
        let share = |um: u16| relative((um as f32 / travel).min(1.));
        let zone = || div().absolute().right_0().w(px(10.)).bg(t::danger().opacity(0.8));
        let fill = if active { t::success() } else { t::overlay_strong() };
        div()
            .relative()
            .flex_none()
            .w(px(40.))
            .h(px(height))
            .rounded(px(6.))
            .overflow_hidden()
            .bg(t::sunken())
            .child(div().absolute().top_0().left_0().w_full().h(share(depth)).bg(fill))
            .child(zone().top_0().h(share(key.top_deadzone)))
            .child(zone().bottom_0().h(share(key.bottom_deadzone)))
            .child(div().absolute().left_0().w_full().h(px(2.)).top(share(key.actuation)).bg(t::accent()))
    }

    fn live(&self, keyboard: &Keyboard) -> Div {
        const HEIGHT: f32 = 190.;
        let body = card().child(card_title("Profundidade ao vivo", None, None));
        if let Some(problem) = keyboard.lost {
            return body.child(paragraph(explain(problem)));
        }
        let Some((index, deepest)) = keyboard.last else {
            return body.child(paragraph("Aperte uma tecla no teclado para ver até onde ela desce."));
        };
        let depth = keyboard.depths[index];
        let steps = match self.is_own() {
            true => "Dentro da folga do fundo, a tecla marca o curso inteiro.",
            false => "O teclado envia a profundidade em passos de cerca de 0,10 mm.",
        };
        body.child(paragraph(steps)).child(
            div()
                .flex()
                .items_center()
                .gap(px(20.))
                .child(self.depth_bar(self.profile.settings.keys[index], depth, depth > 0, HEIGHT))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(label(format!("TECLA {}", KEYS[index].label.to_uppercase())).text_color(t::accent()))
                        .child(heading(format!("{} mm", mm(depth)), 24.))
                        .child(text(format!("Ponto mais fundo: {} mm", mm(deepest)), 13.))
                        .child(text("Amarelo: atuação", 12.).mt(px(12.)).text_color(t::text_muted()))
                        .child(text("Vermelho: deadzones", 12.).text_color(t::text_muted())),
                ),
        )
    }

    fn general(&self, cx: &mut Context<Self>) -> Div {
        let Some(Keyboard { snapshot, lost, backup, .. }) = self.keyboard_data() else {
            let reason = self.problem.map_or("Procurando o teclado.", explain);
            return row().child(card().child(card_title("Teclado", None, None)).child(paragraph(reason)));
        };

        let same = |b: &device::Backup| b.settings.same_as(&self.profile.settings);
        let restorable = self.can_edit() && backup.as_ref().is_some_and(|b| !same(b));
        let copy = match backup {
            Some(b) => b.path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            None => "Feita antes da primeira gravação".into(),
        };
        let restore = button("restaurar", "Voltar aos ajustes da cópia", Tone::Secondary, restorable);
        let restore = restore.when(restorable, |el| {
            el.on_click(cx.listener(|this, _, _, cx| {
                this.restore_backup();
                cx.notify();
            }))
        });
        let on_off = |on| if on { "Ligado" } else { "Desligado" };
        let rapid = snapshot.settings.keys.iter().filter(|k| k.rapid_trigger).count();
        row()
            .child(
                card()
                    .child(card_title("Teclado", None, None))
                    .child(fact("Modelo", "Akko TAC75 HE"))
                    .child(fact(
                        "Firmware",
                        format!("{} {}", if snapshot.is_own() { "Próprio" } else { "Akko" }, version(snapshot.version)),
                    ))
                    .child(fact("Conexão", if lost.is_some() { "Desconectado" } else { "Cabo USB" }))
                    .child(fact("Taxa de atualização", format!("{} Hz", snapshot.polling_hz)))
                    .child(fact("Perfil ativo", self.names[self.active_profile()].clone()))
                    .child(fact("Cópia dos ajustes", copy))
                    .child(div().flex_1())
                    .child(div().flex().child(restore)),
            )
            .child(
                card()
                    .child(card_title("Comportamento", None, None))
                    .child(fact("Teclas com Rapid Trigger", format!("{rapid} de {COUNT}")))
                    .map(|el| match &snapshot.firmware {
                        Firmware::Akko(akko) => {
                            let switch = match akko.switch {
                                Some(0) => "Gateron (genérico)".to_string(),
                                Some(code) => format!("Código {code}"),
                                None => "Diferente entre as teclas".into(),
                            };
                            el.child(fact("Switch configurado", switch))
                                .child(fact("Antitoque acidental", on_off(akko.options.anti_mistouch)))
                                .child(fact("Estabilidade do RT", format!("{} de 5", akko.options.rt_stability)))
                        }
                        Firmware::Own { .. } => {
                            let continuous =
                                snapshot.settings.keys.iter().filter(|k| k.rapid_trigger && k.continuous).count();
                            el.child(fact("Rapid Trigger Contínuo", format!("{continuous} de {COUNT}")))
                                .child(fact("Switch", self.switch_name()))
                        }
                    })
                    .child(div().flex_1())
                    .child(notice(self.deadzone_warning())),
            )
    }

    fn simulation(&self, cx: &mut Context<Self>) -> Div {
        const HEIGHT: f32 = 190.;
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
                    .child(self.depth_bar(self.simulated_key(), self.depth, pressed, HEIGHT))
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
        let active = self.profile.settings.keys.iter().filter(|k| k.rapid_trigger).count();
        let on = self.rapid_on();
        let live = on && !self.is_akko() && self.can_edit();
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
                        Some(toggle("continuo", continuous, live, !live).when(live, |el| {
                            el.on_click(cx.listener(move |this, _, _, cx| {
                                this.change_selected(|k| k.continuous = !continuous);
                                cx.notify();
                            }))
                        })),
                    ))
                    .child(paragraph("Ligado, o Rapid Trigger só termina quando a tecla é solta por completo. Desligado, termina no ponto de atuação."))
                    .child(div().flex_1())
                    .child(notice(if !self.is_akko() {
                            "Útil para toques rápidos e repetidos sem se preocupar com o ponto de atuação."
                        } else {
                            "O firmware original não tem esta opção. Ela chega com o firmware novo."
                        })),
            ))
    }

    /// Switch das teclas selecionadas, ou de todas sem seleção.
    fn common_switch(&self) -> Option<u8> {
        let all = !self.has_selection();
        let mut chosen =
            self.selected.iter().zip(&self.profile.settings.keys).filter(|(on, _)| **on || all).map(|(_, k)| k.switch);
        let first = chosen.next()?;
        chosen.all(|s| s == first).then_some(first)
    }

    fn switch_name(&self) -> String {
        let first = self.profile.settings.keys[0].switch;
        if self.profile.settings.keys.iter().any(|k| k.switch != first) {
            return "Diferente entre as teclas".into();
        }
        let switch = &SWITCHES[first as usize];
        format!("{} {}", switch.brand, switch.name)
    }

    fn switches(&self, cx: &mut Context<Self>) -> Div {
        if self.is_akko() {
            return row()
                .child(
                    card()
                        .child(card_title("Switch instalado", None, None))
                        .child(paragraph("O firmware original não tem perfil para os Lekker Tikken."))
                        .child(fact("Curso real do Lekker Tikken", "4,00 mm"))
                        .child(fact("Curso na escala do teclado", format!("{} mm", mm(self.travel()))))
                        .child(div().flex_1())
                        .child(notice(
                            "Os milímetros mostrados seguem a escala do teclado, e não o curso real do switch.",
                        )),
                )
                .child(self.calibration_card(cx));
        }
        let (common, enabled) = (self.common_switch(), self.can_edit());
        let tiles = SWITCHES.iter().enumerate().map(|(i, s)| {
            let chosen = common == Some(i as u8);
            div()
                .id(("switch", i))
                .debug_selector(|| format!("switch-{i}"))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .w(px(104.))
                .h(px(78.))
                .rounded(px(8.))
                .border_1()
                .border_color(if chosen { t::accent() } else { t::overlay() })
                .child(text(s.brand, 11.).text_color(t::text_muted()))
                .child(text(s.name, 13.).font_weight(t::SEMIBOLD).text_color(t::text_strong()).whitespace_nowrap())
                .child(text(format!("{} mm", mm(s.travel)), 12.))
                .when(!enabled, |el| el.opacity(0.4))
                .when(enabled, |el| {
                    el.cursor_pointer().hover(|s| s.bg(t::overlay_weak())).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.choose_switch(i as u8);
                            cx.notify();
                        },
                    ))
                })
        });
        let estimated = common.is_none_or(|s| !SWITCHES[s as usize].measured);
        row()
            .child(
                card()
                    .child(card_title("Switch instalado", None, None))
                    .child(paragraph("Define a curva usada para converter a leitura em milímetros."))
                    .child(div().flex().flex_wrap().gap(px(8.)).children(tiles))
                    .child(div().flex_1())
                    .when(estimated, |el| {
                        el.child(notice("Lekker Tikken: escala estimada. A curva ainda não foi medida nesta placa."))
                    }),
            )
            .child(self.calibration_card(cx))
    }

    fn calibration_card(&self, cx: &mut Context<Self>) -> Div {
        type Action = fn(&mut Studio, &mut Context<Studio>);
        let act = |id: &'static str, caption, tone, enabled, action: Action, cx: &mut Context<Self>| {
            button(id, caption, tone, enabled).when(enabled, |el| {
                el.on_click(cx.listener(move |this, _, _, cx| {
                    action(this, cx);
                    cx.notify();
                }))
            })
        };
        let demo = self.is_demo();
        let ready = self.can_switch();
        let ask: Action = |this, _| this.calibration = Calibration::Confirm;
        let start: Action = |this, cx| this.start_calibration(cx);
        let leave: Action = |this, _| this.calibration = Calibration::Idle;
        let finish: Action = |this, _| this.finish_calibration();
        let cancel: Action = |this, _| this.cancel_calibration();
        let own = self.is_own();
        let needed = self.presses_needed();
        // O firmware próprio deixa cancelar, então não precisa de aviso.
        let begin = if demo || own { start } else { ask };
        let actions = || div().flex().gap(px(8.));
        let body = card().child(card_title("Calibração guiada", None, None));
        match &self.calibration {
            Calibration::Idle => body
                .child(paragraph("Mede cada tecla solta e no fundo, para que os valores correspondam ao seu teclado."))
                .when(!own, |el| {
                    el.child(step(1, "Teclado solto por 2 segundos"))
                        .child(step(2, "Apertar cada tecla até o fundo, sem forçar"))
                        .child(step(3, "Concluir para salvar"))
                })
                .when(own, |el| {
                    el.child(step(1, "Apertar cada tecla uma vez até o fundo, como você usa"))
                        .child(step(2, "Segurar um instante no fundo, até ficar verde ao soltar"))
                        .child(step(3, "Concluir para salvar, ou cancelar para manter a atual"))
                })
                .child(div().flex_1())
                .child(actions().child(act(
                    "iniciar",
                    if demo { "Simular calibração" } else { "Calibrar" },
                    Tone::Primary,
                    ready,
                    begin,
                    cx,
                ))),
            Calibration::Confirm => body
                .child(heading("Isto substitui a calibração atual", 20.).mt(px(8.)).text_color(t::accent()))
                .child(paragraph(
                    "Não dá para desfazer: o teclado não aceita a calibração antiga de volta. \
                     Os ajustes e os mapas de teclas não mudam.",
                ))
                .child(paragraph("Solte todas as teclas antes de começar. Durante a calibração o teclado não digita."))
                .child(div().flex_1())
                .child(
                    actions()
                        .child(act("comecar", "Substituir e calibrar", Tone::Primary, ready, start, cx))
                        .child(act("desistir", "Cancelar", Tone::Secondary, true, leave, cx).h(px(40.))),
                ),
            Calibration::Rest => body
                .child(heading("Não encoste no teclado", 20.).mt(px(16.)).text_color(t::accent()))
                .child(paragraph("Medindo a posição de repouso das teclas.")),
            Calibration::Bottom(done) => {
                let count = done.iter().filter(|d| **d >= needed).count();
                body.child(heading("Aperte cada tecla até o fundo", 20.).mt(px(16.)).text_color(t::accent()))
                    .child(paragraph(if own {
                        "Um aperto por tecla, segurando um instante no fundo. Ela fica verde ao soltar. Se não ficar, \
                         o aperto foi raso: repita. As que não ficarem verdes mantêm o fundo antigo."
                    } else if demo {
                        "As teclas medidas ficam verdes. Na demonstração, clique ou arraste no desenho."
                    } else {
                        "Desça devagar até encostar no fundo, sem bater nem forçar: vale o ponto mais fundo. \
                         O verde só diz que a tecla foi medida. As que você não apertar mantêm o fundo antigo."
                    }))
                    .child(label(format!("{count} DE {COUNT} TECLAS")))
                    .child(
                        div().mt(px(10.)).h(px(8.)).w_full().rounded_full().bg(t::sunken()).child(
                            div().h_full().rounded_full().bg(t::success()).w(relative(count as f32 / COUNT as f32)),
                        ),
                    )
                    .child(div().flex_1())
                    .child(
                        actions()
                            .child(act("concluir", "Concluir", Tone::Primary, true, finish, cx))
                            .when(!self.is_akko(), |el| {
                                el.child(act("cancelar", "Cancelar", Tone::Secondary, true, cancel, cx).h(px(40.)))
                            }),
                    )
            }
            Calibration::Done(count) => body
                .child(
                    heading(if demo { "Simulação concluída" } else { "Calibração salva" }, 20.)
                        .mt(px(16.))
                        .text_color(t::success()),
                )
                .child(text(
                    if demo {
                        "Nada foi gravado.".to_string()
                    } else {
                        let rest = if own { "" } else { " O repouso foi medido em todas." };
                        format!("{count} de {COUNT} teclas com fundo novo.{rest}")
                    },
                    14.,
                ))
                .child(div().flex_1())
                .child(actions().child(act("repetir", "Repetir", Tone::Secondary, ready, begin, cx))),
        }
    }

    // Controles compartilhados

    /// Cartão que depende de haver teclas selecionadas. Sem elas, só o conteúdo
    /// fica apagado.
    fn selectable(&self, content: Div) -> Div {
        card().child(content.flex_1().when(!self.has_selection(), |el| el.opacity(0.5)))
    }

    fn selection_editable(&self) -> bool {
        self.has_selection() && self.can_edit()
    }

    fn count_label(&self) -> String {
        match self.selection().count() {
            0 => "nenhuma tecla".into(),
            1 => "1 tecla".into(),
            n => format!("{n} teclas"),
        }
    }

    fn actuation_control(&self, enabled: bool, cx: &mut Context<Self>) -> Div {
        let travel = self.travel() as f32;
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
        let (on, enabled) = (self.rapid_on(), self.selection_editable());
        toggle("rapid", on, enabled, !self.has_selection()).when(enabled, |el| {
            el.on_click(cx.listener(move |this, _, _, cx| {
                this.change_selected(|k| k.set_rapid_trigger(!on));
                cx.notify();
            }))
        })
    }

    fn sensitivity(&self, cx: &mut Context<Self>) -> Div {
        let on = self.rapid_on() && self.can_edit();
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
                    .child(toggle("separar", split, on, !self.rapid_on()).when(on, |el| {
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
