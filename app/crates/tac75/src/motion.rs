//! Movimento da interface: curto e com ease-in-out, para mostrar o que mudou sem
//! fazer esperar. O valor muda na hora; só o desenho leva alguns quadros.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    time::{Duration, Instant},
};

use crate::studio::{Field, Page};

/// O que se move na tela até o valor atual, em vez de pular.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Moving {
    Knob(Field),
    /// Interruptor, pelo id.
    Toggle(&'static str),
    /// Profundidade no visualizador da atuação.
    Depth,
    /// Profundidade no cartão "ao vivo".
    Live,
    /// Deadzone no visualizador.
    Zone(Field),
    /// Seleção de uma tecla do desenho.
    Key(usize),
    /// Teclas fora da seleção, apagadas.
    Dim,
    /// Entrada do conteúdo de uma tela.
    Page,
    /// Marca da aba ativa.
    Tab,
    Rail,
    HoverTab(Page),
    HoverRail(usize),
    /// Lista de marcas.
    Menu,
}

impl Moving {
    fn time(self) -> Duration {
        Duration::from_millis(match self {
            Moving::HoverTab(_) | Moving::HoverRail(_) => 90,
            Moving::Toggle(_) | Moving::Key(_) | Moving::Dim | Moving::Menu => 120,
            _ => 160,
        })
    }

    /// Diferença que já não se vê.
    fn close_enough(self) -> f32 {
        match self {
            Moving::Depth | Moving::Live => 2.,
            Moving::Zone(_) => 1.,
            _ => 0.002,
        }
    }

    /// Pertence à tela aberta. Na próxima, começa já no lugar.
    fn is_local(self) -> bool {
        matches!(self, Moving::Knob(_) | Moving::Toggle(_) | Moving::Zone(_) | Moving::Menu)
    }
}

/// Devagar nas pontas e rápido no meio.
fn ease_in_out(t: f32) -> f32 {
    if t < 0.5 {
        4. * t * t * t
    } else {
        1. - (2. - 2. * t).powi(3) / 2.
    }
}

struct Track {
    from: f32,
    to: f32,
    start: Instant,
    shown: f32,
}

pub struct Motion {
    tracks: RefCell<HashMap<Moving, Track>>,
    now: Instant,
    /// Quanto da distância `follow` anda neste quadro.
    step: f32,
    unsettled: Cell<bool>,
    /// Sem movimento: nos testes, nas capturas e se o Windows pedir.
    still: bool,
}

impl Default for Motion {
    fn default() -> Self {
        Self::new(cfg!(any(test, feature = "captura")) || !system_animates())
    }
}

impl Motion {
    /// Tempo para `follow` andar uns 2/3 da distância.
    const PACE: f32 = 0.035;

    fn new(still: bool) -> Self {
        Motion { tracks: RefCell::default(), now: Instant::now(), step: 1., unsettled: Cell::new(false), still }
    }

    /// Com movimento mesmo nos testes.
    #[cfg(test)]
    pub fn moving() -> Self {
        Self::new(false)
    }

    pub fn next_frame(&mut self) {
        self.advance(Instant::now());
    }

    fn advance(&mut self, now: Instant) {
        // Depois de uma pausa, o movimento começa agora, e não quando ela começou.
        let elapsed = if self.unsettled.get() { (now - self.now).as_secs_f32().min(0.05) } else { 0.016 };
        self.now = now;
        self.step = if self.still { 1. } else { 1. - (-elapsed / Self::PACE).exp() };
        self.unsettled.set(false);
    }

    pub fn is_unsettled(&self) -> bool {
        self.unsettled.get()
    }

