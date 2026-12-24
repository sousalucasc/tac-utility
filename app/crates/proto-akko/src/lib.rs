//! Pacotes do firmware original do Akko TAC75 HE. Não acessa USB.
//!
//! Só existem aqui comandos de leitura e o que liga o envio da profundidade.
//! Entrar em atualização, apagar flash e restaurar padrões ficam de fora de
//! propósito: ver `plano/1-app.md`.

pub const VID: u16 = 0x3151;
pub const PID: u16 = 0x502D;
/// Dezenas de teclados usam o mesmo VID/PID; só este ID identifica o modelo.
pub const TAC75_HE_ID: u32 = 2782;
/// Posições nas tabelas do firmware, incluindo as sem tecla.
pub const SLOTS: usize = 126;
const PAGE: usize = 64;

pub type Packet = [u8; 65];
pub type Reply = [u8; 64];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Table {
    Actuation = 0x00,
    Release = 0x01,
    RtPress = 0x02,
    RtRelease = 0x03,
    BottomDeadzone = 0x06,
    KeyMode = 0x07,
    TopDeadzone = 0xFB,
    SwitchType = 0xFC,
}

impl Table {
    /// Bytes por tecla. A deadzone de cima usa 1, a de baixo usa 2.
    pub fn width(self) -> usize {
        match self {
            Table::KeyMode | Table::TopDeadzone | Table::SwitchType => 1,
            _ => 2,
        }
    }

    pub fn pages(self) -> u8 {
        (SLOTS * self.width()).div_ceil(PAGE) as u8
    }

    /// Junta as páginas lidas em um valor por posição.
    pub fn decode(self, pages: &[Reply]) -> Result<Vec<u16>, Error> {
        if pages.len() != self.pages() as usize {
            return Err(Error::MissingPages);
        }
        let bytes = pages.concat();
        let values = match self.width() {
            1 => bytes.iter().map(|b| *b as u16).take(SLOTS).collect(),
            _ => bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take(SLOTS).collect(),
        };
        Ok(values)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Identity,
    Profile,
    Options,
    Table {
        table: Table,
        page: u8,
    },
    /// Não altera a configuração, só liga ou desliga os eventos de profundidade.
    DepthEvents(bool),
}

impl Request {
    pub fn encode(self) -> Packet {
        match self {
            Request::Identity => packet(&[0x8F]),
            Request::Profile => packet(&[0x84]),
            Request::Options => packet(&[0x89]),
            Request::Table { table, page } => packet(&[0xE5, table as u8, 1, page]),
            Request::DepthEvents(on) => packet(&[0x1B, on as u8]),
        }
    }
}

/// Report ID 0 na frente e checksum no byte 7 do corpo.
fn packet(body: &[u8]) -> Packet {
    let mut out = [0u8; 65];
    out[1..=body.len()].copy_from_slice(body);
    let sum = out[1..8].iter().fold(0u8, |a, b| a.wrapping_add(*b));
    out[8] = 255 - sum;
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    UnexpectedReply,
    WrongModel(u32),
    MissingPages,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub version: u16,
}

impl Identity {
    /// Recusa qualquer modelo que não seja o TAC75 HE.
    pub fn decode(r: &Reply) -> Result<Self, Error> {
        if r[0] != 0x8F {
            return Err(Error::UnexpectedReply);
        }
        match u32::from_le_bytes([r[1], r[2], r[3], r[4]]) {
            TAC75_HE_ID => Ok(Identity { version: u16::from_le_bytes([r[7], r[8]]) }),
            other => Err(Error::WrongModel(other)),
        }
    }

    pub fn units_per_mm(self) -> u16 {
        match self.version {
            0x500.. => 200,
            0x300.. => 100,
            _ => 10,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DepthEvent {
    pub slot: u8,
    pub raw: u16,
}

impl DepthEvent {
    /// Interpreta um report da interface de eventos, já com o report ID.
    pub fn decode(report: &[u8]) -> Option<Self> {
        match report {
            [0x05, 0x1B, lo, hi, slot, ..] => Some(DepthEvent { slot: *slot, raw: u16::from_le_bytes([*lo, *hi]) }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Respostas reais do teclado, salvas em 24/12/2026.
    const DUMP: &str = include_str!("../../../../tac75-specs/dados/config-lida-2026-12-24.json");

    fn hex(s: &str) -> Reply {
        let mut r = [0u8; 64];
        for (i, b) in r.iter_mut().enumerate() {
            *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap();
        }
        r
    }

    /// Todos os blocos de 128 dígitos hexadecimais depois da chave pedida.
    fn replies(key: &str, count: usize) -> Vec<Reply> {
        let from = DUMP.find(&format!("\"{key}\"")).expect(key) + key.len() + 2;
        DUMP[from..]
            .split('"')
            .filter(|s| s.len() == 128 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .take(count)
            .map(hex)
            .collect()
    }

    fn table(t: Table, key: &str) -> Vec<u16> {
        t.decode(&replies(key, t.pages() as usize)).unwrap()
    }

    #[test]
    fn checksum() {
        let p = Request::Table { table: Table::BottomDeadzone, page: 3 }.encode();
        assert_eq!(&p[..5], &[0, 0xE5, 6, 1, 3]);
        assert_eq!(p[8], 255 - 0xE5u8.wrapping_add(10));
    }

    #[test]
    fn identidade_real() {
        let id = Identity::decode(&replies("0x8F", 1)[0]).unwrap();
        assert_eq!((id.version, id.units_per_mm()), (0x0503, 200));
    }

    #[test]
    fn recusa_outro_modelo() {
        let mut r = replies("0x8F", 1)[0];
        r[1] ^= 1;
        assert!(matches!(Identity::decode(&r), Err(Error::WrongModel(_))));
    }

    #[test]
    fn tabelas_reais() {
        let (d, b, a) = (21, 40, 9);
        let act = table(Table::Actuation, "sub_0x00");
        assert_eq!((act[d], act[b], act[a]), (80, 20, 400));
        let bottom = table(Table::BottomDeadzone, "sub_0x06");
        assert_eq!((bottom[d], bottom[b], bottom[a]), (60, 0, 60));
        let top = table(Table::TopDeadzone, "sub_0xFB");
        assert_eq!((top[d], top[b], top[a]), (0, 0, 60));
        let mode = table(Table::KeyMode, "sub_0x07");
        assert_eq!((mode[d], mode[a]), (0x80, 0));
    }

    #[test]
    fn paginas_faltando() {
        assert_eq!(Table::Actuation.decode(&[[0; 64]; 3]), Err(Error::MissingPages));
    }

    #[test]
    fn evento_de_profundidade() {
        let e = DepthEvent::decode(&[5, 0x1B, 0xBC, 0x02, 21, 0]).unwrap();
        assert_eq!(e, DepthEvent { slot: 21, raw: 700 });
        assert_eq!(DepthEvent::decode(&[5, 0x0F, 1, 0, 0]), None);
    }
}
