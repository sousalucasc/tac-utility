//! Estado do app e moldura das telas.

use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Duration};

use gpui::{
    canvas, div, linear_color_stop, linear_gradient, prelude::*, px, relative, Bounds, Context, Div, FocusHandle,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, Stateful, Window,
};
use model::{History, KeyEngine, KeySettings, Switch, Um, KEYS, MAX_DEADZONE, MAX_SENSITIVITY, MIN_STEP, SWITCHES};

use crate::{
    icons::Icon,
    theme as t,
    widgets::{button, heading, icon_button, mm, text, tooltip, Tone},
};

pub const COUNT: usize = KEYS.len();

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Quick,
    Profiles,
    Actuation,
    Rapid,
    Rgb,
    Remap,
    Advanced,
    Gamepad,
    General,
    Switches,
    Help,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Quick => "Configurações rápidas",
            Page::Profiles => "Meus perfis",
            Page::Actuation => "Ponto de Atuação",
            Page::Rapid => "Rapid Trigger",
            Page::Rgb => "Definições de RGB",
            Page::Remap => "Remapear",
            Page::Advanced => "Teclas Avançadas",
            Page::Gamepad => "Gamepad",
            Page::General => "Configurações gerais",
            Page::Switches => "Switch e calibração",
            Page::Help => "Ajuda",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::Quick => Icon::Sliders,
            Page::Profiles => Icon::Profiles,
            Page::Actuation => Icon::Actuation,
            Page::Rapid => Icon::Rapid,
            Page::Rgb => Icon::Light,
            Page::Remap => Icon::Remap,
            Page::Advanced => Icon::Advanced,
            Page::Gamepad => Icon::Gamepad,
            Page::General => Icon::Gear,
            Page::Switches => Icon::Switch,
            Page::Help => Icon::Help,
        }
    }

    fn section(self) -> Section {
        match self {
            Page::General | Page::Switches => Section::Settings,
            Page::Help => Section::Help,
            _ => Section::Keyboard,
        }
    }

    /// Telas que editam as teclas selecionadas.
    pub fn uses_selection(self) -> bool {
        matches!(self, Page::Quick | Page::Actuation | Page::Rapid)
    }

    /// Etapa do plano em que a tela fica pronta. `None` para as que já existem.
    pub fn planned(self) -> Option<u8> {
        match self {
            Page::Quick | Page::Actuation | Page::Rapid | Page::Switches => None,
            Page::General | Page::Help => Some(2),
            Page::Profiles | Page::Remap => Some(3),
            Page::Rgb | Page::Advanced | Page::Gamepad => Some(8),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Keyboard,
    Settings,
    Help,
}

#[derive(Clone, PartialEq)]
pub struct Profile {
    pub keys: [KeySettings; COUNT],
    pub performance: bool,
    pub switch: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Field {
    Actuation,
    Press,
    Release,
    TopDeadzone,
    BottomDeadzone,
    /// Profundidade da tecla simulada. Não faz parte do perfil.
    Simulation,
}

pub enum Calibration {
    Idle,
    Rest,
    Bottom(Box<[bool; COUNT]>),
    Done,
}

struct Drag {
    field: Field,
    before: Profile,
}

struct Edit {
    field: Field,
    value: String,
}

pub struct Studio {
    pub page: Page,
    pub profile: Profile,
    pub selected: [bool; COUNT],
    pub painting: Option<bool>,
    pub calibration: Calibration,
    pub depth: Um,
    pub engine: KeyEngine,
    history: History<Profile>,
    drag: Option<Drag>,
    edit: Option<Edit>,
    tracks: Rc<RefCell<HashMap<Field, Bounds<Pixels>>>>,
    focus: FocusHandle,
}

impl Studio {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Studio {
            page: Page::Quick,
            profile: Profile { keys: [KeySettings::default(); COUNT], performance: false, switch: 0 },
            selected: [false; COUNT],
            painting: None,
            calibration: Calibration::Idle,
            depth: 0,
            engine: KeyEngine::default(),
            history: History::default(),
            drag: None,
            edit: None,
            tracks: Rc::default(),
            focus,
        }
    }

    pub fn switch(&self) -> &'static Switch {
        &SWITCHES[self.profile.switch]
    }

    pub fn selection(&self) -> impl Iterator<Item = &KeySettings> {
        self.selected.iter().zip(&self.profile.keys).filter(|(on, _)| **on).map(|(_, k)| k)
    }

    pub fn has_selection(&self) -> bool {
        self.selected.contains(&true)
    }

    /// Valor comum às teclas selecionadas. Sem seleção, usa a primeira tecla
    /// só para mostrar o controle desativado.
    pub fn common<T: PartialEq>(&self, get: impl Fn(&KeySettings) -> T) -> Option<T> {
        let mut keys = self.selection();
        let first = get(keys.next().unwrap_or(&self.profile.keys[0]));
        keys.all(|k| get(k) == first).then_some(first)
    }

    /// Edita o perfil com desfazer.
    pub fn change(&mut self, edit: impl FnOnce(&mut Self)) {
        let before = self.profile.clone();
        edit(self);
        self.history.commit(before, &self.profile);
    }

    pub fn change_selected(&mut self, edit: impl Fn(&mut KeySettings)) {
        self.change(|this| this.edit_selected(edit));
    }

    fn edit_selected(&mut self, edit: impl Fn(&mut KeySettings)) {
        let travel = self.switch().travel;
        for (on, key) in self.selected.iter().zip(self.profile.keys.iter_mut()) {
            if *on {
                edit(key);
                *key = key.clamped(travel);
            }
        }
    }

    pub fn choose_switch(&mut self, index: usize) {
        self.change(|this| {
            this.profile.switch = index;
            let travel = this.switch().travel;
            for key in &mut this.profile.keys {
                *key = key.clamped(travel);
            }
        });
    }

    // Campos numéricos e controles deslizantes

    pub fn range(&self, field: Field) -> (Um, Um) {
        let travel = self.switch().travel;
        match field {
            Field::Actuation => (MIN_STEP, travel - MIN_STEP),
            Field::Press | Field::Release => (MIN_STEP, MAX_SENSITIVITY),
            Field::TopDeadzone | Field::BottomDeadzone => (0, MAX_DEADZONE),
            Field::Simulation => (0, travel),
        }
    }

    pub fn value(&self, field: Field) -> Option<Um> {
        match field {
            Field::Actuation => self.common(|k| k.actuation),
            Field::Press => self.common(|k| k.press),
            Field::Release => self.common(|k| k.release),
            Field::TopDeadzone => self.common(|k| k.top_deadzone),
            Field::BottomDeadzone => self.common(|k| k.bottom_deadzone),
            Field::Simulation => Some(self.depth),
        }
    }

    fn set_value(&mut self, field: Field, value: Um) {
        let (min, max) = self.range(field);
        let value = value.clamp(min, max);
        match field {
            Field::Actuation => self.edit_selected(|k| k.actuation = value),
            Field::Press => self.edit_selected(|k| k.press = value),
            Field::Release => self.edit_selected(|k| k.release = value),
            Field::TopDeadzone => self.edit_selected(|k| k.top_deadzone = value),
            Field::BottomDeadzone => self.edit_selected(|k| k.bottom_deadzone = value),
            Field::Simulation => {
                self.depth = value;
                let settings = self.simulated_key();
                let travel = self.switch().travel;
                self.engine.update(value, &settings, travel);
            }
        }
    }

    /// Tecla usada na simulação: a primeira selecionada.
    pub fn simulated_key(&self) -> KeySettings {
        *self.selection().next().unwrap_or(&self.profile.keys[0])
    }

    #[cfg(test)]
    pub fn track(&self, field: Field) -> Option<Bounds<Pixels>> {
        self.tracks.borrow().get(&field).copied()
    }

    fn is_vertical(field: Field) -> bool {
        matches!(field, Field::Actuation | Field::Simulation)
    }

    fn drag_to(&mut self, field: Field, position: Point<Pixels>) {
        let Some(track) = self.tracks.borrow().get(&field).copied() else { return };
        let ratio = if Self::is_vertical(field) {
            (position.y - track.origin.y) / track.size.height
        } else {
            (position.x - track.origin.x) / track.size.width
        };
        let (min, max) = self.range(field);
        let raw = min as f32 + ratio.clamp(0., 1.) * (max - min) as f32;
        self.set_value(field, (raw / 10.).round() as Um * 10);
    }

    fn end_drag(&mut self) {
        self.painting = None;
        if let Some(drag) = self.drag.take() {
            if drag.field == Field::Simulation {
                self.set_value(Field::Simulation, 0);
            }
            self.history.commit(drag.before, &self.profile);
        }
    }

    /// Trilho de `length` pixels. Vertical: o topo é a tecla solta.
    pub fn slider(&self, field: Field, length: f32, enabled: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        const KNOB: f32 = 16.;
        let vertical = Self::is_vertical(field);
        let (min, max) = self.range(field);
        let ratio =
            self.value(field).map_or(0.5, |v| (v.saturating_sub(min) as f32 / (max - min) as f32).clamp(0., 1.));
        let color = if enabled { t::accent() } else { t::text_muted() };
        let tracks = self.tracks.clone();
        let measure = canvas(
            move |bounds, _, _| {
                tracks.borrow_mut().insert(field, bounds);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();

        let rail = div().absolute().rounded_full().bg(t::text_muted().opacity(0.6));
        let fill = div().absolute().rounded_full().bg(color);
        let knob = div().absolute().size(px(KNOB)).rounded_full().bg(t::background()).border_2().border_color(color);
        let body = div().relative();
        let body = if vertical {
            body.w(px(KNOB))
                .h(px(length))
                .child(rail.left(px(6.)).w(px(4.)).h_full())
                .child(fill.left(px(6.)).w(px(4.)).h(relative(ratio)))
                .child(knob.top(px(length * ratio - KNOB / 2.)))
        } else {
            body.h(px(KNOB))
                .w(px(length))
                .child(rail.top(px(6.)).h(px(4.)).w_full())
                .child(fill.top(px(6.)).h(px(4.)).w(relative(ratio)))
                .child(knob.left(px(length * ratio - KNOB / 2.)))
        };

        div()
            .id(("controle", field as usize))
            .flex_none()
            .child(body.child(measure))
            .when(!enabled, |el| el.opacity(0.4))
            .when(enabled, |el| {
                el.cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.commit_edit();
                        this.drag = Some(Drag { field, before: this.profile.clone() });
                        this.drag_to(field, event.position);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
            })
    }

    pub fn number(&self, field: Field, enabled: bool, cx: &mut Context<Self>) -> Div {
        let editing = self.edit.as_ref().filter(|e| e.field == field);
        let shown = match (editing, self.value(field)) {
            (Some(edit), _) => format!("{}|", edit.value),
            (None, Some(value)) => mm(value),
            (None, None) => "misto".into(),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .when(!enabled, |el| el.opacity(0.4))
            .child(
                div()
                    .id(("numero", field as usize))
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(52.))
                    .h(px(32.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if editing.is_some() { t::accent() } else { t::overlay() })
                    .bg(t::sunken())
                    .child(text(shown, 12.))
                    .when(enabled, |el| {
                        el.cursor_text().on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                                this.commit_edit();
                                this.edit = Some(Edit { field, value: String::new() });
                                window.focus(&this.focus, cx);
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                    }),
            )
            .child(text("mm", 13.).font_weight(t::SEMIBOLD))
    }

    fn commit_edit(&mut self) {
        let Some(edit) = self.edit.take() else { return };
        if let Ok(value) = edit.value.replace(',', ".").parse::<f32>() {
            self.change(|this| this.set_value(edit.field, (value.clamp(0., 60.) * 1000.).round() as Um));
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        if stroke.modifiers.control {
            match stroke.key.as_str() {
                "z" => self.history.undo(&mut self.profile),
                "y" => self.history.redo(&mut self.profile),
                "a" => self.selected = [true; COUNT],
                _ => return,
            }
            cx.notify();
            return;
        }
        let Some(edit) = &mut self.edit else {
            if stroke.key == "escape" {
                self.selected = [false; COUNT];
                cx.notify();
            }
            return;
        };
        match stroke.key.as_str() {
            "enter" => self.commit_edit(),
            "escape" => self.edit = None,
            "backspace" => {
                edit.value.pop();
            }
            _ => {
                let typed = stroke.key_char.as_deref().unwrap_or(&stroke.key);
                let ok = typed.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.');
                if ok && edit.value.len() + typed.len() <= 4 {
                    edit.value.push_str(typed);
                }
            }
        }
        cx.notify();
    }

    // Calibração simulada, enquanto não há teclado conectado

    pub fn start_calibration(&mut self, cx: &mut Context<Self>) {
        self.calibration = Calibration::Rest;
        self.selected = [false; COUNT];
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            this.update(cx, |this, cx| {
                if matches!(this.calibration, Calibration::Rest) {
                    this.calibration = Calibration::Bottom(Box::new([false; COUNT]));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Marca a tecla como calibrada. Devolve falso fora da calibração.
    pub fn calibration_press(&mut self, index: usize) -> bool {
        match &mut self.calibration {
            Calibration::Rest => true,
            Calibration::Bottom(done) => {
                done[index] = true;
                if done.iter().all(|d| *d) {
                    self.calibration = Calibration::Done;
                }
                true
            }
            _ => false,
        }
    }

    // Moldura

    fn go(&mut self, page: Page) {
        self.commit_edit();
        self.calibration = Calibration::Idle;
        self.page = page;
    }

    fn rail(&self, cx: &mut Context<Self>) -> Div {
        let items = [
            ("Teclado", Icon::Keyboard, Section::Keyboard, Page::Quick),
            ("Ajustes", Icon::Gear, Section::Settings, Page::Switches),
            ("Ajuda", Icon::Help, Section::Help, Page::Help),
        ];
        let current = self.page.section();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .gap(px(16.))
            .w(px(80.))
            .h_full()
            .pt(px(16.))
            .bg(t::sunken())
            .child(Icon::Logo.view(48.).text_color(t::text_strong()))
            .children(items.map(|(name, icon, section, page)| {
                let active = section == current;
                div()
                    .id(name)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(2.))
                    .w(px(64.))
                    .h(px(48.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .when(active, |el| el.bg(t::overlay()))
                    .hover(|s| s.bg(t::overlay()))
                    .child(icon.view(18.).text_color(if active { t::accent() } else { t::text() }))
                    .child(text(name, 12.).font_weight(t::SEMIBOLD))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.go(page);
                        cx.notify();
                    }))
            }))
    }

    fn tab(&self, page: Page, cx: &mut Context<Self>) -> Stateful<Div> {
        let active = self.page == page;
        div()
            .id(page.title())
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(40.))
            .px(px(16.))
            .rounded(px(8.))
            .cursor_pointer()
            .when(active, |el| el.bg(t::overlay()))
            .hover(|s| s.bg(t::overlay()))
            .child(page.icon().view(18.).text_color(if active { t::accent() } else { t::text() }))
            .child(text(page.title(), 14.).font_weight(t::SEMIBOLD))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.go(page);
                cx.notify();
            }))
    }

    fn side_panel(&self, cx: &mut Context<Self>) -> Div {
        let groups: &[(&str, &[Page])] = match self.page.section() {
            Section::Keyboard => &[
                ("Perfis", &[Page::Quick, Page::Profiles]),
                (
                    "Configuração do Teclado",
                    &[Page::Actuation, Page::Rapid, Page::Rgb, Page::Remap, Page::Advanced, Page::Gamepad],
                ),
            ],
            Section::Settings => &[("Ajustes do Teclado", &[Page::General, Page::Switches])],
            Section::Help => &[("Ajuda", &[Page::Help])],
        };
        let title = match self.page.section() {
            Section::Keyboard => "Configuração do Teclado",
            Section::Settings => "Ajustes",
            Section::Help => "Ajuda",
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(264.))
            .my(px(16.))
            .ml(px(16.))
            .p(px(16.))
            .rounded(px(8.))
            .bg(t::raised())
            .child(heading(title, 16.).my(px(4.)))
            .child(self.device_card().mt(px(20.)))
            .children(groups.iter().map(|(name, pages)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .mt(px(16.))
                    .child(text(*name, 12.).px(px(16.)).my(px(6.)).font_weight(t::SEMIBOLD))
                    .children(pages.iter().map(|page| self.tab(*page, cx)))
            }))
            .child(div().flex_1())
            .child(
                text(concat!("TAC75 Config v", env!("CARGO_PKG_VERSION")), 14.)
                    .text_center()
                    .text_color(t::text_muted()),
            )
    }

    fn device_card(&self) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(74.))
            .px(px(8.))
            .rounded(px(8.))
            .bg(t::overlay_weak())
            .child(
                div()
                    .flex()
                    .size(px(58.))
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .bg(t::background())
                    .child(Icon::Keyboard.view(34.).text_color(t::stem())),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(text("Teclado de demonstração", 12.))
                    .child(text("Akko TAC75 HE", 16.).font_weight(t::BOLD).text_color(t::text_strong())),
            )
    }

    fn top_bar(&self, cx: &mut Context<Self>) -> Div {
        let (undo, redo) = (self.history.can_undo(), self.history.can_redo());
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(80.))
            .px(px(20.))
            .gap(px(12.))
            .rounded(px(8.))
            .bg(linear_gradient(90., linear_color_stop(t::profile_glow(), 0.), linear_color_stop(t::raised(), 0.16)))
            .child(
                div()
                    .flex()
                    .size(px(44.))
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_2()
                    .border_color(t::info())
                    .bg(t::sunken())
                    .child(Icon::Keyboard.view(22.).text_color(t::text_strong())),
            )
            .child(heading("Perfil de demonstração", 16.))
            .child(div().flex_1())
            .child(icon_button("desfazer", Icon::Undo, undo).tooltip(tooltip("Desfazer (Ctrl+Z)")).when(undo, |el| {
                el.on_click(cx.listener(|this, _, _, cx| {
                    this.history.undo(&mut this.profile);
                    cx.notify();
                }))
            }))
            .child(icon_button("refazer", Icon::Redo, redo).tooltip(tooltip("Refazer (Ctrl+Y)")).when(redo, |el| {
                el.on_click(cx.listener(|this, _, _, cx| {
                    this.history.redo(&mut this.profile);
                    cx.notify();
                }))
            }))
            .child(
                div()
                    .id("modo-demo")
                    .flex()
                    .items_center()
                    .h(px(40.))
                    .px(px(14.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(t::accent())
                    .text_color(t::accent())
                    .child(text("Modo demo", 16.).font_weight(t::SEMIBOLD))
                    .tooltip(tooltip("Nenhum teclado conectado. Nada do que você mudar aqui é gravado.")),
            )
    }

    fn page_title(&self, cx: &mut Context<Self>) -> Div {
        let all = self.selected.iter().all(|s| *s);
        let any = self.has_selection();
        let bar = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(32.))
            .mt(px(14.))
            .mb(px(16.))
            .gap(px(8.))
            .child(heading(self.page.title(), 24.).flex_1());
        if !self.page.uses_selection() {
            return bar;
        }
        bar.child(button("todas", "Selecionar todas as teclas", Tone::Secondary, !all).when(!all, |el| {
            el.on_click(cx.listener(|this, _, _, cx| {
                this.selected = [true; COUNT];
                cx.notify();
            }))
        }))
        .child(button("nenhuma", "Descartar seleção", Tone::Secondary, any).when(any, |el| {
            el.on_click(cx.listener(|this, _, _, cx| {
                this.selected = [false; COUNT];
                cx.notify();
            }))
        }))
    }
}

