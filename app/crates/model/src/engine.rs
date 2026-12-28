//! Regra de acionamento do firmware novo.
//!
//! As deadzones limitam a posição antes do Rapid Trigger, sem exceção por
//! velocidade.

use crate::{KeySettings, Um};

/// A tecla aciona no ponto de atuação e só volta ao repouso um pouco acima dele.
/// Com um ponto só, um dedo tremendo ali vira vários toques.
const REST_GAP: Um = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Idle,
    Down,
    Up,
}

#[derive(Clone, Debug)]
pub struct KeyEngine {
    phase: Phase,
    extremum: Um,
}

impl Default for KeyEngine {
    fn default() -> Self {
        KeyEngine { phase: Phase::Idle, extremum: 0 }
    }
}

impl KeyEngine {
    pub fn is_pressed(&self) -> bool {
        self.phase == Phase::Down
    }

    /// Processa uma leitura e diz se a tecla está acionada.
    pub fn update(&mut self, depth: Um, s: &KeySettings, travel: Um) -> bool {
        let pos = depth.min(travel.saturating_sub(s.bottom_deadzone));
        let acts = pos > s.actuation && pos > s.top_deadzone;
        let point = s.actuation - REST_GAP.min(s.actuation / 2);
        let reset = if s.rapid_trigger && s.continuous { point.min(s.top_deadzone) } else { point };
        let release = if s.split { s.release } else { s.press };
        match self.phase {
            Phase::Idle if acts => self.go(Phase::Down, pos),
            Phase::Idle => {}
            _ if pos <= reset => self.go(Phase::Idle, pos),
            _ if !s.rapid_trigger => {}
            Phase::Down if pos.saturating_add(release) < self.extremum => self.go(Phase::Up, pos),
            Phase::Down => self.extremum = self.extremum.max(pos),
            Phase::Up if self.extremum.saturating_add(s.press) < pos && (s.continuous || acts) => {
                self.go(Phase::Down, pos)
            }
            Phase::Up => self.extremum = self.extremum.min(pos),
        }
        self.is_pressed()
    }

    fn go(&mut self, phase: Phase, pos: Um) {
        self.phase = phase;
        self.extremum = pos;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRAVEL: Um = 4000;

    fn rt() -> KeySettings {
        KeySettings {
            actuation: 400,
            rapid_trigger: true,
            press: 200,
            release: 200,
            bottom_deadzone: 300,
            ..Default::default()
        }
    }

    /// Percorre de `a` até `b` e devolve onde a tecla soltou, se soltou.
    fn ramp(e: &mut KeyEngine, s: &KeySettings, a: i32, b: i32, steps: i32) -> Option<Um> {
        let mut released = None;
        for i in 0..=steps {
            let d = (a + (b - a) * i / steps) as Um;
            let was = e.is_pressed();
            if was && !e.update(d, s, TRAVEL) {
                released.get_or_insert(d);
            } else if !was {
                e.update(d, s, TRAVEL);
            }
        }
        released
    }

    #[test]
    fn mesma_soltura_em_qualquer_velocidade() {
        for steps in [5, 40, 2000] {
            let mut e = KeyEngine::default();
            ramp(&mut e, &rt(), 0, 4000, steps);
            assert!(e.is_pressed());
            assert_eq!(ramp(&mut e, &rt(), 4000, 3000, 1000), Some(3499), "{steps} passos");
        }
    }

    #[test]
    fn oscilar_dentro_da_deadzone_nao_solta() {
        let mut e = KeyEngine::default();
        ramp(&mut e, &rt(), 0, 4000, 40);
        for _ in 0..100 {
            assert_eq!(ramp(&mut e, &rt(), 4000, 3750, 20), None);
            assert_eq!(ramp(&mut e, &rt(), 3750, 4000, 20), None);
        }
    }

    #[test]
    fn continuo_so_termina_no_topo() {
        let s = KeySettings { continuous: true, ..rt() };
        let mut e = KeyEngine::default();
        ramp(&mut e, &s, 0, 3000, 30);
        ramp(&mut e, &s, 3000, 100, 30);
        assert!(!e.is_pressed());
        ramp(&mut e, &s, 100, 350, 30);
        assert!(e.is_pressed(), "reativa abaixo do ponto de atuação");
        let mut e = KeyEngine::default();
        ramp(&mut e, &rt(), 0, 3000, 30);
        ramp(&mut e, &rt(), 3000, 100, 30);
        ramp(&mut e, &rt(), 100, 350, 30);
        assert!(!e.is_pressed(), "sem contínuo, precisa passar da atuação");
    }

    #[test]
    fn deadzone_de_cima_ignora_toque_leve() {
        let s = KeySettings { actuation: 100, top_deadzone: 300, ..rt() };
        let mut e = KeyEngine::default();
        assert!(!e.update(300, &s, TRAVEL));
        assert!(e.update(301, &s, TRAVEL));
    }

    /// Apertos reais da tecla D. O firmware original soltou dentro da zona.
    #[test]
    fn medicoes_reais_nunca_soltam_na_deadzone() {
        let runs = [
            include_str!("../../../../tac75-specs/dados/medicao-1-tecla-D.csv"),
            include_str!("../../../../tac75-specs/dados/medicao-2-teclas-D-e-B.csv"),
        ];
        const NOMINAL: Um = 3500;
        let mut releases = 0;
        for run in runs {
            let mut e = KeyEngine::default();
            for line in run.lines() {
                let f: Vec<&str> = line.split(',').collect();
                if f[1] != "z" || f[3].trim() != "1" {
                    continue;
                }
                let depth = f[2].parse::<Um>().unwrap() * 5;
                let was = e.is_pressed();
                if was && !e.update(depth, &rt(), NOMINAL) {
                    releases += 1;
                    assert!(depth < NOMINAL - 300, "soltou em {depth}");
                } else if !was {
                    e.update(depth, &rt(), NOMINAL);
                }
            }
        }
        assert_eq!(releases, 9);
    }
}
