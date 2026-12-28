//! O que a tarefa precisa de um teclado, seja qual for o firmware.

use std::time::Duration;

use model::{Light, Settings, Um, KEYS};
use proto_akko::ProfileIndex;

use crate::{LinkError, Snapshot};

#[derive(Clone, Debug, PartialEq)]
pub enum KeyEvent {
    /// Índice em `KEYS` e profundidade.
    Depth(usize, Um),
    /// Apertos completos de cada tecla na calibração.
    Presses(Box<[u8; KEYS.len()]>),
    /// O teclado encerrou a calibração sozinho, sem salvar.
    CalibrationEnded,
    /// O perfil ou os ajustes mudaram: os valores lidos envelheceram.
    Changed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Calibrate {
    /// Começa a medir o repouso.
    Rest,
    /// Termina o repouso e começa a medir o fundo.
    Bottom,
    Save,
    /// Descarta, se o firmware souber. O da Akko só sabe salvar.
    Cancel,
}

pub trait Keyboard {
    /// `None` quando alguma resposta não é a do comando enviado.
    fn read_once(&mut self) -> Result<Option<Snapshot>, LinkError>;

    /// As respostas podem vir trocadas: só vale com duas leituras iguais.
    fn needs_two_reads(&self) -> bool;

    /// Espera antes de reler quando o valor não é o esperado.
    fn settle(&self) -> Duration;

    /// Envia uma vez o que falta para ir de `now` a `target`, e espera salvar.
    fn send_changes(&mut self, now: &Snapshot, target: &Settings) -> Result<(), LinkError>;

    fn select_profile(&mut self, profile: ProfileIndex) -> Result<(), LinkError>;

    /// Muda a luz. `None` se o firmware não tiver, ou não aceitar. Sem `save`, a
    /// cor vale até desligar.
    fn set_light(&mut self, light: Light, save: bool) -> Result<Option<Light>, LinkError>;

    /// `None` se o firmware não souber aprender o fundo, ou não aceitar.
    fn set_auto_calibration(&mut self, on: bool) -> Result<Option<bool>, LinkError>;

    /// Chamado uma vez, depois da primeira leitura boa.
    fn begin(&mut self) -> Result<(), LinkError>;

    fn end(&mut self) -> Result<(), LinkError>;

    /// Quanto tempo medir o repouso. Zero quando o firmware faz isso ao ligar.
    fn rest_time(&self) -> Duration;

    fn calibrate(&mut self, step: Calibrate) -> Result<(), LinkError>;

    /// Espera pouco tempo por uma novidade.
    fn next_event(&mut self, known: &Snapshot) -> Result<Option<KeyEvent>, LinkError>;
}
