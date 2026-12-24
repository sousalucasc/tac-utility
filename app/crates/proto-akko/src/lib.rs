//! Pacotes do firmware original do Akko TAC75 HE. Não acessa USB.
//!
//! A lista de comandos é fechada: leitura, envio da profundidade, ajustes de uma
//! tecla por vez, troca de perfil e calibração. Entrar em atualização, apagar flash e restaurar padrões
//! ficam de fora de propósito: ver `plano/1-app.md`.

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
    PollingRate,
    Table {
        table: Table,
        page: u8,
    },
    /// Não altera a configuração, só liga ou desliga os eventos de profundidade.
    DepthEvents(bool),
    Write(KeyWrite),
    /// Página do mapa de teclas, lida direto da memória permanente.
    Map {
        bank: Bank,
        page: u8,
    },
    WriteMap(MapWrite),
    SelectProfile(ProfileIndex),
    /// Mede o repouso de todas as teclas. Desligar salva.
    CalibrateRest(bool),
    /// Mede o fundo das teclas apertadas. Desligar salva; as outras mantêm o
    /// valor anterior. Enquanto ligada, o teclado não digita.
    CalibrateBottom(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProfileIndex(u8);

impl ProfileIndex {
    pub const COUNT: u8 = 4;

    pub fn new(index: u8) -> Option<Self> {
        (index < Self::COUNT).then_some(ProfileIndex(index))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// Onde fica um mapa de teclas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bank {
    Main(ProfileIndex),
    /// Camada Fn do Windows. Há duas, comuns a todos os perfis.
    Fn {
        second: bool,
    },
}

impl Bank {
    pub const PAGES: u8 = 8;
}

/// Grava a função de uma tecla.
///
/// O firmware salva o mapa que está na memória de trabalho, seja qual for o
/// banco pedido. Gravar em um banco que não é o ativo copia um por cima do
/// outro: quem envia precisa conferir o banco ativo antes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapWrite {
    bank: Bank,
    slot: u8,
    config: [u8; 4],
    save: bool,
}

impl MapWrite {
    /// Recusa funções desconhecidas. Tipos: tecla, mouse, mídia, perfil, macro,
    /// função do teclado e luz.
    pub fn new(bank: Bank, slot: u8, config: [u8; 4]) -> Option<Self> {
        let known = match config {
            [0 | 1 | 3 | 10 | 13, ..] => true,
            [8, _, _, profile] => profile < ProfileIndex::COUNT,
            [9, _, slot, _] => slot < 16,
            _ => false,
        };
        (known && (slot as usize) < SLOTS).then_some(MapWrite { bank, slot, config, save: false })
    }

    pub fn saving(self) -> Self {
        MapWrite { save: true, ..self }
    }

    pub fn bank(&self) -> Bank {
        self.bank
    }

    pub fn slot(&self) -> u8 {
        self.slot
    }

    pub fn config(&self) -> [u8; 4] {
        self.config
    }

    pub fn is_saving(&self) -> bool {
        self.save
    }

    fn encode(self) -> Packet {
        let [a, b, c, d] = self.config;
        // O byte 7 é o checksum.
        packet(&match self.bank {
            Bank::Main(p) => [0x0A, p.0, self.slot, 0, 0, self.save as u8, 0, 0, a, b, c, d],
            // Este comando não tem pedido de salvar: o firmware salva sempre.
            Bank::Fn { second } => [0x10, 0, second as u8, self.slot, 0, 0, 0, 0, a, b, c, d],
        })
    }
}

/// Junta as páginas de um mapa.
pub fn decode_map(pages: &[Reply]) -> Result<Vec<[u8; 4]>, Error> {
    if pages.len() != Bank::PAGES as usize {
        return Err(Error::MissingPages);
    }
    Ok(pages.concat().chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).take(SLOTS).collect())
}

