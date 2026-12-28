//! Interação real com a janela: cliques, arrastes e teclado simulados.

use std::{sync::mpsc::Receiver, time::Duration};

use device::{
    update::{Image, Target, UpdateError},
    Command, Event, LinkError, Problem, Snapshot, Stage, WriteError, Writer,
};
use gpui::{point, px, size, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext};
use model::{Binding, KeySettings, Layer, Light, Rule, Settings, KEYS};

use crate::{
    lang::{self, Lang},
    light::LightPart,
    studio::{Calibration, Field, Page, Studio, COUNT},
};

fn open(cx: &mut TestAppContext) -> (Entity<Studio>, &mut VisualTestContext) {
    let (studio, cx) = cx.add_window_view(Studio::new);
    cx.simulate_resize(size(px(1440.), px(900.)));
    cx.run_until_parked();
    (studio, cx)
}

fn index(label: &str) -> usize {
    KEYS.iter().position(|k| k.label == label).expect("tecla")
}

/// Centro da tecla na janela de 1440 × 900.
fn key(label: &str) -> Point<Pixels> {
    let k = &KEYS[index(label)];
    point(px(570. + 40. * (k.x + k.w / 2.)), px(125. + 40. * (k.y + 0.5)))
}

fn go(studio: &Entity<Studio>, cx: &mut VisualTestContext, page: Page) {
    studio.update(cx, |s, cx| {
        s.page = page;
        cx.notify();
    });
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_click(at, Modifiers::default());
}

/// Ponto do controle deslizante, de 0 a 1.
fn on_track(studio: &Entity<Studio>, cx: &mut VisualTestContext, field: Field, ratio: f32) -> Point<Pixels> {
    let b = studio.read_with(cx, |s, _| s.track(field)).expect("controle na tela");
    if b.size.height > b.size.width {
        point(b.center().x, b.origin.y + b.size.height * ratio)
    } else {
        point(b.origin.x + b.size.width * ratio, b.center().y)
    }
}

fn drag(cx: &mut VisualTestContext, path: &[Point<Pixels>]) {
    cx.simulate_mouse_down(path[0], MouseButton::Left, Modifiers::default());
    for p in &path[1..] {
        cx.simulate_mouse_move(*p, MouseButton::Left, Modifiers::default());
    }
    cx.simulate_mouse_up(path[path.len() - 1], MouseButton::Left, Modifiers::default());
}

#[gpui::test]
fn clicar_e_arrastar_seleciona_teclas(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    click(cx, key("D"));
    studio.read_with(cx, |s, _| {
        assert!(s.selected[index("D")]);
        assert_eq!(s.selection().count(), 1);
    });
    click(cx, key("D"));
    drag(cx, &[key("Q"), key("W"), key("E"), key("R")]);
    // Passar o mouse depois de soltar não pode continuar selecionando.
    cx.simulate_mouse_move(key("T"), None, Modifiers::default());
    studio.read_with(cx, |s, _| {
        let on: Vec<_> = (0..COUNT).filter(|i| s.selected[*i]).map(|i| KEYS[i].label).collect();
        assert_eq!(on, ["Q", "W", "E", "R"]);
    });
}

#[gpui::test]
fn arraste_muda_so_a_selecao_e_desfaz_de_uma_vez(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    go(&studio, cx, Page::Actuation);
    click(cx, key("D"));
    let path = [0.4, 0.3, 0.2, 0.0].map(|r| on_track(&studio, cx, Field::Actuation, r));
    drag(cx, &path);
    studio.read_with(cx, |s, _| {
        assert_eq!(s.profile.settings.keys[index("D")].actuation, 50);
        assert_eq!(s.profile.settings.keys[index("F")].actuation, 1600);
    });
    cx.simulate_keystrokes("ctrl-z");
    studio.read_with(cx, |s, _| assert_eq!(s.profile.settings.keys[index("D")].actuation, 1600));
    cx.simulate_keystrokes("ctrl-y");
    studio.read_with(cx, |s, _| assert_eq!(s.profile.settings.keys[index("D")].actuation, 50));
}

