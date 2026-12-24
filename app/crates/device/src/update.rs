//! Troca o firmware pelo USB, com o bootloader original do teclado.
//!
//! O caminho e as garantias estão em `tac75-specs/05-gravacao-e-recuperacao.md`.
//! Depois de entrar em atualização, o firmware antigo já foi apagado. Se algo
//! falhar dali em diante, o teclado continua em atualização e dá para repetir.

use std::{
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

use proto_hmk::Request;
use sha2::{Digest, Sha256};

use crate::{backup, Exchange, LinkError};

const BLOCK: usize = 64;
const HEADER: &[u8] = b"AT32F405 8KMKB";
/// Onde começa, na imagem oficial, a parte que o bootloader recebe.
const OFFICIAL_START: usize = 0x5000;
const OFFICIAL_SHA256: &str = "2e188151b6025aac685855c6088959fa3d9c9058d9055bfb07a92c380b68f306";
/// Entre blocos. O bootloader grava 64 bytes na flash nesse meio-tempo.
const BLOCK_DELAY: Duration = Duration::from_millis(10);
const ATTEMPTS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Own,
    /// A 5.02, última versão que a Akko publicou para este teclado.
    Official,
}

#[derive(Clone)]
pub struct Image {
    target: Target,
    blocks: Vec<[u8; BLOCK]>,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Image({:?}, {} blocos)", self.target, self.blocks.len())
    }
}

impl Image {
    /// O firmware próprio que vem com o app.
    /// Versão do firmware que vem com o app.
    pub const OWN_VERSION: u16 = 0x0104;

    pub fn own() -> Self {
        let bytes = include_bytes!("../../../../firmware/pronto/tac75he.bin");
        Self::new(Target::Own, bytes).expect("a imagem que vem com o app é válida")
    }

    /// O arquivo oficial da 5.02. Só aceita exatamente ele.
    pub fn official(file: &[u8]) -> Option<Self> {
        let hash: String = Sha256::digest(file).iter().map(|b| format!("{b:02x}")).collect();
        (hash == OFFICIAL_SHA256).then(|| Self::new(Target::Official, &file[OFFICIAL_START..]))?
    }

    fn new(target: Target, bytes: &[u8]) -> Option<Self> {
        if !bytes.starts_with(HEADER) || bytes.len() > 0x23000 {
            return None;
        }
        let blocks = bytes
            .chunks(BLOCK)
            .map(|chunk| {
                let mut block = [0xFF; BLOCK];
                block[..chunk.len()].copy_from_slice(chunk);
                block
            })
            .collect();
        Some(Image { target, blocks })
    }

