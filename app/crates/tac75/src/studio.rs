//! Estado do app e moldura das telas.

use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use device::{
    backup,
    update::{Step, UpdateError},
    Backup, Command, Connection, Event, LinkError, Problem, ProfileIndex, Snapshot, Stage, WriteError, Writer,
    NOMINAL_TRAVEL,
};
use futures_util::{Stream, StreamExt};
use gpui::{
    canvas, div, linear_color_stop, linear_gradient, prelude::*, px, relative, Bounds, Context, Div, FocusHandle,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathPromptOptions, Pixels, Point, Render,
    Stateful, Window,
};
use model::{
    light::parse_hex, Binding, History, KeyEngine, KeySettings, Layer, Light, Map, Settings, Um, KEYS, MAX_DEADZONE,
    MAX_SENSITIVITY, MIN_STEP, SPACER_STEP,
};

use crate::{
    firmware::Update,
    icons::Icon,
    lang::{tr, trf},
    light::Lighting,
    motion::{Motion, Moving},
    theme as t,
    widgets::{button, heading, icon_button, mm, text, toggle, tooltip, Tone},
};

pub const COUNT: usize = KEYS.len();

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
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
    Calibration,
    Firmware,
    Help,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Quick => tr("Configurações rápidas"),
            Page::Profiles => tr("Meus perfis"),
            Page::Actuation => tr("Ponto de Atuação"),
            Page::Rapid => "Rapid Trigger",
            Page::Rgb => tr("Definições de RGB"),
            Page::Remap => tr("Remapear"),
            Page::Advanced => tr("Teclas Avançadas"),
            Page::Gamepad => "Gamepad",
            Page::General => tr("Configurações gerais"),
            Page::Switches => tr("Seletor de switches"),
            Page::Calibration => tr("Calibração"),
            Page::Firmware => "Firmware",
            Page::Help => tr("Ajuda"),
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
            Page::Calibration => Icon::Bottom,
            Page::Firmware => Icon::Advanced,
            Page::Help => Icon::Help,
        }
    }

    fn section(self) -> Section {
        match self {
            Page::General | Page::Switches | Page::Calibration | Page::Firmware => Section::Settings,
            Page::Help => Section::Help,
            _ => Section::Keyboard,
        }
    }

    /// Telas que editam as teclas selecionadas.
    pub fn uses_selection(self) -> bool {
        matches!(self, Page::Quick | Page::Actuation | Page::Rapid)
    }

    /// Ainda não tem conteúdo.
    pub fn is_planned(self) -> bool {
        matches!(self, Page::Advanced | Page::Gamepad | Page::Help)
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
    pub settings: Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Field {
    Actuation,
    Press,
    Release,
    TopDeadzone,
    BottomDeadzone,
    Spacer,
    /// Profundidade da tecla simulada. Não faz parte do perfil.
    Simulation,
}

pub enum Calibration {
    Idle,
    /// Aviso antes de substituir a calibração do teclado.
    Confirm,
    Rest,
    /// Apertos que já valeram em cada tecla.
    Bottom(Box<[u8; COUNT]>),
    /// Quantas teclas ganharam calibração nova.
    Done(usize),
}

/// De onde vêm os valores na tela.
pub enum Source {
    Demo,
    Keyboard(Keyboard),
}

pub struct Keyboard {
    pub snapshot: Snapshot,
    /// Motivo da queda, quando o teclado saiu. Os últimos valores continuam na tela.
    pub lost: Option<Problem>,
    pub depths: [Um; COUNT],
    /// Última tecla que se mexeu e o ponto mais fundo do aperto atual.
    pub last: Option<(usize, Um)>,
    /// Gravação enviada e ainda sem resposta.
    pub pending: Option<u64>,
    /// Por que a última gravação não valeu.
    pub error: Option<WriteError>,
    pub backup: Option<Backup>,
    /// Troca de perfil pedida e ainda não lida.
    pub switching: Option<u8>,
}

struct Drag {
    field: Field,
    /// Onde o mouse está no trilho. O valor anda em passos; o controle, não.
    ratio: f32,
    before: Profile,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Target {
    Field(Field),
    /// Nome de um perfil.
    Name(usize),
    /// Busca da tela Remapear.
    Search,
    /// Código da cor da luz.
    Color,
    Brightness,
}

struct Edit {
    target: Target,
    value: String,
}

const MAX_NAME: usize = 24;
/// Profundidade em que a calibração dá a tecla como medida. O firmware só troca
/// o fundo de quem andou o bastante e, a partir daí, informa o curso inteiro,
/// mesmo se o aperto parou no meio.
const BOTTOM: Um = NOMINAL_TRAVEL - 250;

pub struct Studio {
    pub page: Page,
    pub profile: Profile,
    pub selected: [bool; COUNT],
    pub painting: Option<bool>,
    pub calibration: Calibration,
    /// Auto calibração na demonstração.
    pub demo_auto: bool,
    pub layer: Layer,
    /// Tecla escolhida na tela Remapear.
    pub remapping: Option<usize>,
    pub search: String,
    /// Filtro do seletor de switches.
    pub brand: Option<&'static str>,
    pub brand_menu: bool,
    /// Vazio é o nome padrão, que acompanha o idioma.
    names: [String; 4],
    /// Onde os nomes ficam guardados. Vazio na demonstração.
    names_path: Option<PathBuf>,
    /// Mostra o Direct Trigger, que ainda é experimental.
    experimental: bool,
    /// O arquivo existe quando a opção está ligada. Vazio na demonstração.
    experimental_path: Option<PathBuf>,
    /// Perfis da demonstração. O ativo fica em `profile`.
    demo_profiles: [Profile; 4],
    demo_active: usize,
    /// Resultado da última exportação ou importação.
    pub file_message: Option<String>,
    pub depth: Um,
    pub light: Lighting,

    pub engine: KeyEngine,
    pub update: Update,
    /// Resposta da conferência do teclado, antes de apagar o firmware da Akko.
    pub checked: Option<Result<u16, UpdateError>>,
    /// Número da contagem do aviso que vale agora.
    pub countdown: u32,
    /// A gravação partiu do firmware próprio, e não do da Akko.
    pub was_own: bool,
    pub source: Source,

    /// Problema ao procurar o teclado, enquanto nada foi lido.
    pub problem: Option<Problem>,
    connection: Option<Connection>,
    writer: Option<Writer>,
    writes: u64,
    window_active: bool,
    history: History<Profile>,
    drag: Option<Drag>,
    edit: Option<Edit>,
    tracks: Rc<RefCell<HashMap<Field, Bounds<Pixels>>>>,
    pub motion: Motion,
    /// Tela anterior, de onde as cores do teclado partem.
    pub came_from: Page,
    hovered_tab: Option<Page>,
    hovered_rail: Option<usize>,
    /// Altura do painel lateral e de cada aba dele, na janela.
    tab_tops: Rc<RefCell<HashMap<Option<Page>, Pixels>>>,
    pub focus: FocusHandle,
}

impl Studio {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.observe_window_activation(window, |this, window, _| this.window_active = window.is_window_active()).detach();
        let demo = Profile { settings: Settings::default() };
        Studio {
            page: Page::Quick,
            profile: demo.clone(),
            selected: [false; COUNT],
            painting: None,
            calibration: Calibration::Idle,
            demo_auto: false,
            layer: Layer::Main,
            remapping: None,
            search: String::new(),
            brand: None,
            brand_menu: false,
            names: Default::default(),
            names_path: None,
            experimental: false,
            experimental_path: None,
            demo_profiles: std::array::from_fn(|_| demo.clone()),
            demo_active: 0,
            file_message: None,
            depth: 0,
            light: Lighting::default(),

            engine: KeyEngine::default(),
            update: Update::Idle,
            checked: None,
            countdown: 0,
            was_own: false,
            source: Source::Demo,

            problem: None,
            connection: None,
            writer: None,
            writes: 0,
            window_active: true,
            history: History::default(),
            drag: None,
            edit: None,
            tracks: Rc::default(),
            motion: Motion::default(),
            came_from: Page::Quick,
            hovered_tab: None,
            hovered_rail: None,
            tab_tops: Rc::default(),
            focus,
        }
    }

    /// Passa a acompanhar o teclado. A tarefa é encerrada junto com o app.
    pub fn connect(
        &mut self,
        (connection, events): (Connection, impl Stream<Item = Event> + Unpin + 'static),
        cx: &mut Context<Self>,
    ) {
        let writer = connection.writer();
        self.connection = Some(connection);
        self.load_names(backup::app_dir().join("nomes.txt"));
        self.load_experimental(backup::app_dir().join("experimental-direct-trigger.txt"));
        self.follow(writer, events, cx);
        cx.on_app_quit(|this, _| {
            this.connection = None;
            async {}
        })
        .detach();
    }

    pub fn follow(
        &mut self,
        writer: Writer,
        events: impl Stream<Item = Event> + Unpin + 'static,
        cx: &mut Context<Self>,
    ) {
        self.writer = Some(writer);
        cx.spawn(async move |this, cx| {
            // O teclado manda centenas de eventos por segundo. Junta os que chegaram
            // em um redesenho por vez, com folga maior em segundo plano, para não
            // gastar processador durante um jogo.
            let mut ready = events.ready_chunks(256);
            while let Some(batch) = ready.next().await {
                let alive = this.update(cx, |this, cx| {
                    batch.into_iter().for_each(|event| this.on_event(event));
                    cx.notify();
                    this.window_active
                });
                let pause = match alive {
                    Ok(true) => Duration::from_millis(16),
                    Ok(false) => Duration::from_millis(100),
                    Err(_) => break,
                };
                cx.background_executor().timer(pause).await;
            }
        })
        .detach();
    }

    pub fn on_event(&mut self, event: Event) {
        match (event, &mut self.source) {
            (Event::Updating(step, ratio), _) => self.update = Update::Running(step, ratio),
            (Event::Checked(result), _) => self.checked = Some(result),
            (Event::Official(image), _) => {
                // Quem saiu da tela no meio desistiu.
                if matches!(self.update, Update::Fetching) {
                    self.update = match image {
                        Some(image) => Update::confirm(image),
                        None => Update::Failed(UpdateError::NoRescue),
                    };
                }
            }
            (Event::Updated(target, result), _) => {
                self.update = match result {
                    Ok(()) => Update::Done(target),
                    Err(error) => Update::Failed(error),
                };
            }
            // Há uma edição a caminho: a resposta dela traz o estado final.
            (Event::Connected(_), Source::Keyboard(Keyboard { lost: None, pending: Some(_), .. })) => {}
            (Event::Connected(snapshot), Source::Keyboard(k))
                if k.lost.is_none()
                    && snapshot.matches(&self.profile.settings)
                    && k.snapshot.profile == snapshot.profile =>
            {
                snapshot.light.into_iter().for_each(|light| self.light.show(light));
                k.snapshot = *snapshot;
            }
            (Event::Connected(snapshot), _) => {
                self.light.show(snapshot.light.unwrap_or(Light::OFF));
                self.edit = None;
                self.drag = None;
                self.calibration = Calibration::Idle;
                self.history = History::default();
                self.problem = None;
                self.profile.settings = snapshot.settings.clone();
                self.source = Source::Keyboard(Keyboard {
                    snapshot: *snapshot,
                    lost: None,
                    depths: [0; COUNT],
                    last: None,
                    pending: None,
                    error: None,
                    backup: None,
                    switching: None,
                });
                self.remapping = None;
            }
            (Event::Applied(id, snapshot), Source::Keyboard(k)) => {
                k.snapshot = *snapshot;
                if k.pending == Some(id) {
                    k.pending = None;
                }
            }
            (Event::Rejected(id, error, snapshot), Source::Keyboard(k)) => {
                k.error = Some(error);
                if k.pending == Some(id) {
                    // O app volta a mostrar o que está de fato no teclado.
                    k.pending = None;
                    self.profile.settings = snapshot.settings.clone();
                    self.history = History::default();
                    self.edit = None;
                    self.drag = None;
                }
                k.snapshot = *snapshot;
            }
            (Event::Light(id, light), Source::Keyboard(k)) => {
                k.snapshot.light = light.or(k.snapshot.light);
                // Outra cor já está a caminho.
                if id == self.light.id {
                    k.snapshot.light.into_iter().for_each(|light| self.light.show(light));
                }
            }
            (Event::AutoCalibration(on), Source::Keyboard(k)) => k.snapshot.auto_calibration = Some(on),
            (Event::Backup(backup), Source::Keyboard(k)) => k.backup = Some(backup),
            (Event::Presses(presses), Source::Keyboard(_)) => {
                if let Calibration::Bottom(done) = &mut self.calibration {
                    *done = presses;
                }
            }
            (Event::Calibration(stage), Source::Keyboard(_)) => {
                let needed = device::PRESSES;
                self.calibration = match (stage, &self.calibration) {
                    (Stage::Rest, _) => Calibration::Rest,
                    (Stage::Bottom, _) => Calibration::Bottom(Box::new([0; COUNT])),
                    (Stage::Done, Calibration::Bottom(done)) => {
                        Calibration::Done(done.iter().filter(|d| **d >= needed).count())
                    }
                    (Stage::Done, _) | (Stage::Cancelled, _) => Calibration::Idle,
                };
            }
            (
                Event::Applied(..)
                | Event::Rejected(..)
                | Event::Backup(_)
                | Event::Light(..)
                | Event::AutoCalibration(_)
                | Event::Calibration(_)
                | Event::Presses(_),
                Source::Demo,
            ) => {}
            (Event::Depth(key, depth), Source::Keyboard(k)) => {
                let deepest = match k.last {
                    Some((last, deepest)) if last == key && k.depths[key] > 0 => deepest.max(depth),
                    _ => depth,
                };
                k.depths[key] = depth;
                // O firmware da Akko não conta apertos: vale a profundidade.
                if let (Calibration::Bottom(done), false) = (&mut self.calibration, k.snapshot.is_own()) {
                    done[key] |= (depth >= BOTTOM) as u8;
                }

                k.last = Some((key, deepest));
            }
            (Event::Depth(..), Source::Demo) => {}
            (Event::Disconnected(problem), Source::Keyboard(k)) => {
                k.lost = Some(problem);
                k.switching = None;
                self.calibration = Calibration::Idle;

                k.pending = None;
                k.depths = [0; COUNT];
                k.last = None;
            }
            (Event::Disconnected(problem), Source::Demo) => self.problem = Some(problem),
        }
    }

    pub fn keyboard_data(&self) -> Option<&Keyboard> {
        match &self.source {
            Source::Keyboard(k) => Some(k),
            Source::Demo => None,
        }
    }

    /// Conectado ao firmware próprio.
    pub fn is_own(&self) -> bool {
        self.keyboard_data().is_some_and(|k| k.snapshot.is_own())
    }

    /// Conectado ao firmware da Akko, que tem limites que o app precisa avisar.
    pub fn is_akko(&self) -> bool {
        self.keyboard_data().is_some_and(|k| !k.snapshot.is_own())
    }

    /// Apertos para a calibração dar a tecla como pronta.
    pub fn presses_needed(&self) -> u8 {
        device::PRESSES
    }

    pub fn is_demo(&self) -> bool {
        matches!(self.source, Source::Demo)
    }

    /// Um teclado parado em atualização, sem firmware.
    pub fn is_waiting_firmware(&self) -> bool {
        let updating = Some(Problem::Link(LinkError::Updating));
        self.keyboard_data().map_or(self.problem, |k| k.lost) == updating
    }

    pub fn can_install(&self) -> bool {
        self.writer.is_some()
            && !self.is_updating()
            && (self.is_waiting_firmware() || !self.is_demo() && self.can_switch())
    }

    /// Começa a troca já confirmada na tela.
    pub fn install(&mut self) {
        self.was_own = self.is_own();
        if !self.may_erase() {
            return;
        }
        // Só chega aqui quem leu, no aviso, que em atualização o teclado não diz o
        // modelo.
        let sure = self.is_waiting_firmware();
        if let Update::Confirm { image, .. } = std::mem::replace(&mut self.update, Update::Idle) {
            self.update = Update::Running(Step::Saving, 0.);
            self.send(Command::Install { image, sure });
        }
    }

    pub fn can_edit(&self) -> bool {
        if self.is_updating() {
            return false;
        }
        match &self.source {
            Source::Demo => true,
            Source::Keyboard(k) => k.lost.is_none() && k.switching.is_none() && !self.is_calibrating(),
        }
    }

    /// Manda o estado atual para o teclado. A tarefa grava só as diferenças.
    fn push(&mut self) {
        let (Source::Keyboard(k), Some(writer)) = (&mut self.source, &self.writer) else { return };
        if k.lost.is_some() || (k.pending.is_none() && k.snapshot.matches(&self.profile.settings)) {
            return;
        }
        self.writes += 1;
        k.pending = Some(self.writes);
        k.error = None;
        writer.apply(self.writes, self.profile.settings.clone());
    }

    pub fn undo(&mut self) {
        if self.can_edit() {
            self.history.undo(&mut self.profile);
            self.push();
        }
    }

    pub fn redo(&mut self) {
        if self.can_edit() {
            self.history.redo(&mut self.profile);
            self.push();
        }
    }

    /// Volta aos ajustes da cópia. É uma edição comum, então dá para desfazer.
    pub fn restore_backup(&mut self) {
        if let Some(settings) = self.keyboard_data().and_then(|k| k.backup.as_ref()).map(|b| *b.settings.clone()) {
            self.change(|this| this.profile.settings = this.accept(settings));
        }
    }

    /// Traz ajustes de um arquivo para o que o firmware conectado sabe fazer.
    fn accept(&self, settings: Settings) -> Settings {
        self.keyboard_data().map_or(settings.clone(), |k| k.snapshot.accept(settings))
    }

    pub fn send(&self, command: Command) {
        if let Some(writer) = &self.writer {
            writer.send(command);
        }
    }

    // Perfis

    pub fn active_profile(&self) -> usize {
        match &self.source {
            Source::Demo => self.demo_active,
            Source::Keyboard(k) => k.snapshot.profile.get() as usize,
        }
    }

    /// Pode trocar de perfil: nada gravando nem calibrando.
    pub fn can_switch(&self) -> bool {
        self.can_edit() && self.keyboard_data().is_none_or(|k| k.pending.is_none())
    }

    pub fn select_profile(&mut self, index: usize) {
        if !self.can_switch() || index == self.active_profile() {
            return;
        }
        match &mut self.source {
            Source::Demo => {
                let next = self.demo_profiles[index].clone();
                self.demo_profiles[self.demo_active] = std::mem::replace(&mut self.profile, next);
                self.demo_active = index;
                self.history = History::default();
            }
            Source::Keyboard(k) => {
                let Some(profile) = ProfileIndex::new(index as u8) else { return };
                k.switching = Some(profile.get());
                self.send(Command::SelectProfile(profile));
            }
        }
    }

    pub fn profile_name(&self, index: usize) -> String {
        match self.names[index].as_str() {
            "" => trf("Perfil {}", &[&(index + 1)]),
            name => name.to_string(),
        }
    }

    pub fn load_names(&mut self, path: PathBuf) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            for (index, line) in text.lines().enumerate().take(self.names.len()) {
                self.names[index] = own_name(index, line);
            }
        }
        self.names_path = Some(path);
    }

    fn rename(&mut self, index: usize, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        self.names[index] = own_name(index, name);
        if let Some(path) = &self.names_path {
            let saved = path.parent().map_or(Ok(()), std::fs::create_dir_all);
            if saved.and_then(|_| std::fs::write(path, self.names.join("\n"))).is_err() {
                self.file_message = Some(tr("Não deu para guardar o nome em Documentos.").into());
            }
        }
    }

    pub fn start_rename(&mut self, index: usize) {
        self.commit_edit();
        self.edit = Some(Edit { target: Target::Name(index), value: self.profile_name(index) });
    }

    /// Texto em edição do nome de um perfil.
    pub fn renaming(&self, index: usize) -> Option<&str> {
        self.edit.as_ref().filter(|e| e.target == Target::Name(index)).map(|e| e.value.as_str())
    }

    pub fn export_to(&mut self, dir: &Path) {
        let name = &self.profile_name(self.active_profile());
        self.file_message = Some(match backup::export(dir, name, &self.profile.settings, !self.is_akko()) {
            Ok(file) => trf("Exportado para {}", &[&file.path.display()]),
            Err(_) => tr("Não deu para exportar em Documentos.").into(),
        });
    }

    pub fn import_from(&mut self, path: &Path) {
        if !self.can_edit() {
            return;
        }
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.file_message = Some(match backup::load(path, Some(&self.profile.settings)) {
            Some(file) => {
                self.change(|this| this.profile.settings = this.accept(*file.settings));
                trf("{} importado para este perfil. Ctrl+Z desfaz.", &[&name])
            }
            None => trf("{} não é um perfil válido. Nada mudou.", &[&name]),
        });
    }

    pub fn choose_import(&mut self, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: true, directories: false, multiple: false, prompt: None };
        let chosen = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await {
                let _ = this.update(cx, |this, cx| {
                    paths.first().into_iter().for_each(|path| this.import_from(path));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    // Remapear

    pub fn remap(&mut self, key: usize, binding: Binding) {
        let layer = self.layer;
        self.change(|this| this.profile.settings.map_mut(layer)[key] = binding);
    }

    pub fn start_search(&mut self) {
        self.commit_edit();
        self.edit = Some(Edit { target: Target::Search, value: std::mem::take(&mut self.search) });
    }

    /// Texto da busca enquanto é digitado.
    pub fn searching(&self) -> Option<&str> {
        self.typing(Target::Search)
    }

    pub fn typing(&self, target: Target) -> Option<&str> {
        self.edit.as_ref().filter(|e| e.target == target).map(|e| e.value.as_str())
    }

    /// Começa a digitar um valor novo.
    pub fn start_typing(&mut self, target: Target) {
        self.commit_edit();
        self.edit = Some(Edit { target, value: String::new() });
    }

    pub fn reset_layer(&mut self) {
        let layer = self.layer;
        let factory = self.factory(layer);
        self.change(|this| *this.profile.settings.map_mut(layer) = factory);
    }

    /// Mapa de fábrica no firmware conectado.
    pub fn factory(&self, layer: Layer) -> Map {
        self.keyboard_data().map_or(*layer.defaults(), |k| k.snapshot.factory(layer))
    }

    pub fn supports(&self, binding: Binding) -> bool {
        self.keyboard_data().is_none_or(|k| k.snapshot.supports(binding))
    }

    pub fn is_remapped(&self, layer: Layer, key: usize) -> bool {
        self.profile.settings.map(layer)[key] != self.factory(layer)[key]
    }

    pub fn selection(&self) -> impl Iterator<Item = &KeySettings> {
        self.selected.iter().zip(&self.profile.settings.keys).filter(|(on, _)| **on).map(|(_, k)| k)
    }

    pub fn has_selection(&self) -> bool {
        self.selected.contains(&true)
    }

    /// Valor comum às teclas selecionadas. Sem seleção, usa a primeira tecla
    /// só para mostrar o controle desativado.
    pub fn common<T: PartialEq>(&self, get: impl Fn(&KeySettings) -> T) -> Option<T> {
        let mut keys = self.selection();
        let first = get(keys.next().unwrap_or(&self.profile.settings.keys[0]));
        keys.all(|k| get(k) == first).then_some(first)
    }

    /// Edita o perfil com desfazer.
    pub fn change(&mut self, edit: impl FnOnce(&mut Self)) {
        if !self.can_edit() {
            return;
        }
        let before = self.profile.clone();
        edit(self);
        self.history.commit(before, &self.profile);
        self.push();
    }

    pub fn change_selected(&mut self, edit: impl Fn(&mut KeySettings)) {
        self.change(|this| this.edit_selected(edit));
    }

    fn edit_selected(&mut self, edit: impl Fn(&mut KeySettings)) {
        if !self.can_edit() {
            return;
        }
        for (on, key) in self.selected.iter().zip(self.profile.settings.keys.iter_mut()) {
            if *on {
                edit(key);
                *key = key.clamped(key.travel());
            }
        }
    }

    /// Curso das teclas selecionadas: o menor, se houver switches diferentes. Sem
    /// seleção, o da primeira tecla.
    pub fn travel(&self) -> Um {
        let first = self.profile.settings.keys[0].travel();
        self.selection().map(KeySettings::travel).min().unwrap_or(first)
    }

    pub fn travel_of(&self, key: usize) -> Um {
        self.profile.settings.keys[key].travel()
    }

    /// Só o firmware próprio usa a curva do switch escolhido.
    pub fn uses_switches(&self) -> bool {
        !self.is_akko()
    }

    /// A lista completa e o espaçador chegaram na versão 1.04.
    pub fn all_switches(&self) -> bool {
        self.keyboard_data().is_none_or(|k| k.snapshot.all_switches())
    }

    pub fn has_direct(&self) -> bool {
        self.keyboard_data().is_none_or(|k| k.snapshot.has_direct())
    }

    pub fn is_experimental(&self) -> bool {
        self.experimental
    }

    /// Uma tecla que já o usa nunca fica sem o interruptor na tela.
    pub fn shows_direct(&self) -> bool {
        self.experimental || self.profile.settings.keys.iter().any(|k| k.direct)
    }

    pub fn load_experimental(&mut self, path: PathBuf) {
        self.experimental = path.exists();
        self.experimental_path = Some(path);
    }

    /// Ao desligar, as teclas do perfil ativo voltam ao Rapid Trigger.
    pub fn set_experimental(&mut self, on: bool) {
        let used = self.profile.settings.keys.iter().any(|k| k.direct);
        if !on && used {
            if !self.can_edit() {
                return;
            }
            self.change(|this| {
                this.profile.settings.keys.iter_mut().filter(|k| k.direct).for_each(|k| {
                    k.direct = false;
                    *k = k.clamped(k.travel());
                });
            });
        }
        self.experimental = on;
        // Se não der para guardar, vale até fechar o app.
        if let Some(path) = &self.experimental_path {
            let _ = if on {
                path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(path, "1"))
            } else {
                std::fs::remove_file(path)
            };
        }
    }

    pub fn knows_switch(&self, index: u8) -> bool {
        self.uses_switches() && (self.all_switches() || index < device::OLD_SWITCHES)
    }

    /// Troca o switch das teclas selecionadas.
    pub fn choose_switch(&mut self, index: u8) {
        if self.knows_switch(index) {
            self.change_selected(|k| k.set_switch(index, k.spacer));
        }
    }

    pub fn set_spacer(&mut self, spacer: Um) {
        if self.all_switches() {
            self.change_selected(|k| k.set_switch(k.switch, spacer));
        }
    }

    /// Clicar no desenho escolhe teclas nesta tela.
    pub fn selecting(&self) -> bool {
        self.page.uses_selection() || self.page == Page::Switches && self.uses_switches()
    }

    // Campos numéricos e controles deslizantes

    pub fn range(&self, field: Field) -> (Um, Um) {
        let travel = self.travel();
        match field {
            Field::Actuation => (MIN_STEP, travel - MIN_STEP),
            Field::Press | Field::Release => {
                let least = self.selection().map(KeySettings::least_sensitivity).max().unwrap_or(MIN_STEP);
                (least, MAX_SENSITIVITY)
            }
            Field::TopDeadzone | Field::BottomDeadzone => (0, MAX_DEADZONE),
            Field::Spacer => {
                let first = self.profile.settings.keys[0].max_spacer();
                (SPACER_STEP, self.selection().map(KeySettings::max_spacer).min().unwrap_or(first))
            }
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
            Field::Spacer => self.common(|k| k.spacer),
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
            Field::Spacer => self.edit_selected(|k| k.set_switch(k.switch, value)),
            Field::Simulation => {
                self.depth = value;
                let settings = self.simulated_key();
                let travel = self.travel();
                self.engine.update(value, &settings, travel);
            }
        }
    }

    /// Tecla usada na simulação: a primeira selecionada.
    pub fn simulated_key(&self) -> KeySettings {
        *self.selection().next().unwrap_or(&self.profile.settings.keys[0])
    }

    /// Tecla e profundidade do visualizador, em µm: a última que se mexeu no
    /// teclado ou, na demonstração, a simulada.
    pub fn feedback(&self) -> (KeySettings, Um) {
        let chosen = self.simulated_key();
        // Arrastar a atuação mostra onde ela fica.
        if self.drag.as_ref().is_some_and(|d| d.field == Field::Actuation) {
            return (chosen, chosen.actuation);
        }
        match self.keyboard_data() {
            Some(Keyboard { last: Some((key, _)), depths, .. }) if depths[*key] > 0 => {
                (self.profile.settings.keys[*key], depths[*key])
            }
            Some(_) => (chosen, 0),
            None => (chosen, self.depth),
        }
    }

    /// Interruptor que desliza ao mudar.
    pub fn switch(&self, id: &'static str, on: bool, enabled: bool, faded: bool) -> Stateful<Div> {
        let slide = self.motion.ease(Moving::Toggle(id), on as u8 as f32);
        toggle(id, slide, enabled, faded)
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
        let ratio = ratio.clamp(0., 1.);
        if let Some(drag) = &mut self.drag {
            drag.ratio = ratio;
            // Parte sempre do começo: passar por um valor não pode deixar marca
            // nos outros ajustes, que ele empurra.
            self.profile = drag.before.clone();
        }
        let raw = min as f32 + ratio * (max - min) as f32;
        self.set_value(field, (raw / 10.).round() as Um * 10);
    }

    fn end_drag(&mut self) {
        self.painting = None;
        self.end_light_drag();
        if let Some(drag) = self.drag.take() {
            if drag.field == Field::Simulation {
                self.set_value(Field::Simulation, 0);
            }
            self.history.commit(drag.before, &self.profile);
            // Só ao soltar, para não gravar a cada passo do arraste.
            self.push();
        }
    }

    /// Na vertical, `length` pixels, com a tecla solta no topo. Na horizontal,
    /// ocupa a largura que houver, a partir de `length`.
    pub fn slider(&self, field: Field, length: f32, enabled: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        const KNOB: f32 = 16.;
        let vertical = Self::is_vertical(field);
        let (min, max) = self.range(field);
        let value =
            self.value(field).map_or(0.5, |v| (v.saturating_sub(min) as f32 / (max - min) as f32).clamp(0., 1.));
        let ratio = match &self.drag {
            // Uma deadzone segura a atuação: aí vale o ponto a que ela chegou.
            Some(drag) if drag.field == field && (drag.ratio - value).abs() * ((max - min) as f32) < 60. => {
                self.motion.jump(Moving::Knob(field), drag.ratio)
            }
            // Arrastar um ajuste pode empurrar outro, passo a passo.
            Some(_) => self.motion.follow(Moving::Knob(field), value),
            None => self.motion.ease(Moving::Knob(field), value),
        };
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
                .child(knob.top(relative(ratio)).mt(px(-KNOB / 2.)))
        } else {
            body.h(px(KNOB))
                .w_full()
                .child(rail.top(px(6.)).h(px(4.)).w_full())
                .child(fill.top(px(6.)).h(px(4.)).w(relative(ratio)))
                .child(knob.left(relative(ratio)).ml(px(-KNOB / 2.)))
        };

        div()
            .id(("controle", field as usize))
            .map(|el| if vertical { el.flex_none() } else { el.flex_1().min_w(px(length)) })
            .child(body.child(measure))
            .when(!enabled, |el| el.opacity(0.4))
            .when(enabled, |el| {
                el.cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.commit_edit();
                        this.drag = Some(Drag { field, ratio: 0., before: this.profile.clone() });
                        this.drag_to(field, event.position);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
            })
    }

    pub fn number(&self, field: Field, enabled: bool, cx: &mut Context<Self>) -> Div {
        let editing = self.edit.as_ref().filter(|e| e.target == Target::Field(field));
        let shown = match (editing, self.value(field)) {
            (Some(edit), _) => format!("{}|", edit.value),
            (None, Some(value)) => mm(value),
            (None, None) => tr("misto").into(),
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
                                this.edit = Some(Edit { target: Target::Field(field), value: String::new() });
                                window.focus(&this.focus, cx);
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                    }),
            )
            .child(text("mm", 13.).font_weight(t::SEMIBOLD))
    }

    pub fn commit_edit(&mut self) {
        let Some(edit) = self.edit.take() else { return };
        match edit.target {
            Target::Field(field) => {
                if let Ok(value) = edit.value.replace(',', ".").parse::<f32>() {
                    self.change(|this| this.set_value(field, (value.clamp(0., 60.) * 1000.).round() as Um));
                }
            }
            Target::Name(index) => self.rename(index, &edit.value),
            Target::Search => self.search = edit.value,
            Target::Color => parse_hex(&edit.value).into_iter().for_each(|color| self.choose_color(color)),
            Target::Brightness => edit.value.parse().into_iter().for_each(|value: u16| {
                self.choose_brightness(value.min(100) as u8);
            }),
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        if stroke.modifiers.control {
            match stroke.key.as_str() {
                "z" => self.undo(),
                "y" => self.redo(),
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
                let (ok, limit) = match edit.target {
                    Target::Color => (typed.chars().all(|c| c.is_ascii_hexdigit() || c == '#'), 7),
                    Target::Brightness => (typed.chars().all(|c| c.is_ascii_digit()), 3),
                    Target::Field(_) => (typed.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.'), 4),
                    // Sem `key_char`, a tecla não escreve nada, como as setas.
                    Target::Name(_) | Target::Search => {
                        (stroke.key_char.is_some() && !typed.chars().any(char::is_control), MAX_NAME)
                    }
                };
                if ok && edit.value.chars().count() + typed.chars().count() <= limit {
                    edit.value.push_str(typed);
                }
            }
        }
        cx.notify();
    }

    // Calibração

    fn is_calibrating(&self) -> bool {
        matches!(self.calibration, Calibration::Rest | Calibration::Bottom(_))
    }

    /// Ligada, desligada, ou `None` se o firmware não tiver.
    pub fn auto_calibration(&self) -> Option<bool> {
        self.keyboard_data().map_or(Some(self.demo_auto), |k| k.snapshot.auto_calibration)
    }

    pub fn set_auto_calibration(&mut self, on: bool) {
        if self.is_demo() {
            self.demo_auto = on;
        } else {
            self.send(Command::AutoCalibration(on));
        }
    }

    pub fn start_calibration(&mut self, cx: &mut Context<Self>) {
        if !self.is_demo() {
            if self.can_switch() {
                self.calibration = Calibration::Rest;
                self.send(Command::StartCalibration);
            }
            return;
        }
        self.calibration = Calibration::Rest;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            this.update(cx, |this, cx| {
                if matches!(this.calibration, Calibration::Rest) {
                    this.calibration = Calibration::Bottom(Box::new([0; COUNT]));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn cancel_calibration(&mut self) {
        if self.is_demo() {
            self.calibration = Calibration::Idle;
        } else {
            self.send(Command::CancelCalibration);
        }
    }

    pub fn finish_calibration(&mut self) {
        if !self.is_demo() {
            // A tarefa confirma com `Stage::Done`, depois de salvar.
            self.send(Command::FinishCalibration);
        } else if let Calibration::Bottom(done) = &self.calibration {
            self.calibration = Calibration::Done(done.iter().filter(|d| **d > 0).count());
        }
    }

    /// Na demonstração, clicar no desenho faz o papel do aperto. Devolve falso
    /// quando o clique não é para a calibração.
    pub fn calibration_press(&mut self, index: usize) -> bool {
        let demo = self.is_demo();
        match &mut self.calibration {
            Calibration::Rest => true,
            Calibration::Bottom(done) => {
                done[index] |= demo as u8;
                true
            }
            _ => false,
        }
    }

    // Moldura

    pub fn go(&mut self, page: Page) {
        // Sair da tela no meio da calibração deixaria o teclado sem digitar.
        if self.is_calibrating() && !self.is_demo() || self.is_updating() {
            return;
        }
        self.update = Update::Idle;
        self.commit_edit();
        self.calibration = Calibration::Idle;
        self.file_message = None;
        self.search.clear();
        self.brand_menu = false;
        if self.page != page {
            self.motion.leave_page();
            self.motion.restart(Moving::Page, 0.);
            if self.page.section() != page.section() {
                self.motion.forget(Moving::Tab);
            }
            self.came_from = std::mem::replace(&mut self.page, page);
        }
    }

    fn rail(&self, cx: &mut Context<Self>) -> Div {
        let items = [
            (tr("Teclado"), Icon::Keyboard, Section::Keyboard, Page::Quick),
            (tr("Ajustes"), Icon::Gear, Section::Settings, Page::Switches),
            (tr("Ajuda"), Icon::Help, Section::Help, Page::Help),
        ];
        let current = self.page.section();
        const STEP: f32 = 64.;
        let chosen = items.iter().position(|(_, _, section, _)| *section == current).unwrap_or(0);
        let mark = self.motion.ease(Moving::Rail, chosen as f32);
        div()
            .relative()
            .child(
                div()
                    .absolute()
                    .top(px(80. + STEP * mark))
                    .left(px(8.))
                    .w(px(64.))
                    .h(px(48.))
                    .rounded(px(6.))
                    .bg(t::overlay()),
            )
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
            .children(items.into_iter().enumerate().map(|(index, (name, icon, section, page))| {
                let active = section == current;
                let warm = self.hovered_rail == Some(index) && !active;
                let warmth = self.motion.ease(Moving::HoverRail(index), warm as u8 as f32);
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
                    .bg(t::overlay().opacity(warmth))
                    .active(|s| s.opacity(0.7))
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        this.hovered_rail = over.then_some(index).or(this.hovered_rail.filter(|i| *i != index));
                        cx.notify();
                    }))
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
        let warm = self.hovered_tab == Some(page) && !active;
        let warmth = self.motion.ease(Moving::HoverTab(page), warm as u8 as f32);
        // Sem a posição medida, a própria aba faz a marca.
        let marked = active && !self.tab_tops.borrow().contains_key(&Some(page));
        div()
            .id(page.title())
            .child(self.tab_top(Some(page)))
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(40.))
            .px(px(16.))
            .rounded(px(8.))
            .cursor_pointer()
            .relative()
            .bg(t::overlay().opacity(if marked { 1. } else { warmth }))
            .active(|s| s.opacity(0.7))
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                this.hovered_tab = over.then_some(page).or(this.hovered_tab.filter(|p| *p != page));
                cx.notify();
            }))
            .child(page.icon().view(18.).text_color(if active { t::accent() } else { t::text() }))
            .child(text(page.title(), 14.).font_weight(t::SEMIBOLD).flex_1().whitespace_nowrap())
            .when(page.is_planned(), |el| {
                el.child(text(tr("BREVE"), 10.).font_weight(t::BOLD).text_color(t::text_muted()).whitespace_nowrap())
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.go(page);
                cx.notify();
            }))
    }

    /// Anota onde uma aba, ou o painel, ficou na janela.
    fn tab_top(&self, what: Option<Page>) -> impl IntoElement {
        let tops = self.tab_tops.clone();
        canvas(
            move |bounds, _, _| {
                tops.borrow_mut().insert(what, bounds.origin.y);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// Marca da aba ativa, que desliza de uma para a outra.
    fn tab_mark(&self) -> Option<Div> {
        let tops = self.tab_tops.borrow();
        let top = (*tops.get(&Some(self.page))? - *tops.get(&None)?).as_f32();
        let top = self.motion.ease(Moving::Tab, top);
        Some(div().absolute().left(px(16.)).right(px(16.)).top(px(top)).h(px(40.)).rounded(px(8.)).bg(t::overlay()))
    }

    fn side_panel(&self, cx: &mut Context<Self>) -> Div {
        let groups: &[(&str, &[Page])] = match self.page.section() {
            Section::Keyboard => &[
                (tr("Perfis"), &[Page::Quick, Page::Profiles]),
                (
                    tr("Configuração do Teclado"),
                    &[Page::Actuation, Page::Rapid, Page::Rgb, Page::Remap, Page::Advanced, Page::Gamepad],
                ),
            ],
            Section::Settings => {
                &[(tr("Ajustes do Teclado"), &[Page::General, Page::Switches, Page::Calibration, Page::Firmware])]
            }
            Section::Help => &[(tr("Ajuda"), &[Page::Help])],
        };
        let title = match self.page.section() {
            Section::Keyboard => tr("Configuração do Teclado"),
            Section::Settings => tr("Ajustes"),
            Section::Help => tr("Ajuda"),
        };
        div()
            .relative()
            .child(self.tab_top(None))
            .children(self.tab_mark())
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
            .child(text("TAC Enhanced Control", 12.).text_center().text_color(t::text_muted()))
            .child(text(concat!("TEC v", env!("CARGO_PKG_VERSION")), 14.).text_center().text_color(t::text_muted()))
    }

    fn device_card(&self) -> Div {
        let device = match self.keyboard_data() {
            None => tr("Teclado de demonstração").to_string(),
            Some(k) if k.lost.is_some() => tr("Desconectado").into(),
            Some(k) => format!("Firmware {}", version(k.snapshot.version)),
        };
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
                    .child(text(device, 12.))
                    .child(text("Akko TAC75 HE", 16.).font_weight(t::BOLD).text_color(t::text_strong())),
            )
    }

    fn top_bar(&self, cx: &mut Context<Self>) -> Div {
        let (undo, redo) = (self.history.can_undo(), self.history.can_redo());
        let profile = self.profile_name(self.active_profile());
        let (status, color, detail) = self.status();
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
            .child(heading(profile, 16.))
            .child(div().flex_1())
            .child(icon_button("desfazer", Icon::Undo, undo).tooltip(tooltip(tr("Desfazer (Ctrl+Z)"))).when(
                undo,
                |el| {
                    el.on_click(cx.listener(|this, _, _, cx| {
                        this.undo();
                        cx.notify();
                    }))
                },
            ))
            .child(icon_button("refazer", Icon::Redo, redo).tooltip(tooltip(tr("Refazer (Ctrl+Y)"))).when(redo, |el| {
                el.on_click(cx.listener(|this, _, _, cx| {
                    this.redo();
                    cx.notify();
                }))
            }))
            .child(
                div()
                    .id("situacao")
                    .flex()
                    .items_center()
                    .h(px(40.))
                    .px(px(14.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(color)
                    .text_color(color)
                    .child(text(status, 16.).font_weight(t::SEMIBOLD))
                    .tooltip(tooltip(detail)),
            )
    }

    fn status(&self) -> (&'static str, gpui::Hsla, &'static str) {
        match &self.source {
            _ if self.is_updating() => (tr("Gravando"), t::accent(), tr("Trocando o firmware. Não tire o cabo.")),
            Source::Keyboard(Keyboard { lost: None, .. }) if self.is_calibrating() => {
                (tr("Calibrando"), t::accent(), tr("Enquanto a calibração dura, o teclado não digita."))
            }
            Source::Keyboard(Keyboard { lost: None, switching: Some(_), .. }) => {
                (tr("Trocando…"), t::accent(), tr("Lendo o outro perfil do teclado."))
            }
            Source::Keyboard(Keyboard { lost: None, pending: Some(_), .. }) => {
                (tr("Gravando…"), t::accent(), tr("Gravando no teclado e conferindo."))
            }
            Source::Keyboard(Keyboard { lost: None, error: Some(error), .. }) => {
                (tr("Não gravado"), t::danger(), explain_write(*error))
            }
            Source::Keyboard(Keyboard { lost: None, .. }) => {
                (tr("Conectado"), t::success(), tr("O que você muda aqui é gravado no teclado."))
            }
            Source::Keyboard(Keyboard { lost: Some(problem), .. }) => {
                (tr("Desconectado"), t::danger(), explain(*problem))
            }
            Source::Demo => (
                tr("Modo demo"),
                t::accent(),
                match self.problem {
                    Some(problem) => explain(problem),
                    None => tr("Nada do que você mudar aqui é gravado."),
                },
            ),
        }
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
        if !self.selecting() {
            return bar;
        }
        bar.child(button("todas", tr("Selecionar todas as teclas"), Tone::Secondary, !all).when(!all, |el| {
            el.on_click(cx.listener(|this, _, _, cx| {
                this.selected = [true; COUNT];
                cx.notify();
            }))
        }))
        .child(button("nenhuma", tr("Descartar seleção"), Tone::Secondary, any).when(any, |el| {
            el.on_click(cx.listener(|this, _, _, cx| {
                this.selected = [false; COUNT];
                cx.notify();
            }))
        }))
    }
}

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.motion.next_frame();
        let view = self.view(cx);
        if self.motion.is_unsettled() {
            window.request_animation_frame();
        }
        view
    }
}

impl Studio {
    fn view(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let entry = self.motion.ease(Moving::Page, 1.);
        // O conteúdo sobe um pouco enquanto aparece. O teclado fica no lugar.
        let enter = |el: Div| el.relative().top(px(8. * (1. - entry))).opacity(0.2 + 0.8 * entry);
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
                    if this.drag.is_some() || this.painting.is_some() || this.light.is_dragging() {
                        this.end_drag();
                        cx.notify();
                    }
                } else if let Some(field) = this.drag.as_ref().map(|d| d.field) {
                    this.drag_to(field, event.position);
                    cx.notify();
                } else if this.drag_light(event.position) {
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
                    .when(self.page != Page::Profiles, |el| {
                        let keyboard = self.keyboard(cx).flex_none().mt(px(16.));
                        if self.page != Page::Remap {
                            return el.child(keyboard);
                        }
                        el.child(
                            div()
                                .flex()
                                .flex_none()
                                .justify_center()
                                .gap(px(32.))
                                .child(self.layers(cx))
                                .child(keyboard),
                        )
                    })
                    .child(enter(self.page_title(cx)))
                    .map(|el| match self.page {
                        // A lista de switches ocupa o que sobrar da janela.
                        Page::Switches => el.child(enter(self.screen(cx)).flex_1().min_h(px(360.))),
                        _ => el.child(enter(self.screen(cx)).flex_none()),
                    }),
            )
    }
}

/// O nome escolhido para um perfil, ou nada se for o padrão em qualquer idioma.
fn own_name(index: usize, name: &str) -> String {
    let name: String = name.trim().chars().take(MAX_NAME).collect();
    let default = ["Perfil", "Profile"].iter().any(|word| name == format!("{word} {}", index + 1));
    if default {
        String::new()
    } else {
        name
    }
}

pub fn explain_write(error: WriteError) -> &'static str {
    match error {
        WriteError::Conflict => tr("Outro programa mudou o teclado. O app mostra os valores atuais; refaça o ajuste."),
        WriteError::Backup => tr("Não deu para salvar a cópia em Documentos, então nada foi gravado."),
        WriteError::Invalid => tr("Algum valor está fora do que o teclado aceita. Nada foi gravado."),
        WriteError::Mismatch { restored: true } => {
            tr("O teclado não aceitou o ajuste. Os valores anteriores foram restaurados.")
        }
        WriteError::Mismatch { restored: false } => {
            tr("O teclado não aceitou o ajuste nem a volta. Confira os valores e use a cópia em Configurações gerais.")
        }
    }
}