#[gpui::test]
fn soltar_fora_da_janela_encerra_o_arraste(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    go(&studio, cx, Page::Actuation);
    click(cx, key("D"));
    let (a, b) = (on_track(&studio, cx, Field::Actuation, 0.4), on_track(&studio, cx, Field::Actuation, 1.0));
    cx.simulate_mouse_down(a, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(a, None, Modifiers::default());
    let before = studio.read_with(cx, |s, _| s.profile.settings.keys[index("D")].actuation);
    cx.simulate_mouse_move(b, MouseButton::Left, Modifiers::default());
    studio.read_with(cx, |s, _| assert_eq!(s.profile.settings.keys[index("D")].actuation, before));
}

#[gpui::test]
fn sem_selecao_os_controles_nao_respondem(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    go(&studio, cx, Page::Actuation);
    let path = [0.4, 1.0].map(|r| on_track(&studio, cx, Field::Actuation, r));
    drag(cx, &path);
    studio.read_with(cx, |s, _| assert!(s.profile.settings.keys.iter().all(|k| k.actuation == 1600)));
}

#[gpui::test]
fn digitar_um_valor(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    go(&studio, cx, Page::Actuation);
    click(cx, key("D"));
    // O campo fica à direita do controle.
    let field = on_track(&studio, cx, Field::Actuation, 0.5) + point(px(58.), px(0.));
    click(cx, field);
    cx.simulate_keystrokes("0 , 8 x enter");
    studio.read_with(cx, |s, _| assert_eq!(s.profile.settings.keys[index("D")].actuation, 800));
    click(cx, field);
    cx.simulate_keystrokes("9 9 enter");
    studio.read_with(cx, |s, _| {
        assert_eq!(s.profile.settings.keys[index("D")].actuation, 3750, "limitado ao curso, menos a folga do fundo")
    });
    click(cx, field);
    cx.simulate_keystrokes("2 escape");
    studio.read_with(cx, |s, _| assert_eq!(s.profile.settings.keys[index("D")].actuation, 3750));
}

#[gpui::test]
fn simulacao_respeita_a_deadzone_do_fundo(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    go(&studio, cx, Page::Actuation);
    click(cx, key("D"));
    studio.update(cx, |s, _| {
        s.change_selected(|k| {
            k.rapid_trigger = true;
            (k.press, k.bottom_deadzone) = (200, 300);
        })
    });
    let at = [0.0, 1.0, 0.9, 0.86].map(|r| on_track(&studio, cx, Field::Simulation, r));
    cx.simulate_mouse_down(at[0], MouseButton::Left, Modifiers::default());
    let pressed = |p, cx: &mut VisualTestContext| {
        cx.simulate_mouse_move(p, MouseButton::Left, Modifiers::default());
        studio.read_with(cx, |s, _| s.engine.is_pressed())
    };
    assert!(pressed(at[1], cx));
    assert!(pressed(at[2], cx), "3,60 mm ainda segura");
    assert!(!pressed(at[3], cx), "3,44 mm solta");
    cx.simulate_mouse_up(at[3], MouseButton::Left, Modifiers::default());
    studio.read_with(cx, |s, _| assert_eq!(s.depth, 0));
}

#[gpui::test]
fn calibracao_simulada_do_inicio_ao_fim(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    go(&studio, cx, Page::Calibration);
    studio.update(cx, |s, cx| s.start_calibration(cx));
    click(cx, key("D"));
    studio.read_with(cx, |s, _| assert!(matches!(s.calibration, Calibration::Rest)));
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    for k in &KEYS {
        click(cx, key(k.label));
    }
    studio.read_with(cx, |s, _| {
        assert!(matches!(&s.calibration, Calibration::Bottom(done) if done.iter().all(|d| *d == 1)));
        assert!(!s.has_selection());
    });
    studio.update(cx, |s, _| s.finish_calibration());
    studio.read_with(cx, |s, _| assert!(matches!(s.calibration, Calibration::Done(83))));
}

#[gpui::test]
fn trocar_de_switch_ajusta_a_atuacao(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    studio.update(cx, |s, _| {
        s.selected = [true; COUNT];
        s.change_selected(|k| k.actuation = 3750);
        s.choose_switch(1);
        assert!(s.profile.settings.keys.iter().all(|k| k.actuation == 3250));
    });
    cx.simulate_keystrokes("ctrl-z");
    studio.read_with(cx, |s, _| {
        assert!(s.profile.settings.keys.iter().all(|k| k.switch == 0));
        assert!(s.profile.settings.keys.iter().all(|k| k.actuation == 3750));
    });
}

#[gpui::test]
fn botao_da_auto_calibracao(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    go(&studio, cx, Page::Calibration);
    let at = cx.debug_bounds("auto").expect("botão na tela").center();
    click(cx, at);
    studio.read_with(cx, |s, _| assert_eq!(s.auto_calibration(), Some(true)));
    let at = cx.debug_bounds("auto").expect("botão na tela").center();
    click(cx, at);
    studio.read_with(cx, |s, _| assert_eq!(s.auto_calibration(), Some(false)));
}

fn example(keys: model::Keys) -> Box<Snapshot> {
    Box::new(Snapshot::example(Settings { keys, ..Default::default() }))
}

fn snapshot() -> Box<Snapshot> {
    let mut keys = [KeySettings { actuation: 2000, press: 0, release: 0, ..Default::default() }; COUNT];
    keys[index("D")] =
        KeySettings { actuation: 400, rapid_trigger: true, press: 200, release: 200, bottom_deadzone: 300, ..keys[0] };
    example(keys)
}

/// Próximo pedido, que precisa ser de gravação.
fn applied(commands: &Receiver<Command>) -> (u64, model::Keys) {
    let Ok(Command::Apply { id, settings }) = commands.try_recv() else { panic!("devia gravar") };
    (id, settings.keys)
}

/// App com um teclado falso já lido. Devolve os pedidos de gravação.
fn connected(cx: &mut TestAppContext) -> (Entity<Studio>, Receiver<Command>, &mut VisualTestContext) {
    let (studio, cx) = open(cx);
    let (writer, commands) = Writer::channel();
    studio.update(cx, |s, cx| {
        s.follow(writer, futures_util::stream::pending(), cx);
        s.on_event(Event::Connected(snapshot()));
    });
    (studio, commands, cx)
}

#[gpui::test]
fn arrastar_grava_uma_vez_so_ao_soltar(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected(cx);
    go(&studio, cx, Page::Actuation);
    click(cx, key("F"));
    let at = [0.6, 0.5, 0.4, 0.0].map(|r| on_track(&studio, cx, Field::Actuation, r));
    cx.simulate_mouse_down(at[0], MouseButton::Left, Modifiers::default());
    for p in &at[1..] {
        cx.simulate_mouse_move(*p, MouseButton::Left, Modifiers::default());
    }
    assert!(commands.try_recv().is_err(), "nada é gravado durante o arraste");
    cx.simulate_mouse_up(at[3], MouseButton::Left, Modifiers::default());
    let (_, sent) = applied(&commands);
    assert!(commands.try_recv().is_err());
    let changed: Vec<_> = (0..COUNT).filter(|i| sent[*i] != snapshot().settings.keys[*i]).collect();
    assert_eq!(changed, [index("F")]);
    assert_eq!(sent[index("F")].actuation, 100);
    assert_eq!(sent[index("F")].press, 0, "a sensibilidade guardada não muda junto");

    cx.simulate_keystrokes("ctrl-z");
    assert!(applied(&commands).1 == snapshot().settings.keys, "desfazer também vai para o teclado");
}

#[gpui::test]
fn ligar_o_rapid_trigger_usa_uma_sensibilidade_valida(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected(cx);
    studio.update(cx, |s, _| {
        s.selected[index("F")] = true;
        s.change_selected(|k| k.set_rapid_trigger(true));
    });
    let k = applied(&commands).1[index("F")];
    assert_eq!((k.rapid_trigger, k.press, k.release), (true, 400, 400));
}

#[gpui::test]
fn resposta_do_teclado_atualiza_a_situacao(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected(cx);
    let f = index("F");
    let edit = |value: u16, cx: &mut VisualTestContext| {
        studio.update(cx, |s, _| {
            s.selected[f] = true;
            s.change_selected(|k| k.actuation = value);
        });
        applied(&commands)
    };
    let first = edit(1000, cx);
    let second = edit(1200, cx);
    studio.update(cx, |s, _| {
        // A resposta do pedido antigo não pode apagar o novo.
        s.on_event(Event::Applied(first.0, example(first.1)));
        s.on_event(Event::Connected(example(first.1)));
        assert_eq!(s.profile.settings.keys[f].actuation, 1200);
        assert_eq!(s.keyboard_data().unwrap().pending, Some(second.0));
        s.on_event(Event::Applied(second.0, example(second.1)));
        assert_eq!(s.keyboard_data().unwrap().pending, None);
    });
    let third = edit(1500, cx);
    studio.update(cx, |s, _| {
        let error = WriteError::Mismatch { restored: true };
        s.on_event(Event::Rejected(third.0, error, example(second.1)));
        assert_eq!(s.profile.settings.keys[f].actuation, 1200, "mostra o que está no teclado");
        assert_eq!(s.keyboard_data().unwrap().error, Some(error));
    });
}

#[gpui::test]
fn separar_com_valores_iguais_nao_grava_e_nao_se_perde(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected(cx);
    let d = index("D");
    studio.update(cx, |s, _| {
        s.selected[d] = true;
        s.change_selected(|k| k.split = true);
        assert!(commands.try_recv().is_err());
        s.on_event(Event::Connected(snapshot()));
        assert!(s.profile.settings.keys[d].split, "uma releitura igual não desfaz a escolha");
    });
}

#[gpui::test]
fn desconectado_nao_edita_e_mudanca_de_fora_aparece(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected(cx);
    let f = index("F");
    studio.update(cx, |s, _| {
        s.selected[f] = true;
        s.on_event(Event::Disconnected(Problem::Link(LinkError::Lost)));
        s.change_selected(|k| k.actuation = 1000);
        s.undo();
        assert!(s.profile.settings.keys == snapshot().settings.keys);
        let mut outside = snapshot().settings.keys;
        outside[f].actuation = 700;
        s.on_event(Event::Connected(example(outside)));
        assert_eq!(s.profile.settings.keys[f].actuation, 700);
        s.choose_switch(2);
        assert_eq!(s.profile.settings.keys[f].switch, model::GENERIC_SWITCH, "o firmware da Akko não troca a curva");
    });
    assert!(commands.try_recv().is_err());
    for page in [Page::Quick, Page::Rapid, Page::Switches, Page::Calibration, Page::General] {
        go(&studio, cx, page);
    }
}

#[gpui::test]
fn voltar_a_copia_e_uma_edicao_que_se_desfaz(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected(cx);
    let f = index("F");
    let backup = device::Backup { path: "copia.csv".into(), settings: Box::new(snapshot().settings) };
    studio.update(cx, |s, _| {
        s.on_event(Event::Backup(backup));
        s.selected[f] = true;
        s.change_selected(|k| k.actuation = 1000);
        s.restore_backup();
        assert!(s.profile.settings.keys == snapshot().settings.keys);
        s.undo();
        assert_eq!(s.profile.settings.keys[f].actuation, 1000);
    });
    assert_eq!(commands.try_iter().count(), 3);
}

#[gpui::test]
fn profundidade_guarda_o_ponto_mais_fundo_do_aperto(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    let d = index("D");
    studio.update(cx, |s, _| {
        s.on_event(Event::Depth(d, 500));
        assert!(s.keyboard_data().is_none(), "sem teclado lido, o evento é ignorado");
        s.on_event(Event::Connected(snapshot()));
        for depth in [100, 3500, 2000] {
            s.on_event(Event::Depth(d, depth));
        }
        assert_eq!(s.keyboard_data().unwrap().last, Some((d, 3500)));
        s.on_event(Event::Depth(d, 0));
        s.on_event(Event::Depth(d, 700));
        assert_eq!(s.keyboard_data().unwrap().last, Some((d, 700)));
    });
}

#[gpui::test]
fn queda_mantem_os_valores_e_volta_sozinha(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    let lost = Problem::Link(LinkError::Lost);
    studio.update(cx, |s, _| {
        s.on_event(Event::Connected(snapshot()));
        s.on_event(Event::Depth(index("D"), 900));
        s.on_event(Event::Disconnected(lost));
        let k = s.keyboard_data().unwrap();
        assert_eq!((k.lost, k.last), (Some(lost), None));
        assert!(!s.can_edit());
        assert!(s.profile.settings.keys == snapshot().settings.keys);
        s.on_event(Event::Connected(snapshot()));
        assert_eq!(s.keyboard_data().unwrap().lost, None);
    });
}

#[gpui::test]
fn muitos_eventos_viram_poucos_redesenhos(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    let (sender, receiver) = futures_channel::mpsc::unbounded();
    let redraws = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = redraws.clone();
    let _observer = cx.update(|_, cx| cx.observe(&studio, move |_, _| count.set(count.get() + 1)));
    studio.update(cx, |s, cx| s.follow(Writer::channel().0, receiver, cx));
    sender.unbounded_send(Event::Connected(snapshot())).unwrap();
    let d = index("D");
    // 200 eventos em 1 segundo.
    for depth in 1..=200 {
        sender.unbounded_send(Event::Depth(d, depth)).unwrap();
        cx.executor().advance_clock(Duration::from_millis(5));
        cx.run_until_parked();
    }
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    studio.read_with(cx, |s, _| assert_eq!(s.keyboard_data().unwrap().depths[d], 200, "o último valor sempre chega"));
    assert!((5..=70).contains(&redraws.get()), "{} redesenhos", redraws.get());
}

const PRTSC: Binding = Binding([0, 0, 70, 0]);

#[gpui::test]
fn remapear_grava_so_a_camada_escolhida(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected(cx);
    let caps = index("Caps");
    go(&studio, cx, Page::Remap);
    studio.update(cx, |s, _| {
        s.layer = Layer::Fn;
        s.remap(caps, PRTSC);
    });
    let Ok(Command::Apply { settings, .. }) = commands.try_recv() else { panic!("devia gravar") };
    assert_eq!(settings.main, *Layer::Main.defaults());
    assert_eq!(settings.fn_layer[caps], PRTSC);
    studio.update(cx, |s, _| {
        assert!(s.is_remapped(Layer::Fn, caps) && !s.is_remapped(Layer::Main, caps));
        s.reset_layer();
        assert_eq!(s.profile.settings.fn_layer, *Layer::Fn.defaults());
        s.undo();
        assert_eq!(s.profile.settings.fn_layer[caps], PRTSC);
    });
}

#[gpui::test]
fn arrastar_uma_opcao_ate_a_tecla_remapeia(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    go(&studio, cx, Page::Remap);
    let at = |id: &'static str, cx: &mut VisualTestContext| cx.debug_bounds(id).expect("na tela").center();
    let (from, to) = (at("opcao-0", cx), at("tecla-Caps", cx));
    // Clicar na opção sem tecla escolhida não muda nada.
    click(cx, from);
    studio.read_with(cx, |s, _| assert_eq!(s.profile.settings, Settings::default()));
    drag(cx, &[from, point(from.x + px(20.), from.y), to]);
    let first = model::CATALOG[0].1[0].1;
    studio.read_with(cx, |s, _| {
        assert_eq!(s.profile.settings.main[index("Caps")], first);
        assert_eq!(s.remapping, Some(index("Caps")));
    });
    let other = at("tecla-Tab", cx);
    click(cx, other);
    click(cx, from);
    studio.read_with(cx, |s, _| assert_eq!(s.profile.settings.main[index("Tab")], first));
}

#[test]
fn busca_ignora_acentos() {
    lang::choose(Lang::Portuguese);
    let names = |q: &str| -> Vec<String> {
        crate::remap::search(q).into_iter().flat_map(|(_, items)| items).map(Binding::label).collect()
    };
    assert_eq!(names("ESPACO"), ["Espaço"]);
    assert!(names("nada parecido").is_empty());
    assert_eq!(names("").len(), model::CATALOG.iter().map(|(_, items)| items.len()).sum::<usize>());
}

#[gpui::test]
fn perfis_da_demonstracao_guardam_os_seus_ajustes(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    let d = index("D");
    go(&studio, cx, Page::Profiles);
    studio.update(cx, |s, _| {
        s.remap(d, PRTSC);
        s.select_profile(2);
        assert_eq!((s.active_profile(), s.profile.settings.main[d]), (2, Layer::Main.defaults()[d]));
        s.undo();
        assert_eq!(s.profile.settings.main[d], Layer::Main.defaults()[d], "desfazer não atravessa perfis");
        s.select_profile(0);
        assert_eq!(s.profile.settings.main[d], PRTSC);
        s.start_rename(0);
    });
    cx.simulate_keystrokes("backspace backspace enter");
    studio.read_with(cx, |s, _| assert_eq!(s.profile_name(0), "Profile"));
}

#[gpui::test]
fn trocar_de_perfil_trava_a_edicao_ate_a_leitura(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected(cx);
    let f = index("F");
    studio.update(cx, |s, _| {
        s.selected[f] = true;
        s.select_profile(1);
        assert!(matches!(commands.try_recv(), Ok(Command::SelectProfile(p)) if p.get() == 1));
        s.change_selected(|k| k.actuation = 1000);
        s.select_profile(2);
        assert!(commands.try_recv().is_err(), "um pedido por vez");
        let mut second = snapshot();
        second.profile = device::ProfileIndex::new(1).unwrap();
        s.on_event(Event::Connected(second));
        assert_eq!(s.active_profile(), 1);
        assert!(s.can_switch());
    });
}

#[gpui::test]
fn calibracao_no_teclado_pede_confirmacao_e_segue_os_eventos(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected(cx);
    let (d, f) = (index("D"), index("F"));
    // A fonte dos testes é mais larga que a real e empurra o botão para baixo.
    cx.simulate_resize(size(px(1440.), px(1200.)));
    go(&studio, cx, Page::Calibration);
    let button = cx.debug_bounds("iniciar").expect("botão").center();
    click(cx, button);
    assert!(commands.try_recv().is_err(), "o primeiro clique só mostra o aviso");
    let button = cx.debug_bounds("comecar").expect("confirmação").center();
    click(cx, button);
    assert!(matches!(commands.try_recv(), Ok(Command::StartCalibration)));
    studio.update(cx, |s, _| {
        s.on_event(Event::Calibration(Stage::Rest));
        s.on_event(Event::Calibration(Stage::Bottom));
        s.selected[f] = true;
        s.change_selected(|k| k.actuation = 1000);
        s.on_event(Event::Depth(d, 1500));
        s.on_event(Event::Depth(f, 3500));
        s.on_event(Event::Depth(f, 0));
    });
    click(cx, key("G"));
    assert!(commands.try_recv().is_err(), "não grava ajuste no meio");
    studio.update(cx, |s, _| {
        s.finish_calibration();
        assert!(matches!(commands.try_recv(), Ok(Command::FinishCalibration)));
        s.on_event(Event::Calibration(Stage::Done));
        assert!(matches!(s.calibration, Calibration::Done(1)), "o clique no desenho não conta");
    });
}

#[gpui::test]
fn exportar_e_importar_um_perfil(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    let dir = std::env::temp_dir().join(format!("tac75-perfis-{}", std::process::id()));
    studio.update(cx, |s, _| {
        s.remap(0, PRTSC);
        s.export_to(&dir);
        s.undo();
        s.import_from(&dir.join("Profile 1.csv"));
        assert_eq!(s.profile.settings.main[0], PRTSC);
        std::fs::write(dir.join("ruim.csv"), "x").unwrap();
        s.import_from(&dir.join("ruim.csv"));
        assert_eq!(s.profile.settings.main[0], PRTSC, "arquivo ruim não muda nada");
    });
    std::fs::remove_dir_all(dir).unwrap();
}

/// App conectado ao firmware próprio.
fn connected_own(cx: &mut TestAppContext) -> (Entity<Studio>, Receiver<Command>, &mut VisualTestContext) {
    let (studio, commands, cx) = connected(cx);
    studio.update(cx, |s, _| s.on_event(Event::Connected(own())));
    (studio, commands, cx)
}

fn own() -> Box<Snapshot> {
    let keys = [KeySettings { bottom_deadzone: 150, ..Default::default() }; COUNT];
    Box::new(Snapshot::example_own(Settings { keys, ..Default::default() }))
}

#[gpui::test]
fn firmware_proprio_troca_o_switch_da_selecao(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected_own(cx);
    cx.simulate_resize(size(px(1440.), px(1200.)));
    let (d, f) = (index("D"), index("F"));
    go(&studio, cx, Page::Switches);
    click(cx, key("D"));
    studio.update(cx, |s, _| {
        assert!(s.selected[d], "clicar no desenho escolhe a tecla");
        s.change_selected(|k| k.actuation = 3800);
    });
    let _ = commands.try_iter().count();
    let generic = cx.debug_bounds("switch-1").expect("Gateron").center();
    click(cx, generic);
    let (_, keys) = applied(&commands);
    assert_eq!((keys[d].switch, keys[f].switch), (1, 0));
    assert_eq!(keys[d].actuation, 3500 - 150 - 100, "a atuação acompanha o curso menor");
    studio.update(cx, |s, _| {
        assert_eq!((s.travel(), s.travel_of(f)), (3500, 4000));
        s.selected = [false; COUNT];
        s.choose_switch(3);
        assert_eq!(s.profile.settings.keys[f].switch, 0, "sem seleção, nada muda");
    });
}

#[gpui::test]
fn switches_misturados_e_espacador(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected_own(cx);
    let (d, f) = (index("D"), index("F"));
    go(&studio, cx, Page::Switches);
    // Um filtro de marca e uma busca, como o usuário faria.
    click(cx, key("D"));
    let filter = cx.debug_bounds("filtro-marca").expect("filtro").center();
    click(cx, filter);
    let gateron = crate::switches::brands().iter().position(|b| *b == "Gateron").unwrap() + 1;
    let row = cx.debug_bounds(["marca-0", "marca-1", "marca-2"][gateron]).expect("marca").center();
    click(cx, row);
    studio.read_with(cx, |s, _| assert_eq!((s.brand, s.brand_menu), (Some("Gateron"), false)));
    click(cx, filter);
    click(cx, filter);
    studio.read_with(cx, |s, _| assert!(!s.brand_menu, "o segundo clique fecha"));
    let field = cx.debug_bounds("busca").expect("busca").center();
    click(cx, field);
    cx.simulate_input("ultra");
    let ultra = cx.debug_bounds("switch-19").expect("Jade Ultra").center();
    assert!(cx.debug_bounds("switch-0").is_none(), "o resto some da lista");
    click(cx, ultra);
    let (id, keys) = applied(&commands);
    assert_eq!((keys[d].switch, keys[f].switch), (19, 0));
    assert_eq!((keys[d].travel(), keys[f].travel()), (3200, 4000));
    let snapshot = |keys| Box::new(Snapshot::example_own(Settings { keys, ..Default::default() }));
    studio.update(cx, |s, cx| {
        s.on_event(Event::Applied(id, snapshot(keys)));
        cx.notify();
    });
    cx.run_until_parked();

    let spacer = cx.debug_bounds("espacador").expect("espaçador").center();
    click(cx, spacer);
    assert_eq!(applied(&commands).1[d].spacer, 500);
    let path = [0.3, 1., 0.5].map(|r| on_track(&studio, cx, Field::Spacer, r));
    drag(cx, &path);
    let keys = applied(&commands).1;
    assert_eq!((keys[d].spacer, keys[f].spacer), (600, 0));
    assert_eq!(keys[d].actuation, 1600, "passar pelo máximo não deixa marca na atuação");
}

#[gpui::test]
fn firmware_anterior_so_aceita_os_switches_que_conhece(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected_own(cx);
    studio.update(cx, |s, _| {
        s.on_event(Event::Connected(Box::new(Snapshot { version: 0x0103, ..*own() })));
        s.selected[0] = true;
        s.choose_switch(19);
        s.set_spacer(500);
        assert!(s.profile.settings == own().settings);
    });
    assert!(commands.try_recv().is_err());
    go(&studio, cx, Page::Switches);
    studio.update(cx, |s, _| s.choose_switch(5));
    assert_eq!(applied(&commands).1[0].switch, 5);
}

#[test]
fn busca_de_switches() {
    use crate::switches::find;
    assert_eq!(find("", None).len(), model::SWITCHES.len());
    assert_eq!(find("tikken", None), [0]);
    assert_eq!(find("TTC king", None), [3]);
    assert!(find("", Some("Wuque Studio")).len() == 3 && find("tikken", Some("TTC")).is_empty());
}

#[gpui::test]
fn o_visualizador_segue_a_tecla_apertada(cx: &mut TestAppContext) {
    let (studio, _commands, cx) = connected_own(cx);
    let (d, f) = (index("D"), index("F"));
    studio.update(cx, |s, _| {
        s.selected[f] = true;
        assert_eq!(s.feedback().1, 0);
        s.change_selected(|k| k.actuation = 700);
        s.on_event(Event::Depth(d, 2370));
        assert_eq!((s.feedback().0.actuation, s.feedback().1), (1600, 2370));
        s.on_event(Event::Depth(d, 0));
        assert_eq!((s.feedback().0.actuation, s.feedback().1), (700, 0));
    });
}

#[gpui::test]
fn firmware_proprio_conta_apertos_e_deixa_cancelar(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected_own(cx);
    cx.simulate_resize(size(px(1440.), px(1200.)));
    let (d, f) = (index("D"), index("F"));
    go(&studio, cx, Page::Calibration);
    for save in [true, false] {
        let start = cx.debug_bounds(if save { "iniciar" } else { "repetir" }).expect("botão").center();
        click(cx, start);
        assert!(matches!(commands.try_recv(), Ok(Command::StartCalibration)), "sem aviso: dá para cancelar");
        studio.update(cx, |s, cx| {
            s.on_event(Event::Calibration(Stage::Bottom));
            let mut presses = Box::new([0; COUNT]);
            (presses[d], presses[f]) = (1, 0);
            s.on_event(Event::Presses(presses));
            s.on_event(Event::Depth(f, 4000));
            cx.notify();
        });
        cx.run_until_parked();
        let end = cx.debug_bounds(if save { "concluir" } else { "cancelar" }).expect("botão").center();
        click(cx, end);
        let expected = if save { Command::FinishCalibration } else { Command::CancelCalibration };
        let sent = commands.try_recv().expect("pedido");
        assert_eq!(std::mem::discriminant(&sent), std::mem::discriminant(&expected));
        studio.update(cx, |s, cx| {
            s.on_event(Event::Calibration(if save { Stage::Done } else { Stage::Cancelled }));
            match (save, &s.calibration) {
                (true, Calibration::Done(1)) | (false, Calibration::Idle) => {}
                _ => panic!("estado errado"),
            }
            cx.notify();
        });
        cx.run_until_parked();
    }
}

#[gpui::test]
fn firmware_proprio_so_oferece_o_que_faz(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected_own(cx);
    let light = Binding([13, 2, 1, 0]);
    let up = index("↑");
    studio.update(cx, |s, _| {
        assert!(!s.supports(light));
        assert_eq!(s.factory(Layer::Fn)[up], Binding::NONE);
        assert!((0..COUNT).all(|k| !s.is_remapped(Layer::Fn, k)), "de fábrica, nada alterado");
        s.selected[index("D")] = true;
        s.change_selected(|k| {
            k.set_rapid_trigger(true);
            k.continuous = true;
        });
        assert!(applied(&commands).1[index("D")].continuous);
    });
    // Um arquivo do firmware da Akko entra sem as ações que não existem aqui.
    let dir = std::env::temp_dir().join(format!("tac75-troca-{}", std::process::id()));
    let mut settings = Settings::default();
    settings.main[up] = light;
    let file = device::backup::export(&dir, "da akko", &settings, false).unwrap();
    studio.update(cx, |s, _| {
        s.import_from(&file.path);
        assert_eq!(s.profile.settings.main[up], Binding::NONE);
        assert_eq!(s.profile.settings.fn_layer, s.factory(Layer::Fn));
    });
    std::fs::remove_dir_all(dir).unwrap();
    for page in [
        Page::Quick,
        Page::Actuation,
        Page::Rapid,
        Page::Switches,
        Page::Calibration,
        Page::General,
        Page::Remap,
        Page::Profiles,
    ] {
        go(&studio, cx, page);
    }
}

/// Deixa o aviso de gravação contar.
fn read_warning(cx: &mut VisualTestContext, seconds: u64) {
    for _ in 0..seconds * 4 {
        cx.executor().advance_clock(Duration::from_millis(250));
        cx.run_until_parked();
    }
}

#[gpui::test]
fn instalar_pede_confirmacao_e_trava_o_resto(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected(cx);
    cx.simulate_resize(size(px(1440.), px(1200.)));
    go(&studio, cx, Page::Firmware);
    let press = |cx: &mut VisualTestContext, what: &'static str| {
        let at = cx.debug_bounds(what).unwrap_or_else(|| panic!("{what} na tela")).center();
        click(cx, at);
        cx.run_until_parked();
    };
    press(cx, "instalar");
    assert!(matches!(commands.try_recv(), Ok(Command::Check)), "o primeiro clique só confere o teclado");
    read_warning(cx, 6);
    press(cx, "confirmar");
    assert!(commands.try_recv().is_err(), "sem a resposta da conferência, não grava");
    studio.update(cx, |s, _| s.on_event(Event::Checked(Err(UpdateError::OtherBoard))));
    press(cx, "confirmar");
    assert!(commands.try_recv().is_err(), "outra placa, não grava");

    // Desistir e voltar recomeça a contagem, sem somar com a anterior.
    press(cx, "desistir");
    press(cx, "instalar");
    read_warning(cx, 2);
    press(cx, "desistir");
    press(cx, "instalar");
    commands.try_iter().for_each(drop);
    studio.update(cx, |s, _| s.on_event(Event::Checked(Ok(0x0503))));
    read_warning(cx, 4);
    press(cx, "confirmar");
    assert!(commands.try_recv().is_err(), "antes dos 5 segundos, não grava");
    read_warning(cx, 1);
    let confirm = cx.debug_bounds("confirmar").expect("confirmar").center();
    click(cx, confirm);
    click(cx, confirm);
    assert!(matches!(commands.try_recv(), Ok(Command::Install { sure: false, .. })));
    assert!(commands.try_recv().is_err(), "um pedido só");
    studio.update(cx, |s, _| {
        s.selected[0] = true;
        s.change_selected(|k| k.actuation = 1000);
        s.select_profile(1);
        assert!(!s.can_install() && commands.try_recv().is_err());
        s.on_event(Event::Disconnected(Problem::Link(LinkError::Lost)));
        assert!(s.is_updating(), "o teclado some no meio, e isso é esperado");
        s.on_event(Event::Updated(Target::Own, Err(UpdateError::Transfer)));
        s.on_event(Event::Disconnected(Problem::Link(LinkError::Updating)));
        assert!(s.is_waiting_firmware() && s.can_install(), "dá para tentar de novo");
    });
    // Parado em atualização, o aviso manda conferir o modelo, e o clique confirma.
    go(&studio, cx, Page::Firmware);
    press(cx, "de-novo");
    press(cx, "instalar");
    read_warning(cx, 5);
    press(cx, "confirmar");
    assert!(matches!(commands.try_recv(), Ok(Command::Install { sure: true, .. })));
    studio.update(cx, |s, _| {
        s.on_event(Event::Updated(Target::Own, Ok(())));
        s.on_event(Event::Connected(own()));
        assert!(s.is_own() && s.can_edit());
    });
}