impl Request {
    pub fn encode(self) -> Packet {
        match self {
            Request::Identity => packet(&[0x8F]),
            Request::Profile => packet(&[0x84]),
            Request::Options => packet(&[0x89]),
            Request::PollingRate => packet(&[0x83]),
            Request::Table { table, page } => packet(&[0xE5, table as u8, 1, page]),
            Request::DepthEvents(on) => packet(&[0x1B, on as u8]),
            Request::Write(w) => w.encode(),
            Request::Map { bank: Bank::Main(p), page } => packet(&[0x8A, p.0, 0xFF, page, 0]),
            Request::Map { bank: Bank::Fn { second }, page } => packet(&[0x90, 0, second as u8, 0xFF, page]),
            Request::WriteMap(w) => w.encode(),
            Request::SelectProfile(p) => packet(&[0x04, p.0]),
            Request::CalibrateRest(on) => packet(&[0x1C, on as u8]),
            Request::CalibrateBottom(on) => packet(&[0x1E, on as u8]),
        }
    }
}

/// Ajustes que o app pode gravar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Actuation,
    RtPress,
    RtRelease,
    BottomDeadzone,
    TopDeadzone,
    KeyMode,
}

impl Field {
    pub fn table(self) -> Table {
        match self {
            Field::Actuation => Table::Actuation,
            Field::RtPress => Table::RtPress,
            Field::RtRelease => Table::RtRelease,
            Field::BottomDeadzone => Table::BottomDeadzone,
            Field::TopDeadzone => Table::TopDeadzone,
            Field::KeyMode => Table::KeyMode,
        }
    }
}

/// Grava um ajuste de uma tecla. Só pode ser criado com valores aceitáveis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyWrite {
    field: Field,
    slot: u8,
    value: u16,
    save: bool,
}

impl KeyWrite {
    /// Maior distância aceita: o curso máximo das curvas do firmware, 3,55 mm.
    const MAX_DISTANCE: u16 = 710;

    pub fn new(field: Field, slot: u8, value: u16) -> Option<Self> {
        let limit = match field.table().width() {
            1 => u8::MAX as u16,
            _ => Self::MAX_DISTANCE,
        };
        ((slot as usize) < SLOTS && value <= limit).then_some(KeyWrite { field, slot, value, save: false })
    }

    /// O último pacote do lote manda guardar na memória permanente. Antes
    /// dele, desligar o teclado descarta tudo.
    pub fn saving(self) -> Self {
        KeyWrite { save: true, ..self }
    }

    pub fn field(&self) -> Field {
        self.field
    }

    pub fn slot(&self) -> u8 {
        self.slot
    }

    pub fn value(&self) -> u16 {
        self.value
    }

    pub fn is_saving(&self) -> bool {
        self.save
    }