pub fn explain(problem: Problem) -> &'static str {
    match problem {
        Problem::Link(LinkError::NotFound) => tr("Nenhum TAC75 HE encontrado. Conecte pelo cabo USB."),
        Problem::Link(LinkError::OtherController) => {
            tr("Este TAC75 HE tem a outra placa, da BY Tech. Ela é igual por fora, mas o TEC e o firmware dele não \
             servem nela.")
        }
        Problem::Link(LinkError::OtherModel) => {
            tr("O teclado conectado é de outro modelo. O TEC só funciona no Akko TAC75 HE.")
        }
        Problem::Link(LinkError::InUse) => tr("Este app já está aberto em outra janela, ou há um teste rodando."),
        Problem::Link(LinkError::Updating) => {
            tr("O teclado está em atualização. Conclua em Ajustes, na tela Firmware.")
        }
        Problem::Link(LinkError::Lost) => tr("A conexão caiu. O app volta a ler sozinho quando o teclado responder."),
        Problem::Unstable => tr("Outro programa está usando o teclado. Feche o Akko Hub e aguarde."),
    }
}

/// 0x0503 como "5.03".
pub fn version(v: u16) -> String {
    format!("{:x}.{:02x}", v >> 8, v & 0xFF)
}

/// Percorre as telas, salva uma imagem de cada uma em `TAC75_CAPTURA` e sai.
#[cfg(feature = "captura")]
pub async fn capture(window: gpui::WindowHandle<Studio>, cx: &mut gpui::AsyncApp) {
    let dir = std::path::PathBuf::from(std::env::var("TAC75_CAPTURA").unwrap_or_else(|_| "capturas".into()));
    std::fs::create_dir_all(&dir).expect("pasta das capturas");
    let scenes: [(&str, fn(&mut Studio)); 30] = [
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
            s.experimental = true;
            s.page = Page::Rapid;
            s.change_selected(|k| (k.split, k.release) = (true, 200));
        }),
        ("04-switches", |s| {
            s.selected = [false; COUNT];
            s.page = Page::Switches;
        }),
        ("04b-calibracao", |s| {
            s.page = Page::Calibration;
            let mut done = Box::new([0; COUNT]);
            done[..40].fill(1);
            s.calibration = Calibration::Bottom(done);
        }),
        ("05-calibrada", |s| s.calibration = Calibration::Done(83)),
        ("07-perfis", |s| s.go(Page::Profiles)),
        ("08-remapear", |s| {
            s.go(Page::Remap);
            let caps = KEYS.iter().position(|k| k.label == "Caps").unwrap();
            s.remapping = Some(caps);
            s.remap(caps, Binding([0, 0, 224, 0]));
        }),
        ("08b-remapear-fn", |s| s.layer = Layer::Fn),
        ("09-proprio-switch", |s| {
            let keys = [KeySettings { bottom_deadzone: 150, ..Default::default() }; COUNT];
            let snapshot = Snapshot::example_own(Settings { keys, ..Default::default() });
            s.on_event(Event::Connected(Box::new(snapshot)));
            s.selected = [false; COUNT];
            s.page = Page::Switches;
        }),
        ("09b-proprio-misturado", |s| {
            for (i, key) in s.profile.settings.keys.iter_mut().enumerate() {
                key.set_switch(if i % 3 == 0 { model::LISTED[i % model::LISTED.len()] } else { 0 }, 0);
            }
            s.selected[48] = true;
            s.selected[49] = true;
        }),
        ("09c-proprio-marcas", |s| {
            s.selected = std::array::from_fn(|i| (30..50).contains(&i));
            s.set_spacer(500);
            s.brand_menu = true;
        }),
        ("09d-proprio-rapidas", |s| {
            s.go(Page::Quick);
            s.change_selected(|k| {
                k.set_rapid_trigger(true);
                (k.continuous, k.split, k.press, k.release) = (true, true, 300, 200);
                (k.top_deadzone, k.bottom_deadzone) = (200, 300);
            });
            s.on_event(Event::Depth(48, 2370));
        }),
        ("09e-proprio-direct", |s| {
            s.on_event(Event::Depth(48, 0));
            s.experimental = true;
            s.go(Page::Rapid);
            s.selected = std::array::from_fn(|i| ["B", "N", "M"].contains(&KEYS[i].label));
            s.change_selected(|k| {
                (k.rapid_trigger, k.continuous, k.direct, k.split) = (true, true, true, false);
                (k.actuation, k.press, k.release) = (100, 100, 100);
            });
        }),
        ("10-proprio-calibrando", |s| {
            s.on_event(Event::Depth(48, 0));
            s.page = Page::Calibration;
            s.on_event(Event::Calibration(Stage::Bottom));
            s.on_event(Event::Presses(Box::new(std::array::from_fn(|i| (i < 50) as u8))));
        }),
        ("11-proprio-atuacao", |s| {
            s.on_event(Event::Calibration(Stage::Cancelled));
            s.page = Page::Actuation;
            s.selected[48] = true;
            s.on_event(Event::Depth(48, 4000));
        }),
        ("12-proprio-geral", |s| {
            let settings = Box::new(Settings::default());
            s.on_event(Event::Backup(Backup { path: "perfil1-2026-12-24-203116utc.csv".into(), settings }));
            s.page = Page::General;
        }),
        ("13-firmware", |s| {
            s.on_event(Event::Connected(Box::new(Snapshot::example(Settings::default()))));
            s.writer = Some(Writer::channel().0);
            s.page = Page::Firmware;
        }),
        ("14-firmware-aviso", |s| {
            s.update = Update::Confirm { image: device::update::Image::own(), left: 11 };
            s.checked = Some(Ok(0x0503));
        }),
        ("14b-firmware-outra-placa", |s| s.checked = Some(Err(UpdateError::OtherBoard))),
        ("14c-firmware-pronto-para-apagar", |s| {
            s.update = Update::Confirm { image: device::update::Image::own(), left: 0 };
            s.checked = Some(Ok(0x0503));
        }),
        ("15-firmware-gravando", |s| s.on_event(Event::Updating(Step::Sending, 0.45))),
        ("16-firmware-pronto", |s| s.on_event(Event::Updated(device::update::Target::Own, Ok(())))),
        ("06-planejada", |s| s.go(Page::Advanced)),
        ("17-luz-akko", |s| s.go(Page::Rgb)),
        ("17b-luz", |s| {
            s.update = Update::Idle;
            s.on_event(Event::Connected(Box::new(Snapshot::example_own(Settings::default()))));
            s.go(Page::Rgb);
        }),
        ("17c-luz-cor", |s| {
            s.choose_color([128, 0, 255]);
            s.choose_brightness(80);
        }),
        ("17d-luz-clara", |s| s.choose_color([255, 214, 153])),
    ];
    // Com `TAC75_TECLADO=1`, mostra os valores do teclado conectado.
    let keyboard: [(&str, fn(&mut Studio)); 8] = [
        ("k1-rapidas", |s| s.page = Page::Quick),
        ("k2-atuacao", |s| {
            s.page = Page::Actuation;
            let d = KEYS.iter().position(|k| k.label == "D").unwrap();
            s.selected[d] = true;
            s.on_event(Event::Depth(d, 3300));
        }),
        ("k3-rapid", |s| s.page = Page::Rapid),
        ("k4-geral", |s| s.page = Page::General),
        ("k5-perfis", |s| s.page = Page::Profiles),
        ("k6-remapear-fn", |s| (s.page, s.layer) = (Page::Remap, Layer::Fn)),
        ("k7-calibrar", |s| s.page = Page::Calibration),
        ("k8-calibrar-aviso", |s| s.calibration = Calibration::Confirm),
    ];
    // Com `TAC75_GRAVAR=1`, também muda a tecla Insert e desfaz.
    let write: [(&str, fn(&mut Studio)); 5] = [
        ("g1-gravando", |s| {
            s.page = Page::Actuation;
            s.selected = std::array::from_fn(|i| KEYS[i].label == "Ins");
            s.change_selected(|k| k.actuation = 1200);
        }),
        ("espera", |_| std::thread::sleep(Duration::from_millis(2500))),
        ("g2-gravado", |s| s.page = Page::General),
        ("g3-desfazendo", |s| s.undo()),
        ("espera", |_| std::thread::sleep(Duration::from_millis(2500))),
    ];
    let live = std::env::var_os("TAC75_TECLADO").is_some();
    if live {
        let _ = window.update(cx, |s, _, cx| s.connect(device::spawn(device::Usb::default()), cx));
        cx.background_executor().timer(Duration::from_secs(2)).await;
    }
    let scenes: Vec<(&str, fn(&mut Studio))> = match (live, std::env::var_os("TAC75_GRAVAR")) {
        (true, Some(_)) => write.to_vec(),
        (true, None) => keyboard.to_vec(),
        (false, _) => scenes.to_vec(),
    };
    let chosen = std::env::var("TAC75_TAMANHO").ok();
    let (width, height) = chosen
        .and_then(|size| size.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or((1440., 900.));
    // Uma janela que nunca apareceu ainda não tem tamanho.
    let _ = window.update(cx, |_, window, _| window.resize(gpui::size(px(width), px(height))));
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
        let image = cx
            .update_window(window.into(), |_, window, cx| {
                // Com a janela encoberta, o sistema não pede quadros novos.
                window.draw(cx).clear(cx);
                window.render_to_image()
            })
            .expect("janela aberta");
        match image.map(|i| i.save(dir.join(format!("{name}.png")))) {
            Ok(Ok(())) => {}
            other => eprintln!("{name}: {other:?}"),
        }
    }
    cx.update(|cx| cx.quit());
}