#[gpui::test]
fn volta_para_a_akko_por_um_botao(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected(cx);
    cx.simulate_resize(size(px(1440.), px(1200.)));
    go(&studio, cx, Page::Firmware);
    let press = |cx: &mut VisualTestContext, what: &'static str| {
        let at = cx.debug_bounds(what).unwrap_or_else(|| panic!("{what} na tela")).center();
        click(cx, at);
        cx.run_until_parked();
    };
    press(cx, "voltar-akko");
    assert!(commands.try_recv().is_err(), "já está na Akko");
    studio.update(cx, |s, _| s.on_event(Event::Connected(own())));
    go(&studio, cx, Page::Firmware);
    press(cx, "voltar-akko");
    assert!(matches!(commands.try_recv(), Ok(Command::Official)));
    press(cx, "desistir");
    // Chegou depois de desistir: não abre o aviso. Aqui, uma imagem qualquer serve.
    studio.update(cx, |s, _| {
        s.on_event(Event::Official(Some(Image::own())));
        assert!(matches!(s.update, crate::firmware::Update::Idle));
    });
    go(&studio, cx, Page::Firmware);
    press(cx, "voltar-akko");
    commands.try_iter().for_each(drop);
    read_warning(cx, 8);
    studio.update(cx, |s, _| s.on_event(Event::Official(Some(Image::own()))));
    go(&studio, cx, Page::Firmware);
    read_warning(cx, 4);
    press(cx, "confirmar");
    assert!(commands.try_recv().is_err(), "a espera da internet não conta como leitura");
    read_warning(cx, 1);
    press(cx, "confirmar");
    assert!(matches!(commands.try_recv(), Ok(Command::Install { .. })));
    studio.update(cx, |s, _| {
        s.on_event(Event::Updated(Target::Official, Ok(())));
        s.ask_official();
        s.on_event(Event::Official(None));
        assert!(matches!(s.update, crate::firmware::Update::Failed(UpdateError::NoRescue)));
    });
}