    /// Vai até `target` em tempo fixo, com ease-in-out. Se o alvo mudar no meio,
    /// segue de onde está.
    pub fn ease(&self, what: Moving, target: f32) -> f32 {
        let mut tracks = self.tracks.borrow_mut();
        let track = tracks.entry(what).or_insert(Track { from: target, to: target, start: self.now, shown: target });
        if track.to != target {
            (track.from, track.to, track.start) = (track.shown, target, self.now);
        }
        let t = (self.now - track.start).as_secs_f32() / what.time().as_secs_f32();
        if self.still || t >= 1. || track.from == track.to {
            (track.from, track.shown) = (track.to, track.to);
        } else {
            track.shown = track.from + (track.to - track.from) * ease_in_out(t);
            self.unsettled.set(true);
        }
        track.shown
    }

    /// Persegue um alvo que não para, como a profundidade de uma tecla.
    pub fn follow(&self, what: Moving, target: f32) -> f32 {
        let shown = self.tracks.borrow().get(&what).map_or(target, |t| t.shown);
        let next = shown + (target - shown) * self.step;
        if (target - next).abs() < what.close_enough() {
            return self.jump(what, target);
        }
        self.unsettled.set(true);
        self.jump(what, next)
    }

    pub fn jump(&self, what: Moving, to: f32) -> f32 {
        self.tracks.borrow_mut().insert(what, Track { from: to, to, start: self.now, shown: to });
        to
    }

    /// Recomeça de `from`, na próxima vez que `ease` for chamado.
    pub fn restart(&self, what: Moving, from: f32) {
        self.jump(what, from);
    }

    pub fn forget(&self, what: Moving) {
        self.tracks.borrow_mut().remove(&what);
    }

    pub fn leave_page(&self) {
        self.tracks.borrow_mut().retain(|what, _| !what.is_local());
    }
}

/// O Windows tem uma opção para desligar animações, em Acessibilidade.
fn system_animates() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut std::ffi::c_void, flags: u32) -> i32;
    }
    const GET_CLIENT_AREA_ANIMATION: u32 = 0x1042;
    let mut on = 1i32;
    // SAFETY: esta consulta escreve um BOOL, de 32 bits, em `value`.
    let read = unsafe { SystemParametersInfoW(GET_CLIENT_AREA_ANIMATION, 0, (&raw mut on).cast(), 0) };
    read == 0 || on != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHAT: Moving = Moving::Toggle("teste");

    /// Avança `ms` e devolve a posição.
    fn at(motion: &mut Motion, ms: u64, target: f32) -> f32 {
        motion.advance(motion.now + Duration::from_millis(ms));
        motion.ease(WHAT, target)
    }

    #[test]
    fn comeca_e_termina_devagar_e_dura_pouco() {
        let mut motion = Motion::new(false);
        assert_eq!(at(&mut motion, 0, 0.), 0., "a primeira vez já aparece no lugar");
        assert!(!motion.is_unsettled());
        at(&mut motion, 16, 1.);
        let steps: Vec<f32> = (0..8).map(|_| at(&mut motion, 15, 1.)).collect();
        let moved: Vec<f32> = steps.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(moved[0] < moved[2] && moved[5] < moved[3], "{steps:?}");
        assert_eq!(steps[7], 1., "120 ms");
        assert!(!motion.is_unsettled(), "parado, não pede mais quadros");
    }

    #[test]
    fn mudar_de_ideia_no_meio_nao_pula() {
        let mut motion = Motion::new(false);
        at(&mut motion, 0, 0.);
        at(&mut motion, 16, 1.);
        let middle = at(&mut motion, 60, 1.);
        let back = at(&mut motion, 1, 0.);
        assert!(middle > 0.3 && (middle - back).abs() < 0.05, "{middle} {back}");
        assert_eq!(at(&mut motion, 200, 0.), 0.);
    }

    #[test]
    fn sem_animacao_vai_direto() {
        let mut motion = Motion::new(true);
        at(&mut motion, 0, 0.);
        assert_eq!(at(&mut motion, 1, 1.), 1.);
        assert_eq!(motion.follow(Moving::Depth, 4000.), 4000.);
        assert!(!motion.is_unsettled());
    }
}
