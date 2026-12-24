//! Interação real com a janela: cliques, arrastes e teclado simulados.

use std::time::Duration;

use gpui::{point, px, size, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext};
use model::KEYS;

use crate::studio::{Calibration, Field, Page, Studio, COUNT};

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
        assert_eq!(s.profile.keys[index("D")].actuation, 100);
        assert_eq!(s.profile.keys[index("F")].actuation, 1600);
    });
    cx.simulate_keystrokes("ctrl-z");
    studio.read_with(cx, |s, _| assert_eq!(s.profile.keys[index("D")].actuation, 1600));
    cx.simulate_keystrokes("ctrl-y");
    studio.read_with(cx, |s, _| assert_eq!(s.profile.keys[index("D")].actuation, 100));
}

#[gpui::test]
fn soltar_fora_da_janela_encerra_o_arraste(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    go(&studio, cx, Page::Actuation);
    click(cx, key("D"));
    let (a, b) = (on_track(&studio, cx, Field::Actuation, 0.4), on_track(&studio, cx, Field::Actuation, 1.0));
    cx.simulate_mouse_down(a, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(a, None, Modifiers::default());
    let before = studio.read_with(cx, |s, _| s.profile.keys[index("D")].actuation);
    cx.simulate_mouse_move(b, MouseButton::Left, Modifiers::default());
    studio.read_with(cx, |s, _| assert_eq!(s.profile.keys[index("D")].actuation, before));
}

#[gpui::test]
fn sem_selecao_os_controles_nao_respondem(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    go(&studio, cx, Page::Actuation);
    let path = [0.4, 1.0].map(|r| on_track(&studio, cx, Field::Actuation, r));
    drag(cx, &path);
    studio.read_with(cx, |s, _| assert!(s.profile.keys.iter().all(|k| k.actuation == 1600)));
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
    studio.read_with(cx, |s, _| assert_eq!(s.profile.keys[index("D")].actuation, 800));
    click(cx, field);
    cx.simulate_keystrokes("9 9 enter");
    studio.read_with(cx, |s, _| assert_eq!(s.profile.keys[index("D")].actuation, 3900, "limitado ao curso"));
    click(cx, field);
    cx.simulate_keystrokes("2 escape");
    studio.read_with(cx, |s, _| assert_eq!(s.profile.keys[index("D")].actuation, 3900));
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
    go(&studio, cx, Page::Switches);
    studio.update(cx, |s, cx| s.start_calibration(cx));
    click(cx, key("D"));
    studio.read_with(cx, |s, _| assert!(matches!(s.calibration, Calibration::Rest)));
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    for k in &KEYS {
        click(cx, key(k.label));
    }
    studio.read_with(cx, |s, _| {
        assert!(matches!(s.calibration, Calibration::Done));
        assert!(!s.has_selection());
    });
}

#[gpui::test]
fn trocar_de_switch_ajusta_a_atuacao(cx: &mut TestAppContext) {
    let (studio, cx) = open(cx);
    studio.update(cx, |s, _| {
        s.selected = [true; COUNT];
        s.change_selected(|k| k.actuation = 3900);
        s.choose_switch(1);
        assert!(s.profile.keys.iter().all(|k| k.actuation == 3300));
    });
    cx.simulate_keystrokes("ctrl-z");
    studio.read_with(cx, |s, _| {
        assert_eq!(s.profile.switch, 0);
        assert!(s.profile.keys.iter().all(|k| k.actuation == 3900));
    });
}