#[gpui::test]
fn minimo_acompanha_o_firmware(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected_own(cx);
    let d = index("D");
    let mut old = own();
    old.version = 0x0210;
    for (source, least) in [(own(), 50), (old, 100), (snapshot(), 100)] {
        studio.update(cx, |s, _| {
            s.on_event(Event::Disconnected(Problem::Link(LinkError::Lost)));
            s.on_event(Event::Connected(source));
        });
        while commands.try_recv().is_ok() {}
        studio.update(cx, |s, _| {
            s.selected = std::array::from_fn(|i| i == d);
            s.change_selected(|k| k.set_rapid_trigger(true));
        });
        for (page, field) in [(Page::Actuation, Field::Actuation), (Page::Rapid, Field::Press)] {
            go(&studio, cx, page);
            let path = [0.5, 0.0].map(|r| on_track(&studio, cx, field, r));
            drag(cx, &path);
        }
        studio.read_with(cx, |s, _| {
            let k = &s.profile.settings.keys[d];
            assert_eq!((k.actuation, k.press, k.release), (least, least, least));
        });
    }
}

/// Se algo nunca parasse, o app redesenharia para sempre, até durante o jogo.
#[gpui::test]
fn todo_movimento_termina_e_nada_muda_de_lugar(cx: &mut TestAppContext) {
    let (studio, _commands, cx) = connected_own(cx);
    studio.update(cx, |s, _| s.motion = crate::motion::Motion::moving());
    let settle = |cx: &mut VisualTestContext| {
        let start = std::time::Instant::now();
        loop {
            studio.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
            if !studio.read_with(cx, |s, _| s.motion.is_unsettled()) {
                return start.elapsed();
            }
            assert!(start.elapsed() < Duration::from_secs(2), "não terminou");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    settle(cx);
    let mut moved = 0;
    for page in [Page::Rapid, Page::General, Page::Switches, Page::Remap, Page::Profiles, Page::Quick] {
        studio.update(cx, |s, _| s.go(page));
        moved += (settle(cx) > Duration::from_millis(100)) as u32;
        studio.update(cx, |s, _| {
            s.selected = std::array::from_fn(|i| i % 2 == page as usize % 2);
            s.change_selected(|k| (k.continuous, k.press) = (!k.continuous, 300));
            s.brand_menu = page == Page::Switches;
        });
        settle(cx);
        studio.update(cx, |s, _| s.on_event(Event::Depth(index("D"), 100 * page as u16)));
        settle(cx);
    }
    assert_eq!(moved, 6, "trocar de tela tem animação");
}

#[gpui::test]
fn continuo_liga_direto_nas_configuracoes_rapidas(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected_own(cx);
    let d = index("D");
    click(cx, key("D"));
    studio.update(cx, |s, _| s.change_selected(|k| k.set_rapid_trigger(true)));
    applied(&commands);
    go(&studio, cx, Page::Quick);
    let button = cx.debug_bounds("continuo").expect("interruptor").center();
    click(cx, button);
    assert!(applied(&commands).1[d].continuous);
}

/// Pares do próximo pedido, pelo nome das teclas.
fn sent_pairs(commands: &Receiver<Command>) -> Vec<(String, Rule)> {
    let Ok(Command::Apply { settings, .. }) = commands.try_recv() else { panic!("devia gravar") };
    settings.socd.iter().map(|p| (p.keys.map(|k| KEYS[k].label).join("+"), p.rule)).collect()
}

#[gpui::test]
fn snap_tap_por_cliques(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected_own(cx);
    go(&studio, cx, Page::Advanced);
    let press = |cx: &mut VisualTestContext, id: &'static str| {
        let at = cx.debug_bounds(id).unwrap_or_else(|| panic!("{id}")).center();
        click(cx, at);
    };
    click(cx, key("Q"));
    assert!(commands.try_recv().is_err(), "uma tecla só não é um par");
    click(cx, key("Q"));
    click(cx, key("A"));
    click(cx, key("D"));
    assert_eq!(sent_pairs(&commands), [("A+D".to_string(), Rule::Last)]);
    // O botão completa o que falta, sem repetir A e D.
    press(cx, "par-wasd");
    let both = |a, w| vec![("A+D".to_string(), a), ("W+S".to_string(), w)];
    assert_eq!(sent_pairs(&commands), both(Rule::Last, Rule::Last));
    press(cx, "par-wasd");
    assert!(commands.try_recv().is_err(), "nada mais a criar");
    // Clicar em uma tecla de um par escolhe o par dela, e a regra muda só nele.
    press(cx, "regra-4");
    assert_eq!(sent_pairs(&commands), both(Rule::Last, Rule::Deepest));
    click(cx, key("D"));
    press(cx, "regra-1");
    assert_eq!(sent_pairs(&commands), both(Rule::First, Rule::Deepest));
    press(cx, "tirar-0");
    assert_eq!(sent_pairs(&commands), [("W+S".to_string(), Rule::Deepest)]);
    studio.read_with(cx, |s, _| assert!(s.in_chosen_pair(index("W"))));
    cx.simulate_keystrokes("ctrl-z");
    assert_eq!(sent_pairs(&commands), both(Rule::First, Rule::Deepest));
}

#[gpui::test]
fn snap_tap_so_com_firmware_que_sabe(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected_own(cx);
    let mut old = own();
    old.version = 0x0200;
    for source in [snapshot(), old] {
        studio.update(cx, |s, _| s.on_event(Event::Connected(source)));
        go(&studio, cx, Page::Advanced);
        click(cx, key("A"));
        click(cx, key("D"));
        assert!(commands.try_recv().is_err());
        assert!(cx.debug_bounds("par-wasd").is_none());
    }
}

/// `lang::check` acusa qualquer texto em português que chegue a estas telas.
#[gpui::test]
fn todas_as_telas_tem_ingles(cx: &mut TestAppContext) {
    use device::update::Step;
    const PAGES: [Page; 13] = [
        Page::Quick,
        Page::Profiles,
        Page::Actuation,
        Page::Rapid,
        Page::Rgb,
        Page::Remap,
        Page::Advanced,
        Page::Gamepad,
        Page::General,
        Page::Switches,
        Page::Calibration,
        Page::Firmware,
        Page::Help,
    ];
    assert_eq!(lang::now(), Lang::English, "o idioma padrão");
    let (studio, cx) = open(cx);
    let (writer, _commands) = Writer::channel();
    let old = || {
        let mut old = own();
        old.version = 0x0103;
        old
    };
    let sources: [Option<fn() -> Box<Snapshot>>; 4] = [None, Some(snapshot), Some(own), Some(old)];
    for source in sources {
        studio.update(cx, |s, cx| {
            if let Some(source) = source {
                s.follow(writer.clone(), futures_util::stream::pending(), cx);
                s.on_event(Event::Connected(source()));
            }
        });
        for page in PAGES {
            for chosen in [0, 1, COUNT] {
                studio.update(cx, |s, _| {
                    s.selected = std::array::from_fn(|i| i < chosen);
                    s.remapping = (chosen > 0).then_some(index("Espaço"));
                    s.layer = if chosen == 1 { Layer::Fn } else { Layer::Main };
                    s.brand_menu = chosen == 1;
                    s.pairing = (chosen == 1).then_some(0);
                    s.change_selected(|k| (k.rapid_trigger, k.split) = (true, chosen == 1));
                });
                go(&studio, cx, page);
            }
        }
        for stage in 0..5 {
            studio.update(cx, |s, _| {
                s.calibration = match stage {
                    0 => Calibration::Confirm,
                    1 => Calibration::Rest,
                    2 => Calibration::Bottom(Box::new([0; COUNT])),
                    3 => Calibration::Done(83),
                    _ => Calibration::Idle,
                }
            });
            go(&studio, cx, Page::Calibration);
        }
    }
    for image in [true, false] {
        studio.update(cx, |s, _| {
            s.on_event(Event::Connected(if image { own() } else { snapshot() }));
        });
        for checked in [None, Some(Ok(0x0503)), Some(Err(UpdateError::OtherVersion(0x0504)))] {
            studio.update(cx, |s, _| {
                s.update = crate::firmware::Update::confirm(Image::own());
                s.checked = checked;
            });
            go(&studio, cx, Page::Firmware);
        }
        studio.update(cx, |s, _| s.update = crate::firmware::Update::Fetching);
        go(&studio, cx, Page::Firmware);
    }
    for step in [Step::Rescue, Step::Saving, Step::Entering, Step::Sending, Step::Restarting] {
        studio.update(cx, |s, _| s.on_event(Event::Updating(step, 0.5)));
        go(&studio, cx, Page::Firmware);
    }
    let failures = [
        UpdateError::Busy,
        UpdateError::NotAlone,
        UpdateError::Backup,
        UpdateError::OtherBoard,
        UpdateError::OtherVersion(0x0504),
        UpdateError::Unverified,
        UpdateError::NoRescue,
        UpdateError::NotEntered,
        UpdateError::Transfer,
        UpdateError::NotBack,
        UpdateError::WrongBoard,
    ];
    let ends = failures.into_iter().map(|e| (Target::Own, Err(e)));
    for (target, end) in ends.chain([(Target::Own, Ok(())), (Target::Official, Ok(()))]) {
        studio.update(cx, |s, _| s.on_event(Event::Updated(target, end)));
        go(&studio, cx, Page::Firmware);
    }
    let links = [
        LinkError::NotFound,
        LinkError::InUse,
        LinkError::Updating,
        LinkError::Lost,
        LinkError::OtherController,
        LinkError::OtherModel,
    ]
    .map(Problem::Link);
    for problem in links.into_iter().chain([Problem::Unstable]) {
        lang::check(crate::studio::explain(problem));
        studio.update(cx, |s, _| s.on_event(Event::Disconnected(problem)));
        for page in [Page::General, Page::Actuation, Page::Firmware] {
            go(&studio, cx, page);
        }
    }
    for error in [
        WriteError::Conflict,
        WriteError::Backup,
        WriteError::Invalid,
        WriteError::Mismatch { restored: true },
        WriteError::Mismatch { restored: false },
    ] {
        lang::check(crate::studio::explain_write(error));
    }
}

#[test]
fn a_tabela_de_traducao_esta_completa() {
    let table: std::collections::HashMap<_, _> = lang::ENGLISH.iter().copied().collect();
    assert_eq!(table.len(), lang::ENGLISH.len(), "texto repetido");
    for (portuguese, english) in lang::ENGLISH {
        assert_eq!(portuguese.matches("{}").count(), english.matches("{}").count(), "{portuguese}");
        assert_eq!(portuguese.starts_with(' '), english.starts_with(' '), "{portuguese}");
        assert!(english.is_ascii() || english.contains(['•', '…', '↑', '↓']), "{english}");
    }
    // Todo texto passado para `tr` no código, mesmo o de telas que o teste não abre.
    let code = [
        include_str!("firmware.rs"),
        include_str!("keyboard.rs"),
        include_str!("profiles.rs"),
        include_str!("remap.rs"),
        include_str!("screens.rs"),
        include_str!("studio.rs"),
        include_str!("switches.rs"),
    ]
    .join("");
    let mut seen = 0;
    for start in ["tr(", "trf("] {
        for piece in code.split(start).skip(1) {
            let Some(text) = piece.trim_start().strip_prefix('"') else { continue };
            // As quebras de linha com `\` somem no texto final.
            let text = &text[..text.find('"').unwrap()];
            let mut lines = text.split('\\');
            let first = lines.next().unwrap_or_default().to_string();
            let text = lines.fold(first, |all, line| all + line.trim_start());
            assert!(table.contains_key(text.as_str()), "sem tradução: {text}");
            seen += 1;
        }
    }
    assert!(seen > 200, "{seen}");
    for (category, items) in model::CATALOG {
        lang::check(&lang::name(category));
        items.iter().for_each(|(name, _)| lang::check(&lang::name(name)));
    }
    assert_eq!(lang::name("L-Ctrl+Espaço"), "L-Ctrl+Space");
    assert_eq!(lang::name("Num +"), "Num +");
}

#[gpui::test]
fn trocar_de_idioma_vale_na_hora_e_fica_guardado(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("tac75-idioma-{}", std::process::id()));
    let file = dir.join("idioma.txt");
    lang::start(file.clone());
    assert_eq!(lang::now(), Lang::English);
    let (studio, cx) = open(cx);
    cx.simulate_resize(size(px(1440.), px(1200.)));
    go(&studio, cx, Page::General);
    let button = cx.debug_bounds("idioma-1").expect("português").center();
    click(cx, button);
    assert_eq!((lang::now(), crate::widgets::mm(1600)), (Lang::Portuguese, "1,60".into()));
    studio.read_with(cx, |s, _| assert_eq!(s.profile_name(0), "Perfil 1", "o nome padrão acompanha"));
    lang::choose(Lang::English);
    assert_eq!(crate::widgets::mm(1600), "1.60");
    lang::choose(Lang::Portuguese);
    lang::start(file.clone());
    assert_eq!(lang::now(), Lang::Portuguese, "vale na próxima vez");
    std::fs::write(&file, "xx").unwrap();
    lang::start(file);
    assert_eq!(lang::now(), Lang::English, "um arquivo estragado não atrapalha");
    std::fs::remove_dir_all(dir).unwrap();
}