impl Render for Studio {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("raiz")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    if this.edit.is_some() {
                        this.commit_edit();
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    // O botão foi solto fora da janela.
                    if this.drag.is_some() || this.painting.is_some() {
                        this.end_drag();
                        cx.notify();
                    }
                } else if let Some(field) = this.drag.as_ref().map(|d| d.field) {
                    this.drag_to(field, event.position);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.end_drag();
                    cx.notify();
                }),
            )
            .flex()
            .size_full()
            .bg(t::background())
            .font_family(t::FONT)
            .font_weight(t::REGULAR)
            .text_color(t::text())
            .child(self.rail(cx))
            .child(self.side_panel(cx))
            .child(
                div()
                    .id("conteudo")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .px(px(32.))
                    .py(px(16.))
                    .child(self.top_bar(cx))
                    .child(self.keyboard(cx).flex_none().mt(px(16.)))
                    .child(self.page_title(cx))
                    .child(self.screen(cx).flex_none()),
            )
    }
}

/// Percorre as telas, salva uma imagem de cada uma em `TAC75_CAPTURA` e sai.
#[cfg(feature = "captura")]
pub async fn capture(window: gpui::WindowHandle<Studio>, cx: &mut gpui::AsyncApp) {
    let dir = std::path::PathBuf::from(std::env::var("TAC75_CAPTURA").unwrap_or_else(|_| "capturas".into()));
    std::fs::create_dir_all(&dir).expect("pasta das capturas");
    let scenes: [(&str, fn(&mut Studio)); 9] = [
        ("01-rapidas", |s| s.page = Page::Quick),
        ("01b-rapidas-selecao", |s| {
            s.selected = [true; COUNT];
            s.change_selected(|k| k.rapid_trigger = true);
        }),
        ("02-atuacao", |s| s.page = Page::Actuation),
        ("02b-atuacao-simulacao", |s| {
            s.change_selected(|k| (k.bottom_deadzone, k.top_deadzone) = (300, 200));
            s.set_value(Field::Simulation, 3800);
        }),
        ("03-rapid", |s| {
            s.page = Page::Rapid;
            s.change_selected(|k| (k.split, k.release) = (true, 200));
        }),
        ("04-switches", |s| {
            s.selected = [false; COUNT];
            s.page = Page::Switches;
        }),
        ("04b-calibracao", |s| {
            let mut done = Box::new([false; COUNT]);
            done[..40].fill(true);
            s.calibration = Calibration::Bottom(done);
        }),
        ("05-calibrada", |s| s.calibration = Calibration::Done),
        ("06-planejada", |s| s.go(Page::Rgb)),
    ];
    let pause = Duration::from_millis(400);
    cx.background_executor().timer(Duration::from_secs(1)).await;
    for (name, prepare) in scenes {
        window
            .update(cx, |studio, _, cx| {
                prepare(studio);
                cx.notify();
            })
            .expect("janela aberta");
        cx.background_executor().timer(pause).await;
        let image = window.update(cx, |_, window, _| window.render_to_image()).expect("janela aberta");
        match image.map(|i| i.save(dir.join(format!("{name}.png")))) {
            Ok(Ok(())) => {}
            other => eprintln!("{name}: {other:?}"),
        }
    }
    cx.update(|cx| cx.quit());
}
