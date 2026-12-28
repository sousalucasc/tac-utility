//! Conteúdo de cada tela, abaixo do teclado.

use gpui::{div, prelude::*, px, relative, ClickEvent, Context, Div, Stateful};
use model::{KeySettings, KEYS, SWITCHES};

use device::Firmware;

use crate::{
    drawing::switch_side,
    icons::Icon,
    lang::{self, name, tr, trf, Lang},
    motion::Moving,
    studio::{explain, version, Calibration, Field, Keyboard, Page, Studio, COUNT},
    theme as t,
    widgets::{button, card, card_title, fact, heading, label, mm, notice, text, Tone},
};

const ACTUATION_HELP: &str = "Distância que a tecla precisa descer para ser acionada.";
const RAPID_HELP: &str =
    "A tecla solta e volta a acionar conforme muda de direção, sem esperar passar por um ponto fixo.";
const CONTINUOUS_HELP: &str =
    "Ligado, o Rapid Trigger só termina quando a tecla é solta por completo. Desligado, termina no ponto de atuação.";
const SPLIT_HELP: &str = "Usa uma sensibilidade para apertar e outra para soltar.";
const EXPERIMENTAL_HELP: &str =
    "Ainda em teste. Ao desligar, as teclas deste perfil que usam o Direct Trigger voltam ao Rapid Trigger.";