#[gpui::test]
fn nomes_padrao_guardados_antes_acompanham_o_idioma(cx: &mut TestAppContext) {
    let file = std::env::temp_dir().join(format!("tac75-nomes-{}.txt", std::process::id()));
    std::fs::write(&file, "Perfil 1\nosu!\nPerfil 3\nPerfil 4").unwrap();
    let (studio, cx) = open(cx);
    studio.update(cx, |s, _| {
        s.load_names(file.clone());
        assert_eq!([0, 1, 2].map(|i| s.profile_name(i)), ["Profile 1", "osu!", "Profile 3"]);
    });
    std::fs::remove_file(file).unwrap();
}

/// Todos os pedidos de luz desde a última vez.
fn lights(commands: &Receiver<Command>) -> Vec<(u64, Light, bool)> {
    commands
        .try_iter()
        .map(|c| match c {
            Command::Light { id, light, save } => (id, light, save),
            _ => panic!("só a luz muda"),
        })
        .collect()
}

#[gpui::test]
fn a_luz_acompanha_o_arraste_e_so_grava_ao_soltar(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected_own(cx);
    go(&studio, cx, Page::Rgb);
    cx.simulate_resize(size(px(1440.), px(1200.)));
    cx.run_until_parked();
    let at = |cx: &mut VisualTestContext, part, x: f32, y: f32| {
        let b = studio.read_with(cx, |s, _| s.light.track(part)).expect("controle na tela");
        point(b.origin.x + b.size.width * x, b.origin.y + b.size.height * y)
    };
    // Matiz em x: um terço é o verde. No topo, cor pura; embaixo, branco.
    let path = [(0., 0.), (0.2, 0.5), (1. / 3., -0.1)].map(|(x, y)| at(cx, LightPart::Color, x, y));
    drag(cx, &path);
    let sent = lights(&commands);
    assert!(sent.len() >= 3 && sent[..sent.len() - 1].iter().all(|(_, _, save)| !save), "{sent:?}");
    let (id, last, saved) = *sent.last().unwrap();
    assert!(saved);
    assert_eq!(last, Light { color: [0, 255, 0], brightness: 50 }, "escolher a cor também acende");
    studio.update(cx, |s, _| {
        s.on_event(Event::Light(id - 1, Some(Light::OFF)));
        assert_eq!(s.light.now, last, "a resposta atrasada não desfaz a cor");
        s.on_event(Event::Light(id, Some(last)));
        assert_eq!(s.light.now, last);
    });

    let path = [0.5, 0.9, 0.25].map(|x| at(cx, LightPart::Brightness, x, 0.5));
    drag(cx, &path);
    let sent = lights(&commands);
    assert_eq!(sent.last().unwrap().1, Light { brightness: 25, ..last });

    // Passar o mouse depois de soltar não muda mais nada.
    let far = at(cx, LightPart::Brightness, 1., 0.5);
    cx.simulate_mouse_move(far, None, Modifiers::default());
    assert!(lights(&commands).is_empty());

    // O teclado recusou: vale o que ele tem.
    studio.update(cx, |s, _| {
        let id = s.light.id;
        s.on_event(Event::Light(id, None));
        assert_eq!(s.light.now, last);
    });
}

