//! Troca o firmware pelo USB, com o bootloader original do teclado.
//!
//! O caminho e as garantias estão em `tac75-specs/05-gravacao-e-recuperacao.md`.
//! Depois de entrar em atualização, o firmware antigo já foi apagado. Se algo
//! falhar dali em diante, o teclado continua em atualização e dá para repetir.

use std::{
    fs,
    io::Read,
    ops::Range,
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
/// Versões da Akko em que a memória foi conferida. Outra pode ser de uma placa
/// diferente.
const KNOWN_STOCK: [u16; 2] = [0x0502, 0x0503];
/// A 5.02, guardada no PC antes de apagar o firmware original.
const RESCUE: &str = "akko-5.02.bin";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Own,
    /// A 5.02, última versão que a Akko publicou para este teclado.
    Official,
}

#[derive(Clone, PartialEq)]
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
    /// Versão do firmware que vem com o app.
    pub const OWN_VERSION: u16 = 0x0110;

    pub fn own() -> Self {
        let bytes = include_bytes!("../../../../firmware/pronto/tac75he.bin");
        Self::new(Target::Own, bytes).expect("a imagem que vem com o app é válida")
    }

    /// O arquivo oficial da 5.02, compactado ou não. Só aceita exatamente ele.
    pub fn official(file: &[u8]) -> Option<Self> {
        Self::new(Target::Official, &unpack(file)?[OFFICIAL_START..])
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

/// A 5.02 inteira, a partir do arquivo ou do que o servidor da Akko manda.
fn unpack(file: &[u8]) -> Option<Vec<u8>> {
    let right = |bytes: &[u8]| {
        let hash: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
        hash == OFFICIAL_SHA256
    };
    if right(file) {
        return Some(file.to_vec());
    }
    let mut bytes = Vec::new();
    flate2::read::DeflateDecoder::new(file).take(1 << 20).read_to_end(&mut bytes).ok()?;
    right(&bytes).then_some(bytes)
}

/// A 5.02 guardada no PC ou, na primeira vez, baixada do servidor da Akko.
pub fn official(finder: &mut dyn Finder, copies: &Path) -> Option<Image> {
    let kept = copies.join(RESCUE);
    if let Some(image) = fs::read(&kept).ok().and_then(|file| Image::official(&file)) {
        return Some(image);
    }
    keep_official(copies, &finder.official()?)
}

/// Guarda a 5.02 para quando não houver internet. `None` se não for ela, ou se
/// não der para guardar.
pub fn keep_official(copies: &Path, file: &[u8]) -> Option<Image> {
    let (kept, bytes) = (copies.join(RESCUE), unpack(file)?);
    fs::create_dir_all(copies).ok()?;
    fs::write(&kept, &bytes).ok()?;
    Image::official(&fs::read(&kept).ok()?)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Guardando a 5.02 da Akko no PC, para poder voltar.
    Rescue,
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
    /// Uma versão da Akko em que a memória não foi conferida. Nada foi mudado.
    OtherVersion(u16),
    /// Em atualização o teclado não diz o modelo, e ninguém confirmou qual é.
    /// Nada foi mudado.
    Unverified,
    /// Sem a 5.02 no PC não há como voltar. Nada foi mudado.
    NoRescue,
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
    /// Versão do firmware. Só responde quem tem o ID do TAC75 HE.
    fn version(&mut self) -> Result<u16, LinkError>;
    /// Lê a flash, de `STOCK_MEMORY` até `FLASH_END`.
    fn read(&mut self, range: Range<usize>) -> Result<Vec<u8>, LinkError>;
    /// Apaga ajustes e perfis, e reinicia em atualização.
    fn enter_update(&mut self) -> Result<(), LinkError>;
}

pub const STOCK_MEMORY: usize = 0x0802_8800;
pub const FLASH_END: usize = 0x0804_0000;
/// Calibração da Akko: o repouso e o fundo de cada posição, em duas páginas.
const STOCK_REST: usize = 0x0803_2000;
const STOCK_BOTTOM: usize = 0x0803_2800;
const STOCK_PAGE: usize = 0x800;
/// Posições nas tabelas da Akko, com e sem tecla.
const STOCK_SLOTS: usize = 126;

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
    /// Baixa a 5.02 do servidor da Akko.
    fn official(&mut self) -> Option<Vec<u8>>;
}

/// É o teclado exato deste firmware? Só lê. Vale antes de apagar a Akko.
fn verify(keyboard: &mut dyn Stock) -> Result<u16, UpdateError> {
    let lost = |_| UpdateError::NotAlone;
    let version = keyboard.version().map_err(lost)?;
    if !KNOWN_STOCK.contains(&version) {
        return Err(UpdateError::OtherVersion(version));
    }
    let rest = keyboard.read(STOCK_REST..STOCK_REST + STOCK_PAGE).map_err(lost)?;
    let bottom = keyboard.read(STOCK_BOTTOM..STOCK_BOTTOM + STOCK_PAGE).map_err(lost)?;
    if stock_board_matches(&rest, &bottom) {
        Ok(version)
    } else {
        Err(UpdateError::OtherBoard)
    }
}

/// A conferência de antes de instalar, para mostrar na tela. Devolve a versão da
/// Akko que está no teclado.
pub fn check_stock(finder: &mut dyn Finder) -> Result<u16, UpdateError> {
    match finder.find().map_err(|_| UpdateError::NotAlone)? {
        Found::Stock(mut keyboard) => verify(keyboard.as_mut()),
        Found::Updating(_) => Err(UpdateError::Unverified),
        _ => Err(UpdateError::NotAlone),
    }
}