    pub fn target(&self) -> Target {
        self.target
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Copiando ajustes e calibração para o PC.
    Saving,
    /// Reiniciando em modo de atualização.
    Entering,
    /// Enviando o firmware.
    Sending,
    /// Esperando o teclado voltar.
    Restarting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateError {
    /// Outro programa fala com o teclado. Nada foi mudado.
    Busy,
    /// Nenhum teclado, ou mais de um. Nada foi mudado.
    NotAlone,
    /// Não deu para copiar os ajustes. Nada foi mudado.
    Backup,
    /// Os sensores não estão onde este firmware espera. Nada foi mudado.
    OtherBoard,
    /// O teclado não entrou em atualização.
    NotEntered,
    /// A gravação falhou. O teclado continua em atualização.
    Transfer,
    /// O teclado não voltou depois de gravar.
    NotBack,
    /// Voltou, mas os sensores não batem. O firmware não foi aprovado.
    WrongBoard,
}

pub trait BootLink {
    fn send(&mut self, packet: &[u8; BLOCK]) -> Result<(), LinkError>;
    fn reply(&mut self) -> Result<[u8; BLOCK], LinkError>;
}

/// Teclado com o firmware da Akko, só com o que a troca precisa.
pub trait Stock {
    /// Memória de ajustes, a partir de `STOCK_MEMORY`.
    fn memory(&mut self) -> Result<Vec<u8>, LinkError>;
    /// Apaga ajustes e perfis, e reinicia em atualização.
    fn enter_update(&mut self) -> Result<(), LinkError>;
}

pub const STOCK_MEMORY: usize = 0x0802_8800;
const STOCK_REST: usize = 0x0803_2000;

pub enum Found {
    Nothing,
    Several,
    Stock(Box<dyn Stock>),
    Own(Box<dyn Exchange>),
    Updating(Box<dyn BootLink>),
}

/// Encontra o teclado em qualquer estado.
pub trait Finder {
    fn find(&mut self) -> Result<Found, LinkError>;
    /// Há outro programa que pode mexer no teclado durante a troca.
    fn is_busy(&mut self) -> bool;
}

pub fn install(
    finder: &mut dyn Finder,
    image: &Image,
    copies: &Path,
    mut progress: impl FnMut(Step, f32),
) -> Result<(), UpdateError> {
    if finder.is_busy() {
        return Err(UpdateError::Busy);
    }
    match finder.find().map_err(|_| UpdateError::NotAlone)? {
        Found::Nothing | Found::Several => return Err(UpdateError::NotAlone),
        Found::Updating(_) => {}
        Found::Stock(mut keyboard) => {
            progress(Step::Saving, 0.);
            let memory = keyboard.memory().map_err(|_| UpdateError::Backup)?;
            if !stock_board_matches(&memory) {
                return Err(UpdateError::OtherBoard);
            }
            backup::save_memory(copies, &memory).map_err(|_| UpdateError::Backup)?;
            progress(Step::Entering, 0.);
            // O teclado reinicia antes de responder: o erro aqui não diz nada.
            let _ = keyboard.enter_update();
        }
        Found::Own(mut keyboard) => {
            progress(Step::Entering, 0.);
            let _ = keyboard.exchange(&Request::UpdateMode);
        }
    }

    let mut sent = false;
    for _ in 0..ATTEMPTS {
        let entered = wait_for(finder, Duration::from_secs(25), |found| match found {
            Found::Updating(link) => Some(link),
            _ => None,
        });
        let Some(mut link) = entered else {
            return Err(if sent { UpdateError::Transfer } else { UpdateError::NotEntered });
        };
        sent = true;
        progress(Step::Sending, 0.);
        if transfer(link.as_mut(), image, |ratio| progress(Step::Sending, ratio)).is_ok() {
            progress(Step::Restarting, 0.);
            drop(link);
            return check(finder, image.target);
        }
        // Dois segundos sem pacotes, e o bootloader recomeça do zero.
        drop(link);
        sleep(finder_pause());
    }
    Err(UpdateError::Transfer)
}

fn finder_pause() -> Duration {
    Duration::from_millis(if cfg!(test) { 10 } else { 3000 })
}

fn wait_for<T>(finder: &mut dyn Finder, limit: Duration, pick: impl Fn(Found) -> Option<T>) -> Option<T> {
    let start = Instant::now();
    loop {
        if let Some(found) = finder.find().ok().and_then(&pick) {
            return Some(found);
        }
        if start.elapsed() > limit {
            return None;
        }
        sleep(Duration::from_millis(if cfg!(test) { 5 } else { 250 }));
    }
}

fn frame(kind: u8, count: u16, value: u32) -> [u8; BLOCK] {
    let mut packet = [0; BLOCK];
    packet[..2].copy_from_slice(&[0xBA, kind]);
    packet[2..4].copy_from_slice(&count.to_le_bytes());
    packet[4..7].copy_from_slice(&value.to_le_bytes()[..3]);
    packet
}

fn transfer(link: &mut dyn BootLink, image: &Image, mut progress: impl FnMut(f32)) -> Result<(), LinkError> {
    let count = image.blocks.len();
    let answer = |link: &mut dyn BootLink, kind: u8| -> Result<[u8; BLOCK], LinkError> {
        sleep(BLOCK_DELAY * 10);
        let reply = link.reply()?;
        let expected = [0xAB, kind, count as u8, (count >> 8) as u8];
        if reply[..4] == expected {
            Ok(reply)
        } else {
            Err(LinkError::Lost)
        }
    };
    link.send(&frame(0xC0, count as u16, (count * BLOCK) as u32))?;
    answer(link, 0xC0)?;
    for (i, block) in image.blocks.iter().enumerate() {
        link.send(block)?;
        sleep(BLOCK_DELAY);
        progress((i + 1) as f32 / count as f32);
    }
    let sum = image.blocks.iter().flatten().fold(0u32, |sum, b| sum + *b as u32);
    link.send(&frame(0xC2, count as u16, sum & 0xFF_FFFF))?;
    // O bootloader releu cada bloco da flash e conferiu a soma.
    if answer(link, 0xC2)?[4] == 0x55 {
        Ok(())
    } else {
        Err(LinkError::Lost)
    }
}

/// O teclado voltou com o firmware certo, e a placa é a que ele espera?
fn check(finder: &mut dyn Finder, target: Target) -> Result<(), UpdateError> {
    let limit = Duration::from_secs(25);
    if target == Target::Official {
        let back = wait_for(finder, limit, |found| matches!(found, Found::Stock(_)).then_some(()));
        return back.ok_or(UpdateError::NotBack);
    }
    let back = wait_for(finder, limit, |found| match found {
        Found::Own(link) => Some(link),
        _ => None,
    });
    let mut keyboard = back.ok_or(UpdateError::NotBack)?;
    match approve(keyboard.as_mut()) {
        Ok(true) => Ok(()),
        Ok(false) => Err(UpdateError::WrongBoard),
        Err(_) => Err(UpdateError::NotBack),
    }
}

/// Aprova o firmware se os sensores estiverem onde ele espera. Sem aprovação,
/// ele volta sozinho para atualização depois de 3 partidas.
pub(crate) fn approve<X: Exchange + ?Sized>(keyboard: &mut X) -> Result<bool, LinkError> {
    let mut sensors = Vec::new();
    while sensors.len() < proto_hmk::POSITIONS {
        let reply = keyboard.exchange(&Request::Sensors { from: sensors.len() as u8 })?;
        sensors.extend(proto_hmk::sensors(&reply));
    }
    if !proto_hmk::board_matches(&sensors[..proto_hmk::POSITIONS]) {
        return Ok(false);
    }
    let request = Request::Confirm;
    let reply = keyboard.exchange(&request)?;
    Ok(request.accepted(&reply))
}

/// A mesma conferência, antes de apagar qualquer coisa: a tabela de repouso da
/// Akko tem zero nas 7 posições sem tecla.
pub fn stock_board_matches(memory: &[u8]) -> bool {
    let at = STOCK_REST - STOCK_MEMORY;
    let Some(table) = memory.get(at..at + 252) else { return false };
    let rest: Vec<u16> = table.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    let sensors: Vec<u16> =
        (0..proto_hmk::POSITIONS).map(|p| 4095u16.saturating_sub(rest[p % 15 * 6 + p / 15])).collect();
    proto_hmk::board_matches(&sensors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imagem_que_vem_com_o_app() {
        let image = Image::own();
        assert!(image.blocks[0].starts_with(HEADER));
        assert!(image.blocks.len() * BLOCK <= 0x20800);
        let bytes = image.blocks.concat();
        assert!(bytes.windows(8).any(|w| w == b"TAC75HE\0"));
        assert!(Image::official(&bytes).is_none(), "só o arquivo oficial exato serve para a volta");
    }

    #[test]
    fn placa_diferente_e_recusada_antes_de_apagar() {
        let csv = include_str!("../../../../tac75-specs/dados/calibracao-lida-2026-12-24.csv");
        let mut memory = vec![0; 96_256];
        let at = STOCK_REST - STOCK_MEMORY;
        for line in csv.lines().skip(1) {
            let f: Vec<usize> = line.split(',').map(|v| v.parse().unwrap()).collect();
            memory[at + 2 * f[1]..][..2].copy_from_slice(&(f[2] as u16).to_le_bytes());
        }
        assert!(stock_board_matches(&memory), "a placa do usuário");
        // Duas colunas trocadas mudam os vazios de lugar.
        let (a, b) = (memory[at + 12..at + 24].to_vec(), memory[at + 24..at + 36].to_vec());
        memory[at + 12..at + 24].copy_from_slice(&b);
        memory[at + 24..at + 36].copy_from_slice(&a);
        assert!(!stock_board_matches(&memory));
        assert!(!stock_board_matches(&[]));
    }
}
