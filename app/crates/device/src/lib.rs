//! Conversa com o teclado em uma tarefa própria.

mod akko;
pub mod backup;
mod download;
mod keyboard;
mod own;
mod snapshot;
#[cfg(test)]
mod tests;
pub mod update;
mod usb;
#[cfg(test)]
mod virtual_tests;
mod worker;
mod write;

pub use backup::Backup;
pub use keyboard::{Calibrate, KeyEvent, Keyboard};
pub use own::{Exchange, Own};
pub use proto_akko::ProfileIndex;
pub use proto_hmk::{OLD_SWITCHES, PRESSES};
pub use snapshot::{Akko, Firmware, Snapshot, NOMINAL_TRAVEL};
pub use usb::{Usb, UsbKeyboard, UsbLink};
pub use worker::{spawn, Command, Connection, Event, Problem, Stage, Writer};
pub use write::WriteError;

use proto_akko::{KeyboardEvent, Reply, Request};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkError {
    /// Nenhum TAC75 HE.
    NotFound,
    /// O teclado está em modo de atualização, sem firmware.
    Updating,
    /// Outra janela deste app, ou um teste, já está usando o teclado.
    InUse,
    /// Um TAC75 HE com a placa da BY Tech. Por fora é igual, mas fala outra língua.
    OtherController,
    /// Outro teclado da mesma plataforma, com o mesmo USB do TAC75 HE.
    OtherModel,
    /// O cabo saiu ou o Windows recusou o acesso.
    Lost,
}

/// Um teclado com o firmware original. Existe como trait para os testes simularem falhas.
pub trait Link {
    fn query(&mut self, request: Request) -> Result<Reply, LinkError>;
    /// Comando sem resposta.
    fn send(&mut self, request: Request) -> Result<(), LinkError>;
    /// Espera pouco tempo por um evento de profundidade.
    fn next_event(&mut self) -> Result<Option<KeyboardEvent>, LinkError>;
}

pub trait Connector: Send + 'static {
    type Keyboard: Keyboard;
    fn connect(&mut self) -> Result<Self::Keyboard, LinkError>;
    /// Quem troca o firmware, se der para trocar.
    fn finder(&mut self) -> Option<&mut dyn update::Finder> {
        None
    }
}
