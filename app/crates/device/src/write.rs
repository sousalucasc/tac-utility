//! Gravação com conferência antes e depois.

use std::path::Path;

use model::Settings;

use crate::{
    backup::{self, Backup},
    Keyboard, Problem, Snapshot,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteError {
    /// O teclado mudou por fora desde a última leitura. Nada foi gravado.
    Conflict,
    /// Não deu para salvar a cópia. Nada foi gravado.
    Backup,
    /// Algum valor está fora do que o teclado aceita. Nada foi gravado.
    Invalid,
    /// O teclado ficou com valores diferentes dos pedidos.
    Mismatch { restored: bool },
}

pub enum Outcome {
    Done(Snapshot),
    Rejected(WriteError, Snapshot),
}

/// Outro programa pode fazer um pacote se perder. Reenvia o que faltou antes
/// de desistir. O número conta tentativas seguidas sem nenhum avanço.
const ATTEMPTS: usize = 3;

/// Leva o teclado de `known` até `target`. `backup_dir` é `None` quando o
/// estado atual já tem cópia.
pub fn apply(
    keyboard: &mut impl Keyboard,
    known: &Snapshot,
    target: &Settings,
    backup_dir: Option<&Path>,
    on_backup: impl FnOnce(Backup),
) -> Result<Outcome, Problem> {
    let before = read_expecting(keyboard, &known.settings)?;
    if before.profile != known.profile || !before.matches(&known.settings) {
        return Ok(Outcome::Rejected(WriteError::Conflict, before));
    }
    match before.changes_to(target) {
        None => return Ok(Outcome::Rejected(WriteError::Invalid, before)),
        Some(0) => return Ok(Outcome::Done(before)),
        Some(_) => {}
    }
    if let Some(dir) = backup_dir {
        match backup::save(dir, &before) {
            Ok(backup) => on_backup(backup),
            Err(_) => return Ok(Outcome::Rejected(WriteError::Backup, before)),
        }
    }

    let after = reach(keyboard, before.clone(), target)?;
    if after.matches(target) {
        return Ok(Outcome::Done(after));
    }
    if after.profile != before.profile {
        return Ok(Outcome::Rejected(WriteError::Conflict, after));
    }
    let last = reach(keyboard, after, &before.settings)?;
    let restored = last.matches(&before.settings);
    Ok(Outcome::Rejected(WriteError::Mismatch { restored }, last))
}

/// Envia as diferenças até o teclado chegar em `target` ou parar de avançar.
/// Devolve o estado final lido.
fn reach(keyboard: &mut impl Keyboard, mut now: Snapshot, target: &Settings) -> Result<Snapshot, Problem> {
    let profile = now.profile;
    let (mut failures, mut left) = (0, usize::MAX);
    while failures < ATTEMPTS && now.profile == profile {
        let Some(count) = now.changes_to(target) else { break };
        if count == 0 {
            break;
        }
        failures = if count < left { 0 } else { failures + 1 };
        left = count;
        keyboard.send_changes(&now, target)?;
        now = read_expecting(keyboard, target)?;
    }
    Ok(now)
}

/// Uma leitura basta quando confirma o que já se esperava. Fora isso, espera o
/// teclado sossegar e exige duas leituras iguais.
fn read_expecting(keyboard: &mut impl Keyboard, settings: &Settings) -> Result<Snapshot, Problem> {
    match keyboard.read_once()? {
        Some(now) if now.matches(settings) => Ok(now),
        _ => {
            std::thread::sleep(keyboard.settle());
            Snapshot::read(keyboard)
        }
    }
}