#[gpui::test]
fn luz_por_botao_paleta_e_codigo(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected_own(cx);
    go(&studio, cx, Page::Rgb);
    cx.simulate_resize(size(px(1440.), px(1200.)));
    cx.run_until_parked();
    let press = |cx: &mut VisualTestContext, what: &'static str| {
        let at = cx.debug_bounds(what).unwrap_or_else(|| panic!("{what} na tela")).center();
        click(cx, at);
        cx.run_until_parked();
    };
    let now = |cx: &mut VisualTestContext| {
        let sent = lights(&commands);
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(sent[0].2);
        assert_eq!(studio.read_with(cx, |s, _| s.light.now), sent[0].1);
        (sent[0].1.color, sent[0].1.brightness)
    };
    press(cx, "cor-2");
    assert_eq!(now(cx), ([255, 0, 0], 50));
    press(cx, "luz-ligada");
    assert_eq!(now(cx), ([255, 0, 0], 0));
    press(cx, "luz-ligada");
    assert_eq!(now(cx), ([255, 0, 0], 50));
    press(cx, "codigo-da-cor");
    cx.simulate_keystrokes("# 0 0 8 0 f f enter");
    assert_eq!(now(cx), ([0, 128, 255], 50));
    press(cx, "codigo-da-cor");
    cx.simulate_keystrokes("1 2 enter");
    assert!(lights(&commands).is_empty(), "código pela metade não vale");
    press(cx, "brilho");
    cx.simulate_keystrokes("2 5 0 enter");
    assert_eq!(now(cx), ([0, 128, 255], 100));
}