const DIRECT_HELP: &str =
    "Reage à velocidade do dedo e mede o ruído de cada tecla. A sensibilidade pode descer até 0,05 mm.";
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
            Page::Calibration => row().child(self.calibration_card(cx)).child(self.calibration_help(cx)),
            Page::General => self.general(cx),
            Page::Profiles => self.profiles(cx),
            Page::Remap => self.remap_screen(cx),
            Page::Firmware => self.firmware(cx),
            Page::Rgb => self.light_screen(cx),
            page => planned(page),
        }
    }

    fn quick(&self, cx: &mut Context<Self>) -> Div {
        let enabled = self.selection_editable();
        row()
            .child(
                self.selectable(
                    column()
                        .child(card_title(tr("Ponto de Atuação"), Some(tr(ACTUATION_HELP)), None))
                        .child(paragraph(tr("Define a que profundidade as teclas selecionadas são acionadas.")))
                        .child(self.actuation_control(enabled, cx)),
                ),
            )
            .child(self.deadzones(cx))
            .child(
                self.selectable(
                    column()
                        .child(card_title("Rapid Trigger", Some(tr(RAPID_HELP)), Some(self.rapid_toggle(cx))))
                        .child(
                            option(tr("RT Contínuo"), tr(CONTINUOUS_HELP), self.continuous_switch(cx))
                                .mt(px(4.))
                                .mb(px(12.)),
                        )
                        .child(self.sensitivity(cx)),
                ),
            )
    }

    fn actuation(&self, cx: &mut Context<Self>) -> Div {
        let enabled = self.selection_editable();
        row()
            .child(
                self.selectable(
                    column()
                        .child(card_title(tr("Definir o ponto de atuação"), Some(tr(ACTUATION_HELP)), None))
                        .child(paragraph(tr("Profundidade exata em que a tecla passa a contar como apertada.")))
                        .child(label(tr("MUDANDO O PONTO DE ATUAÇÃO DE")))
                        .child(label(self.count_label()).text_color(t::accent()).mb(px(16.)))
                        .child(self.actuation_control(enabled, cx)),
                ),
            )
            .child(self.deadzones(cx))
            .child(match self.keyboard_data() {
                Some(keyboard) => self.live(keyboard),
                None => self.simulation(cx),
            })
    }

    fn deadzones(&self, cx: &mut Context<Self>) -> Div {
        let enabled = self.selection_editable();
        let line = |name: &'static str, field: Field, cx: &mut Context<Self>| {
            div().flex().flex_col().gap(px(6.)).mb(px(14.)).child(label(name)).child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .child(self.slider(field, 60., enabled, cx))
                    .child(self.number(field, enabled, cx)),
            )
        };
        self.selectable(
            column()
                .child(card_title("Deadzones", Some(tr(DEADZONE_HELP)), None))
                .child(paragraph(tr("Evita acionar sem querer no topo e soltar sem querer no fundo.")))
                .child(line(tr("NO TOPO"), Field::TopDeadzone, cx))
                .child(line(tr("NO FUNDO"), Field::BottomDeadzone, cx))
                .child(div().flex_1())
                .child(notice(self.deadzone_warning())),
        )
    }

    /// O firmware original troca a deadzone do fundo em apertos rápidos. Ver
    /// `tac75-specs/04-deadzone-e-calibracao.md`.
    fn deadzone_warning(&self) -> String {
        match self.keyboard_data().map(|k| &k.snapshot.firmware) {
            Some(Firmware::Akko(akko)) => {
                let fixed = mm(100 + 50 * akko.options.rt_stability as u16);
                let when = if akko.options.anti_mistouch { tr("Em todo aperto") } else { tr("Em aperto rápido") };
                trf("{}, este firmware usa {} mm no lugar da deadzone do fundo.", &[&when, &fixed])
            }
            Some(Firmware::Own { .. }) => {
                tr("A deadzone do fundo é a folga: dentro dela a tecla marca o curso inteiro e não solta.").into()
            }
            None => tr("No firmware original, a do fundo só vale em apertos lentos.").into(),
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
        let body = card().child(card_title(tr("Profundidade ao vivo"), None, None));
        if let Some(problem) = keyboard.lost {
            return body.child(paragraph(explain(problem)));
        }
        let Some((index, deepest)) = keyboard.last else {
            return body.child(paragraph(tr("Aperte uma tecla no teclado para ver até onde ela desce.")));
        };
        let depth = keyboard.depths[index];
        let shown = self.motion.follow(Moving::Live, depth as f32).round() as u16;
        let steps = match self.is_own() {
            true => tr("Dentro da folga do fundo, a tecla marca o curso inteiro."),
            false => tr("O teclado envia a profundidade em passos de cerca de 0,10 mm."),
        };
        body.child(paragraph(steps)).child(
            div()
                .flex()
                .items_center()
                .gap(px(20.))
                .child(self.depth_bar(self.profile.settings.keys[index], shown, depth > 0, HEIGHT))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            label(trf("TECLA {}", &[&name(KEYS[index].label).to_uppercase()])).text_color(t::accent()),
                        )
                        .child(heading(format!("{} mm", mm(shown)), 24.))
                        .child(text(trf("Ponto mais fundo: {} mm", &[&mm(deepest)]), 13.))
                        .child(text(tr("Amarelo: atuação"), 12.).mt(px(12.)).text_color(t::text_muted()))
                        .child(text(tr("Vermelho: deadzones"), 12.).text_color(t::text_muted())),
                ),
        )
    }

    fn general(&self, cx: &mut Context<Self>) -> Div {
        let Some(Keyboard { snapshot, lost, backup, .. }) = self.keyboard_data() else {
            let reason = self.problem.map_or(tr("Procurando o teclado."), explain);
            return row()
                .child(card().child(card_title(tr("Teclado"), None, None)).child(paragraph(reason)))
                .child(self.app_options(cx));
        };

        let same = |b: &device::Backup| b.settings.same_as(&self.profile.settings);
        let restorable = self.can_edit() && backup.as_ref().is_some_and(|b| !same(b));
        let copy = match backup {
            // Só a data: o nome inteiro, "perfil1-2026-12-24-…", não cabe.
            Some(b) => {
                let name = b.path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                name.split_once('-').map_or(name.clone(), |(_, date)| date.to_string())
            }
            None => tr("Ainda não feita").into(),
        };
        let restore = button("restaurar", tr("Voltar aos ajustes da cópia"), Tone::Secondary, restorable);
        let restore = restore.when(restorable, |el| {
            el.on_click(cx.listener(|this, _, _, cx| {
                this.restore_backup();
                cx.notify();
            }))
        });
        let on_off = |on| if on { tr("Ligado") } else { tr("Desligado") };
        let rapid = snapshot.settings.keys.iter().filter(|k| k.rapid_trigger).count();
        row()
            .child(
                card()
                    .child(card_title(tr("Teclado"), None, None))
                    .child(fact(tr("Modelo"), "Akko TAC75 HE"))
                    .child(fact(
                        "Firmware",
                        format!(
                            "{} {}",
                            if snapshot.is_own() { tr("Próprio") } else { "Akko" },
                            version(snapshot.version)
                        ),
                    ))
                    .child(fact(tr("Conexão"), if lost.is_some() { tr("Desconectado") } else { tr("Cabo USB") }))
                    .child(fact(tr("Taxa de atualização"), format!("{} Hz", snapshot.polling_hz)))
                    .child(fact(tr("Perfil ativo"), self.profile_name(self.active_profile())))
                    .child(fact(tr("Cópia dos ajustes"), copy))
                    .child(div().flex_1())
                    .child(div().flex().child(restore)),
            )
            .child(
                card()
                    .child(card_title(tr("Comportamento"), None, None))
                    .child(fact(tr("Teclas com Rapid Trigger"), trf("{} de {}", &[&rapid, &COUNT])))
                    .map(|el| match &snapshot.firmware {
                        Firmware::Akko(akko) => {
                            let switch = match akko.switch {
                                Some(0) => tr("Gateron (genérico)").to_string(),
                                Some(code) => trf("Código {}", &[&code]),
                                None => tr("Diferente entre as teclas").into(),
                            };
                            el.child(fact(tr("Switch configurado"), switch))
                                .child(fact(tr("Antitoque acidental"), on_off(akko.options.anti_mistouch)))
                                .child(fact(
                                    tr("Estabilidade do RT"),
                                    trf("{} de {}", &[&akko.options.rt_stability, &5]),
                                ))
                        }
                        Firmware::Own { .. } => {
                            let continuous =
                                snapshot.settings.keys.iter().filter(|k| k.rapid_trigger && k.continuous).count();
                            el.child(fact(tr("RT Contínuo"), trf("{} de {}", &[&continuous, &COUNT])))
                                .child(fact("Switch", self.switch_name()))
                        }
                    })
                    .child(div().flex_1())
                    .child(notice(self.deadzone_warning())),
            )
            .child(self.app_options(cx))
    }

    fn simulation(&self, cx: &mut Context<Self>) -> Div {
        const HEIGHT: f32 = 190.;
        let pressed = self.engine.is_pressed();
        let (state, color) = if pressed { (tr("ACIONADA"), t::success()) } else { (tr("SOLTA"), t::text_muted()) };
        card()
            .child(card_title(tr("Feedback Visual"), None, None))
            .child(paragraph(tr("Arraste o controle para descer a tecla e ver quando ela aciona e solta.")))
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
                            .child(text(tr("Amarelo: atuação"), 12.).mt(px(12.)).text_color(t::text_muted()))
                            .child(text(tr("Vermelho: deadzones"), 12.).text_color(t::text_muted())),
                    ),
            )
    }

    fn rapid(&self, cx: &mut Context<Self>) -> Div {
        let active = self.profile.settings.keys.iter().filter(|k| k.rapid_trigger).count();
        let on = self.rapid_on();
        row()
            .child(self.selectable(
                column()
                    .child(card_title(tr("Ativar o Rapid Trigger"), None, Some(self.rapid_toggle(cx))))
                    .child(paragraph(tr("A tecla solta assim que você começa a levantar o dedo e aciona de novo assim que volta a descer. Começa depois do ponto de atuação.")))
                    .child(
                        div()
                            .flex()
                            .gap(px(4.))
                            .child(label(tr("ATIVO EM")))
                            .child(label(active.to_string()).text_color(t::accent()))
                            .child(label(if active == 1 { tr("TECLA") } else { tr("TECLAS") })),
                    ),
            ))
            .child(self.selectable(
                column()
                    .child(card_title(tr("Sensibilidade"), Some(tr("Quanto menor a distância, mais cedo a tecla reage.")), None))
                    .child(self.sensitivity(cx)),
            ))
            .child(if self.shows_direct() {
                let half = |card: Div| card.h(px(172.)).flex_none();
                column()
                    .flex_1()
                    .gap(px(16.))
                    .child(half(self.continuous(on, cx)))
                    .child(half(self.direct_trigger(on, cx)))
            } else {
                self.continuous(on, cx)
            })
    }

    /// Cartão com um interruptor que só vale com o Rapid Trigger ligado.
    fn rapid_option(&self, on: bool, title: Div, about: &'static str) -> Div {
        self.selectable(
            column()
                .when(!on && self.has_selection(), |el| el.opacity(0.5))
                .child(title)
                .child(paragraph(about).mb(px(0.))),
        )
    }

    fn continuous_switch(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let live = self.rapid_on() && !self.is_akko() && self.can_edit();
        let continuous = self.common(|k| k.continuous) == Some(true);
        self.switch("continuo", continuous, live, !live).debug_selector(|| "continuo".into()).when(live, |el| {
            el.on_click(cx.listener(move |this, _, _, cx| {
                this.change_selected(|k| k.continuous = !continuous);
                cx.notify();
            }))
        })
    }

    fn continuous(&self, on: bool, cx: &mut Context<Self>) -> Div {
        let about = if self.is_akko() {
            tr("O firmware original não tem esta opção. Ela chega com o firmware novo.")
        } else {
            tr(CONTINUOUS_HELP)
        };
        self.rapid_option(on, card_title(tr("RT Contínuo"), None, Some(self.continuous_switch(cx))), about)
    }

    fn direct_trigger(&self, on: bool, cx: &mut Context<Self>) -> Div {
        let live = on && self.has_direct() && self.can_edit();
        let direct = self.common(|k| k.direct) == Some(true);
        let switch = self.switch("direct", direct, live, !live).debug_selector(|| "direct".into()).when(live, |el| {
            el.on_click(cx.listener(move |this, _, _, cx| {
                this.change_selected(|k| k.direct = !direct);
                cx.notify();
            }))
        });
        let about = if self.is_akko() {
            tr("O firmware original não tem esta opção. Ela chega com o firmware novo.")
        } else if !self.has_direct() {
            tr("Precisa do firmware 1.06. Atualize na tela Firmware.")
        } else {
            tr("Sem folga, como um pedal direct drive: acompanha a velocidade do dedo e conta toques mais curtos.")
        };
        self.rapid_option(on, card_title("Direct Trigger", Some(tr(DIRECT_HELP)), Some(switch)), about)
    }

    fn switch_name(&self) -> String {
        let first = self.profile.settings.keys[0].switch;
        if self.profile.settings.keys.iter().any(|k| k.switch != first) {
            return tr("Diferente entre as teclas").into();
        }
        let switch = &SWITCHES[first as usize];
        format!("{} {}", name(switch.brand), name(switch.name))
    }

    fn auto_calibration_part(&self, cx: &mut Context<Self>) -> Div {
        let on = self.auto_calibration() == Some(true);
        let live = self.auto_calibration().is_some() && self.can_edit();
        let switch = self.switch("auto", on, live, !live).debug_selector(|| "auto".into()).when(live, |el| {
            el.on_click(cx.listener(move |this, _, _, cx| {
                this.set_auto_calibration(!on);
                cx.notify();
            }))
        });
        let about = if self.auto_calibration().is_none() {
            tr("Precisa do firmware 1.20. Atualize na tela Firmware.")
        } else {
            tr("O teclado aprende o fundo de cada tecla com os seus apertos completos, e só muda com ela solta.")
        };
        div().flex().flex_col().child(card_title(tr("Auto calibração"), None, Some(switch))).child(paragraph(about))
    }

    fn calibration_help(&self, cx: &mut Context<Self>) -> Div {
        let body = card().child(card_title(tr("Quando calibrar"), None, None));
        let spaced = self.profile.settings.keys.iter().filter(|k| k.spacer > 0).count();
        body.child(paragraph(tr(
            "Depois de trocar um switch, pôr ou tirar um espaçador, ou se o fundo não marcar o curso inteiro.",
        )))
        .child(fact("Switch", self.switch_name()))
        .child(fact(tr("Teclas com espaçador"), spaced.to_string()))
        .when(!self.is_akko(), |el| el.child(self.auto_calibration_part(cx).mt(px(20.))))
        .child(div().flex_1())
        .when(self.is_akko(), |el| {
            el.child(notice(trf(
                "Este firmware usa a escala dele, de {} mm, e não o curso real do switch.",
                &[&mm(self.travel())],
            )))
        })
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
        let body = card().child(card_title(tr("Calibração guiada"), None, None));
        match &self.calibration {
            Calibration::Idle => body
                .child(paragraph(tr(
                    "Mede cada tecla solta e no fundo, para que os valores correspondam ao seu teclado.",
                )))
                .when(!own, |el| {
                    el.child(step(1, tr("Teclado solto por 2 segundos")))
                        .child(step(2, tr("Apertar cada tecla até o fundo, sem forçar")))
                        .child(step(3, tr("Concluir para salvar")))
                })
                .when(own, |el| {
                    el.child(step(1, tr("Apertar cada tecla uma vez até o fundo, como você usa")))
                        .child(step(2, tr("Segurar um instante no fundo, até ficar verde ao soltar")))
                        .child(step(3, tr("Concluir para salvar, ou cancelar para manter a atual")))
                })
                .child(div().flex_1())
                .child(actions().child(act(
                    "iniciar",
                    if demo { tr("Simular calibração") } else { tr("Calibrar") },
                    Tone::Primary,
                    ready,
                    begin,
                    cx,
                ))),
            Calibration::Confirm => body
                .child(heading(tr("Isto substitui a calibração atual"), 20.).mt(px(8.)).text_color(t::accent()))
                .child(paragraph(tr("Não dá para desfazer: o teclado não aceita a calibração antiga de volta. \
                     Os ajustes e os mapas de teclas não mudam.")))
                .child(paragraph(tr(
                    "Solte todas as teclas antes de começar. Durante a calibração o teclado não digita.",
                )))
                .child(div().flex_1())
                .child(
                    actions()
                        .child(act("comecar", tr("Substituir e calibrar"), Tone::Primary, ready, start, cx))
                        .child(act("desistir", tr("Cancelar"), Tone::Secondary, true, leave, cx).h(px(40.))),
                ),
            Calibration::Rest => body
                .child(heading(tr("Não encoste no teclado"), 20.).mt(px(16.)).text_color(t::accent()))
                .child(paragraph(tr("Medindo a posição de repouso das teclas."))),
            Calibration::Bottom(done) => {
                let count = done.iter().filter(|d| **d >= needed).count();
                body.child(heading(tr("Aperte cada tecla até o fundo"), 20.).mt(px(16.)).text_color(t::accent()))
                    .child(paragraph(if own {
                        tr("Um aperto por tecla, segurando um instante no fundo. Ela fica verde ao soltar. Se não ficar, \
                         o aperto foi raso: repita. As que não ficarem verdes mantêm o fundo antigo.")
                    } else if demo {
                        tr("As teclas medidas ficam verdes. Na demonstração, clique ou arraste no desenho.")
                    } else {
                        tr("Desça devagar até encostar no fundo, sem bater nem forçar: vale o ponto mais fundo. \
                         O verde só diz que a tecla foi medida. As que você não apertar mantêm o fundo antigo.")
                    }))
                    .child(label(trf("{} DE {} TECLAS", &[&count, &COUNT])))
                    .child(
                        div().mt(px(10.)).h(px(8.)).w_full().rounded_full().bg(t::sunken()).child(
                            div().h_full().rounded_full().bg(t::success()).w(relative(count as f32 / COUNT as f32)),
                        ),
                    )
                    .child(div().flex_1())
                    .child(
                        actions()
                            .child(act("concluir", tr("Concluir"), Tone::Primary, true, finish, cx))
                            .when(!self.is_akko(), |el| {
                                el.child(act("cancelar", tr("Cancelar"), Tone::Secondary, true, cancel, cx).h(px(40.)))
                            }),
                    )
            }
            Calibration::Done(count) => body
                .child(
                    heading(if demo { tr("Simulação concluída") } else { tr("Calibração salva") }, 20.)
                        .mt(px(16.))
                        .text_color(t::success()),
                )
                .child(text(
                    if demo {
                        tr("Nada foi gravado.").to_string()
                    } else {
                        let rest = if own { "" } else { tr(" O repouso foi medido em todas.") };
                        trf("{} de {} teclas com fundo novo.{}", &[&count, &COUNT, &rest])
                    },
                    14.,
                ))
                .child(div().flex_1())
                .child(actions().child(act("repetir", tr("Repetir"), Tone::Secondary, ready, begin, cx))),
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
            0 => tr("nenhuma tecla").into(),
            1 => tr("1 tecla").into(),
            n => trf("{} teclas", &[&n]),
        }
    }

    fn actuation_control(&self, enabled: bool, cx: &mut Context<Self>) -> Div {
        const HEIGHT: f32 = 92.;
        let (key, depth) = self.feedback();
        let travel = key.travel() as f32;
        let share = |um: f32| (um / travel).clamp(0., 1.);
        let shown = self.motion.follow(Moving::Depth, depth as f32);
        let deep = share(shown);
        let active = depth > 0 && depth >= key.actuation;
        let zone = |field: Field, um: u16| {
            let shown = self.motion.follow(Moving::Zone(field), um as f32);
            div().absolute().left_0().w_full().h(relative(share(shown))).bg(t::danger().opacity(0.7))
        };
        let bar = div()
            .relative()
            .flex_none()
            .w(px(82.))
            .h(px(HEIGHT))
            .child(
                div()
                    .absolute()
                    .left(px(-1.))
                    .top(px(HEIGHT * share(key.actuation as f32) - 6.))
                    .child(Icon::Right.view(12.).text_color(t::accent())),
            )
            .child(
                div()
                    .absolute()
                    .left(px(13.))
                    .w(px(13.))
                    .h_full()
                    .rounded(px(5.))
                    .border_1()
                    .border_color(t::overlay_strong())
                    .bg(t::sunken())
                    .overflow_hidden()
                    .child(div().w_full().h(relative(deep)).bg(if active { t::accent() } else { t::text_muted() }))
                    .child(zone(Field::TopDeadzone, key.top_deadzone).top_0())
                    .child(zone(Field::BottomDeadzone, key.bottom_deadzone).bottom_0()),
            )
            .child(
                div()
                    .absolute()
                    .left(px(27.))
                    .top(px(HEIGHT * deep - 8.))
                    .flex()
                    .items_center()
                    .child(Icon::Pointer.view(9.).text_color(t::text_muted()))
                    .child(
                        text(format!("{}mm", mm(shown.round() as u16)), 11.)
                            .whitespace_nowrap()
                            .font_weight(t::SEMIBOLD),
                    ),
            );
        let hint = if self.is_demo() {
            tr("Conecte o teclado para testar o ponto de atuação.")
        } else {
            tr("Pressione uma tecla para testar o ponto de atuação.")
        };
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(switch_side(deep))
                    .child(bar)
                    .child(self.slider(Field::Actuation, HEIGHT, enabled, cx))
                    .child(self.number(Field::Actuation, enabled, cx)),
            )
            .child(text(tr("FEEDBACK VISUAL"), 13.).mt(px(18.)).font_weight(t::BOLD))
            .child(text(hint, 13.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(14.))
                    .mt(px(10.))
                    .child(legend(t::accent(), tr("Atuação")))
                    .child(legend(t::danger(), "Deadzones")),
            )
    }

    fn rapid_on(&self) -> bool {
        self.has_selection() && self.common(|k| k.rapid_trigger) == Some(true)
    }

    fn rapid_toggle(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let (on, enabled) = (self.rapid_on(), self.selection_editable());
        self.switch("rapid", on, enabled, !self.has_selection()).when(enabled, |el| {
            el.on_click(cx.listener(move |this, _, _, cx| {
                this.change_selected(|k| k.set_rapid_trigger(!on));
                cx.notify();
            }))
        })
    }

    fn sensitivity(&self, cx: &mut Context<Self>) -> Div {
        let on = self.rapid_on() && self.can_edit();
        let split = self.common(|k| k.split) == Some(true);
        let line = |name: &'static str, field: Field, scale: bool, cx: &mut Context<Self>| {
            let tag = |name| text(name, 11.).px(px(5.)).rounded(px(4.)).bg(t::overlay()).font_weight(t::BOLD);
            let track = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(div().flex().items_center().h(px(32.)).child(self.slider(field, 60., on, cx)));
            div().flex().flex_col().gap(px(6.)).mt(px(10.)).child(label(name)).child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(16.))
                    .child(track.when(scale, |el| {
                        el.child(div().flex().justify_between().child(tag(tr("ALTA"))).child(tag(tr("BAIXA"))))
                    }))
                    .child(self.number(field, on, cx)),
            )
        };
        let separate = self.switch("separar", split, on, !self.rapid_on()).when(on, |el| {
            el.on_click(cx.listener(move |this, _, _, cx| {
                this.change_selected(|k| k.split = !split);
                cx.notify();
            }))
        });
        div().flex().flex_col().child(option(tr("Separar apertar e soltar"), tr(SPLIT_HELP), separate)).map(|el| {
            if split {
                el.child(line(tr("APERTAR"), Field::Press, false, cx)).child(line(
                    tr("SOLTAR"),
                    Field::Release,
                    true,
                    cx,
                ))
            } else {
                el.child(line(tr("SENSIBILIDADE"), Field::Press, true, cx))
            }
        })
    }
}