    fn encode(self) -> Packet {
        let [lo, hi] = self.value.to_le_bytes();
        // O byte 7 é o checksum, preenchido em `packet`.
        let body = [0x65, self.field.table() as u8, 0, self.slot, self.save as u8, 0, 0, 0, lo, hi];
        packet(&body[..8 + self.field.table().width()])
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

/// Opções gerais que mudam o comportamento das teclas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Qual das duas camadas Fn está em uso.
    pub second_fn: bool,
    /// Ligado, força a deadzone fixa em todo aperto.
    pub anti_mistouch: bool,
    /// De 0 a 5. Também define a deadzone fixa dos apertos rápidos.
    pub rt_stability: u8,
}

impl Options {
    pub fn decode(r: &Reply) -> Option<Self> {
        (r[0] == 0x89).then(|| Options { second_fn: r[2] == 1, anti_mistouch: r[3] != 0, rt_stability: r[4] })
    }
}

pub fn polling_hz(r: &Reply) -> Option<u16> {
    const RATES: [u16; 7] = [8000, 4000, 2000, 1000, 500, 250, 125];
    (r[0] == 0x83).then(|| RATES.get(r[2] as usize).copied()).flatten()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardEvent {
    Depth {
        slot: u8,
        raw: u16,
    },
    /// O perfil mudou ou alguém terminou de gravar: os valores lidos envelheceram.
    ConfigChanged,
}

impl KeyboardEvent {
    /// Interpreta um report da interface de eventos, já com o report ID.
    pub fn decode(report: &[u8]) -> Option<Self> {
        match report {
            [0x05, 0x1B, lo, hi, slot, ..] => {
                Some(KeyboardEvent::Depth { slot: *slot, raw: u16::from_le_bytes([*lo, *hi]) })
            }
            [0x05, 0x01, ..] | [0x05, 0x0F, 0x00, ..] => Some(KeyboardEvent::ConfigChanged),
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
    fn gravacao_de_uma_tecla() {
        let w = KeyWrite::new(Field::Actuation, 21, 0x0190).unwrap();
        let p = Request::Write(w).encode();
        assert_eq!(&p[1..8], &[0x65, 0, 0, 21, 0, 0, 0]);
        assert_eq!(&p[9..12], &[0x90, 0x01, 0]);
        assert_eq!(p[8], 255 - (0x65 + 21));
        let p = Request::Write(KeyWrite::new(Field::TopDeadzone, 9, 60).unwrap().saving()).encode();
        assert_eq!(&p[1..8], &[0x65, 0xFB, 0, 9, 1, 0, 0]);
        assert_eq!(&p[9..12], &[60, 0, 0]);
    }

    #[test]
    fn mapas_e_perfis() {
        let p2 = ProfileIndex::new(2).unwrap();
        let read = Request::Map { bank: Bank::Main(p2), page: 7 }.encode();
        assert_eq!(&read[1..6], &[0x8A, 2, 0xFF, 7, 0]);
        let read = Request::Map { bank: Bank::Fn { second: true }, page: 3 }.encode();
        assert_eq!(&read[1..6], &[0x90, 0, 1, 0xFF, 3]);
        let write = MapWrite::new(Bank::Main(p2), 21, [0, 0, 4, 0]).unwrap();
        let w = Request::WriteMap(write.saving()).encode();
        assert_eq!(&w[1..8], &[0x0A, 2, 21, 0, 0, 1, 0]);
        assert_eq!(&w[9..13], &[0, 0, 4, 0]);
        let write = MapWrite::new(Bank::Fn { second: true }, 21, [3, 0, 0xCD, 0]).unwrap();
        let w = Request::WriteMap(write).encode();
        assert_eq!(&w[1..8], &[0x10, 0, 1, 21, 0, 0, 0]);
        assert_eq!(&w[9..13], &[3, 0, 0xCD, 0]);
        assert!(ProfileIndex::new(4).is_none());
        assert!(MapWrite::new(Bank::Main(p2), 126, [0; 4]).is_none());
        assert!(MapWrite::new(Bank::Main(p2), 1, [0x7F, 0x55, 0xAA, 0]).is_none());
        assert!(MapWrite::new(Bank::Main(p2), 1, [8, 0, 4, 4]).is_none());
    }

    #[test]
    fn recusa_valores_absurdos() {
        assert!(KeyWrite::new(Field::Actuation, 21, 711).is_none());
        assert!(KeyWrite::new(Field::TopDeadzone, 21, 256).is_none());
        assert!(KeyWrite::new(Field::Actuation, 126, 100).is_none());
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
    fn opcoes_reais() {
        let o = Options::decode(&replies("0x89", 1)[0]).unwrap();
        assert_eq!(o, Options { second_fn: true, anti_mistouch: false, rt_stability: 0 });
        assert_eq!(polling_hz(&replies("0x83", 1)[0]), Some(8000));
        assert_eq!(polling_hz(&replies("0x89", 1)[0]), None);
    }

    #[test]
    fn paginas_faltando() {
        assert_eq!(Table::Actuation.decode(&[[0; 64]; 3]), Err(Error::MissingPages));
    }

    #[test]
    fn eventos() {
        let decode = KeyboardEvent::decode;
        assert_eq!(decode(&[5, 0x1B, 0xBC, 0x02, 21, 0]), Some(KeyboardEvent::Depth { slot: 21, raw: 700 }));
        assert_eq!(decode(&[5, 0x0F, 1, 0, 0]), None, "ainda gravando");
        assert_eq!(decode(&[5, 0x0F, 0, 0, 0]), Some(KeyboardEvent::ConfigChanged));
        assert_eq!(decode(&[5, 0x01, 2, 0, 0]), Some(KeyboardEvent::ConfigChanged));
        assert_eq!(decode(&[]), None);
    }
}