#[gpui::test]
fn luz_so_com_firmware_que_sabe(cx: &mut TestAppContext) {
    let (studio, commands, cx) = connected_own(cx);
    let mut old = own();
    (old.version, old.light) = (0x0106, None);
    for source in [old, snapshot()] {
        studio.update(cx, |s, _| {
            s.on_event(Event::Disconnected(Problem::Link(LinkError::Lost)));
            s.on_event(Event::Connected(source));
            assert!(!s.has_light());
            s.choose_color([255, 0, 0]);
            s.toggle_light();
            assert!(!s.light.now.is_on());
        });
        assert!(commands.try_recv().is_err());
    }
    // A trava chegou junto com a luz.
    let mut old = own();
    old.version = 0x0106;
    assert!(!old.supports(Binding::WIN_LOCK) && own().supports(Binding::WIN_LOCK));
    // O atalho da luz veio depois, e o firmware da Akko não o conhece.
    old.version = 0x0108;
    assert!(old.supports(Binding::WIN_LOCK) && !old.supports(Binding::LIGHT_TOGGLE));
    assert!(own().supports(Binding::LIGHT_TOGGLE) && !snapshot().supports(Binding::LIGHT_TOGGLE));
    assert_eq!(own().factory(Layer::Fn)[index("L")], Binding::LIGHT_TOGGLE);
    // O modo digitação só na 2.2.
    old.version = 0x0210;
    assert!(!old.supports(Binding::TYPING) && !snapshot().supports(Binding::TYPING));
    assert_eq!(old.factory(Layer::Fn)[index("R-Ctrl")], Binding::NONE);
    assert_eq!(own().factory(Layer::Fn)[index("R-Ctrl")], Binding::TYPING);
}