/// Uma cor do visualizador e o que ela mostra.
fn legend(color: gpui::Hsla, name: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(div().size(px(8.)).rounded(px(2.)).bg(color))
        .child(text(name, 12.).text_color(t::text_muted()))
}

/// Linha com nome, ajuda e interruptor.
fn option(name: &'static str, help: &'static str, switch: Stateful<Div>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .items_center()
                .min_w_0()
                .gap(px(6.))
                .child(text(name, 14.).font_weight(t::SEMIBOLD).min_w_0())
                .child(crate::widgets::help_icon(name, help).flex_none()),
        )
        .child(switch)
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

impl Studio {
    /// O que vale para o app, e não para o teclado.
    fn app_options(&self, cx: &mut Context<Self>) -> Div {
        column()
            .flex_none()
            .w(px(240.))
            .gap(px(16.))
            .child(language_card(cx).h(px(184.)))
            .child(self.experimental_card(cx).h(px(160.)))
    }

    fn experimental_card(&self, cx: &mut Context<Self>) -> Div {
        let on = self.is_experimental();
        let switch = self.switch("experimental", on, true, false).debug_selector(|| "experimental".into()).on_click(
            cx.listener(move |this, _, _, cx| {
                this.set_experimental(!on);
                cx.notify();
            }),
        );
        card()
            .flex_none()
            .child(card_title("Experimental", Some(tr(EXPERIMENTAL_HELP)), None))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb(px(8.))
                    .child(text("Direct Trigger", 14.).font_weight(t::SEMIBOLD))
                    .child(switch),
            )
            .child(text(tr("Aparece na tela Rapid Trigger."), 13.).text_color(t::text_muted()))
    }
}

/// Troca o idioma do app. O título vem nos dois, para quem caiu no errado.
fn language_card(cx: &mut Context<Studio>) -> Div {
    let options = Lang::ALL.map(|lang| {
        let tone = if lang == lang::now() { Tone::Primary } else { Tone::Secondary };
        button(("idioma", lang as usize), lang.name(), tone, true).h(px(40.)).on_click(cx.listener(
            move |_, _: &ClickEvent, _, cx| {
                lang::choose(lang);
                cx.notify();
            },
        ))
    });
    card()
        .flex_none()
        .child(card_title("Language / Idioma", None, None))
        .child(paragraph(tr("Vale só para este app. O teclado não muda.")))
        .child(div().flex().gap(px(8.)).children(options))
}

fn planned(page: Page) -> Div {
    row().child(
        card()
            .items_center()
            .justify_center()
            .child(heading(page.title(), 20.))
            .child(text(tr("Esta tela ainda não está pronta."), 14.).mt(px(8.)).text_color(t::text_muted())),
    )
}