pub fn install(
    finder: &mut dyn Finder,
    image: &Image,
    copies: &Path,
    // O usuário confirmou que o teclado em atualização é o TAC75 HE.
    sure: bool,
    mut progress: impl FnMut(Step, f32),
) -> Result<(), UpdateError> {
    if finder.is_busy() {
        return Err(UpdateError::Busy);
    }
    match finder.find().map_err(|_| UpdateError::NotAlone)? {
        Found::Nothing | Found::Several => return Err(UpdateError::NotAlone),
        // Dezenas de teclados de outras marcas aparecem iguais neste estado.
        Found::Updating(_) if !sure => return Err(UpdateError::Unverified),
        Found::Updating(_) => {}
        Found::Stock(mut keyboard) => {
            verify(keyboard.as_mut())?;
            progress(Step::Rescue, 0.);
            official(finder, copies).ok_or(UpdateError::NoRescue)?;
            progress(Step::Saving, 0.);
            let memory = keyboard.read(STOCK_MEMORY..FLASH_END).map_err(|_| UpdateError::Backup)?;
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

/// A calibração da Akko mostra onde há tecla. Confere as 126 posições: as 83
/// teclas com leitura de tecla solta, o fundo abaixo dela, e as outras vazias.
fn stock_board_matches(rest: &[u8], bottom: &[u8]) -> bool {
    const MARK: [u8; 4] = [0x00, 0x01, 0x55, 0xAA];
    const EMPTY: (u16, u16) = (0, 0xFE0C);
    if rest.len() != STOCK_PAGE || bottom.len() != STOCK_PAGE || !rest.ends_with(&MARK) || !bottom.ends_with(&MARK) {
        return false;
    }
    let at = |table: &[u8], slot: usize| u16::from_le_bytes([table[2 * slot], table[2 * slot + 1]]);
    (0..STOCK_SLOTS).all(|slot| {
        let (up, down) = (at(rest, slot), at(bottom, slot));
        if model::KEYS.iter().any(|key| key.slot as usize == slot) {
            // No teclado do autor: repouso de 2598 a 3020, e o fundo de 673 a 989
            // abaixo. Uma tecla nunca calibrada até o fundo fica com o valor vazio.
            (2200..=3400).contains(&up) && (down == EMPTY.1 || (300..=1700).contains(&up.saturating_sub(down)))
        } else {
            (up, down) == EMPTY
        }
    })
}

#[cfg(test)]
pub(crate) mod tests {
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

    /// As duas páginas de calibração do teclado do autor.
    pub(crate) fn author_tables() -> (Vec<u8>, Vec<u8>) {
        let csv = include_str!("../../../../tac75-specs/dados/calibracao-lida-2026-12-24.csv");
        let (mut rest, mut bottom) = (vec![0; STOCK_PAGE], vec![0; STOCK_PAGE]);
        bottom[..2 * STOCK_SLOTS].copy_from_slice(&0xFE0Cu16.to_le_bytes().repeat(STOCK_SLOTS));
        for line in csv.lines().skip(1) {
            let f: Vec<usize> = line.split(',').map(|v| v.parse().unwrap()).collect();
            rest[2 * f[1]..][..2].copy_from_slice(&(f[2] as u16).to_le_bytes());
            bottom[2 * f[1]..][..2].copy_from_slice(&(f[3] as u16).to_le_bytes());
        }
        for page in [&mut rest, &mut bottom] {
            page[STOCK_PAGE - 4..].copy_from_slice(&[0, 1, 0x55, 0xAA]);
        }
        (rest, bottom)
    }

    #[test]
    fn placa_diferente_e_recusada_antes_de_apagar() {
        let (rest, bottom) = author_tables();
        assert!(stock_board_matches(&rest, &bottom), "a placa do autor");
        let refused = |change: &dyn Fn(&mut Vec<u8>, &mut Vec<u8>)| {
            let (mut rest, mut bottom) = (rest.clone(), bottom.clone());
            change(&mut rest, &mut bottom);
            !stock_board_matches(&rest, &bottom)
        };
        let empty = (0..STOCK_SLOTS).filter(|s| model::KEYS.iter().all(|k| k.slot as usize != *s));
        for slot in empty {
            assert!(refused(&|rest, _| rest[2 * slot + 1] = 11), "tecla a mais na posição {slot}");
        }
        for key in model::KEYS.iter() {
            let slot = key.slot as usize;
            assert!(refused(&|rest, _| rest[2 * slot..][..2].fill(0)), "falta a tecla {}", key.label);
            assert!(refused(&|rest, bottom| rest[2 * slot..][..2].copy_from_slice(&bottom[2 * slot..][..2])));
        }
        assert!(refused(&|rest, _| *rest.last_mut().unwrap() = 0), "sem a marca");
        assert!(refused(&|_, bottom| bottom[STOCK_PAGE - 2] = 0));
        assert!(refused(&|rest, _| rest.truncate(252)));
        assert!(refused(&|rest, bottom| (rest.fill(0xFF), bottom.fill(0xFF)).0));
        // Uma tecla que nunca foi calibrada até o fundo não impede.
        let first = 2 * model::KEYS[0].slot as usize;
        assert!(!refused(&|_, bottom| bottom[first..][..2].copy_from_slice(&0xFE0Cu16.to_le_bytes())));
    }
}
