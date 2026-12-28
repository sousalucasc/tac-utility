//! Perfis em arquivo: cópias feitas antes de gravar, exportação e importação.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use model::{
    socd::without_repeats, Binding, KeySettings, Layer, Map, Rule, Settings, Socd, GENERIC_SWITCH, KEYS, SWITCHES,
};

use crate::Snapshot;

const HEADER: &str = "slot,atuacao_um,rapid_trigger,aperta_um,solta_um,topo_um,fundo_um,continuo,switch,espacador_um";
/// Do firmware próprio até a versão 1.03.
const NO_SPACER: &str = "slot,atuacao_um,rapid_trigger,aperta_um,solta_um,topo_um,fundo_um,continuo,switch";
/// Do firmware da Akko, que não tem contínuo nem diz o switch.
const AKKO_HEADER: &str = "slot,atuacao_um,rapid_trigger,aperta_um,solta_um,topo_um,fundo_um";
const MAP_HEADER: &str = "camada,slot,tipo,a,b,c";
/// Do firmware próprio, a partir da 2.1.
const SOCD_HEADER: &str = "socd,slot,slot";

#[derive(Clone, Debug, PartialEq)]
pub struct Backup {
    pub path: PathBuf,
    pub settings: Box<Settings>,
}

/// Pasta do app em Documentos.
pub fn app_dir() -> PathBuf {
    dir_in(&documents())
}

/// Leva a pasta de quando o app se chamava TAC75 Config. Se não der, o app
/// continua usando a antiga.
pub fn move_old_dir() {
    move_dir_in(&documents());
}

fn documents() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("Documents")
}

const DIR: &str = "TEC";
const OLD_DIR: &str = "TAC75 Config";

pub(crate) fn dir_in(documents: &Path) -> PathBuf {
    let (new, old) = (documents.join(DIR), documents.join(OLD_DIR));
    if !new.exists() && old.is_dir() {
        old
    } else {
        new
    }
}

pub(crate) fn move_dir_in(documents: &Path) {
    let (new, old) = (documents.join(DIR), documents.join(OLD_DIR));
    if !new.exists() && old.is_dir() {
        let _ = fs::rename(old, new);
    }
}

pub fn default_dir() -> PathBuf {
    app_dir().join("copias")
}

pub fn save(dir: &Path, snapshot: &Snapshot) -> io::Result<Backup> {
    let profile = snapshot.profile.get();
    let note = format!("firmware {:#06x}, perfil {}", snapshot.version, profile + 1);
    create(
        dir,
        &format!("perfil{}-{}", profile + 1, stamp(SystemTime::now())),
        &note,
        &snapshot.settings,
        snapshot.is_own(),
    )
}

/// Memória de ajustes do firmware da Akko, calibração incluída, como está no
/// teclado. Vale para voltar a consultar; o app não sabe regravar.
pub fn save_memory(dir: &Path, memory: &[u8]) -> io::Result<PathBuf> {
    let dir = dir.join("memoria");
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("akko-{}.bin", stamp(SystemTime::now())));
    fs::write(&path, memory)?;
    if fs::read(&path)? == memory {
        Ok(path)
    } else {
        Err(io::ErrorKind::InvalidData.into())
    }
}

/// Exporta um perfil com o nome dado, trocando o que não pode em arquivo.
pub fn export(dir: &Path, name: &str, settings: &Settings, own: bool) -> io::Result<Backup> {
    let safe: String = name.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    let safe = safe.trim();
    create(dir, if safe.is_empty() { "perfil" } else { safe }, "exportado", settings, own)
}

/// Grava e relê o arquivo. Uma cópia que não volta igual não vale. Nunca
/// escreve por cima de um arquivo existente.
fn create(dir: &Path, name: &str, note: &str, settings: &Settings, own: bool) -> io::Result<Backup> {
    fs::create_dir_all(dir)?;
    // O firmware da Akko não sabe o switch: quem importa usa o que já tiver.
    let mut text = format!("# TAC75 HE, {note}\n{}\n", if own { HEADER } else { AKKO_HEADER });
    for (key, k) in KEYS.iter().zip(&settings.keys) {
        let rt = k.rapid_trigger as u8;
        let release = if k.split { k.release } else { k.press };
        text += &format!(
            "{},{},{rt},{},{release},{},{}",
            key.slot, k.actuation, k.press, k.top_deadzone, k.bottom_deadzone
        );
        if own {
            text += &format!(",{},{},{}", k.continuous as u8, k.switch, k.spacer);
        }
        text += "\n";
    }
    text += MAP_HEADER;
    text += "\n";
    for (n, layer) in Layer::ALL.into_iter().enumerate() {
        for (key, Binding([a, b, c, d])) in KEYS.iter().zip(settings.map(layer)) {
            text += &format!("{n},{},{a},{b},{c},{d}\n", key.slot);
        }
    }
    if own {
        text += SOCD_HEADER;
        text += "\n";
        for Socd { keys: [a, b], rule } in &settings.socd {
            text += &format!("{},{},{}\n", *rule as u8, KEYS[*a].slot, KEYS[*b].slot);
        }
    }
    for attempt in 0..100 {
        let path = dir.join(if attempt == 0 { format!("{name}.csv") } else { format!("{name} ({attempt}).csv") });
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                io::Write::write_all(&mut file, text.as_bytes())?;
                file.sync_all()?;
                return match load(&path, Some(settings)) {
                    Some(backup) if backup.settings.same_as(settings) => Ok(backup),
                    _ => Err(io::ErrorKind::InvalidData.into()),
                };
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

/// Arquivos antigos não têm os mapas de teclas nem os pares; `current` completa o
/// que falta.
pub fn load(path: &Path, current: Option<&Settings>) -> Option<Backup> {
    let text = fs::read_to_string(path).ok()?;
    let (text, pairs) = match text.split_once(SOCD_HEADER) {
        Some((text, pairs)) => (text, Some(pairs)),
        None => (text.as_str(), None),
    };
    let (travel, maps) = match text.split_once(MAP_HEADER) {
        Some((travel, maps)) => (travel, Some(maps)),
        None => (text, None),
    };
    let mut lines = travel.lines().skip(1);
    let header = lines.next()?;
    if ![HEADER, NO_SPACER, AKKO_HEADER].contains(&header) {
        return None;
    }
    let index = |slot: u16| KEYS.iter().position(|k| k.slot as u16 == slot);
    let numbers = |line: &str| line.split(',').map(|v| v.parse::<u16>().ok()).collect::<Option<Vec<_>>>();
    let mut keys = [None; KEYS.len()];
    for line in lines {
        let mut fields = numbers(line)?;
        let key = index(*fields.first()?)?;
        match header {
            AKKO_HEADER => {
                let (switch, spacer) =
                    current.map_or((GENERIC_SWITCH, 0), |c| (c.keys[key].switch, c.keys[key].spacer));
                fields.extend([0, switch as u16, spacer]);
            }
            NO_SPACER => fields.push(0),
            _ => {}
        }
        let [_, actuation, rt, press, release, top_deadzone, bottom_deadzone, continuous, switch, spacer] = fields[..]
        else {
            return None;
        };
        let read = KeySettings {
            actuation,
            // Até o TEC 0.7, 2 era o Direct Trigger.
            rapid_trigger: rt > 0,
            split: press != release,
            press,
            release,
            continuous: continuous == 1,
            top_deadzone,
            bottom_deadzone,
            switch: ((switch as usize) < SWITCHES.len()).then_some(switch as u8)?,
            spacer,
        };
        keys[key] = Some((spacer <= read.max_spacer()).then_some(read)?);
    }
    let keys: Vec<KeySettings> = keys.into_iter().collect::<Option<_>>()?;
    let [main, fn_layer] = match maps {
        Some(maps) => {
            let mut read = [[None; KEYS.len()]; 2];
            for line in maps.lines().skip(1) {
                let [layer, slot, a, b, c, d] = numbers(line)?[..] else { return None };
                let mut bytes = [0u8; 4];
                for (to, from) in bytes.iter_mut().zip([a, b, c, d]) {
                    *to = from.try_into().ok()?;
                }
                read.get_mut(layer as usize)?[index(slot)?] = Some(Binding(bytes));
            }
            let map = |m: [Option<Binding>; KEYS.len()]| -> Option<Map> {
                m.into_iter().collect::<Option<Vec<_>>>()?.try_into().ok()
            };
            [map(read[0])?, map(read[1])?]
        }
        None => {
            let current = current?;
            [current.main, current.fn_layer]
        }
    };
    let socd = match pairs {
        Some(pairs) => {
            let read = pairs.lines().skip(1).map(|line| {
                let [rule, a, b] = numbers(line)?[..] else { return None };
                Some(Socd { keys: [index(a)?, index(b)?], rule: *Rule::ALL.get(rule as usize)? })
            });
            let read = read.collect::<Option<Vec<_>>>()?;
            (without_repeats(&read) == read).then_some(read)?
        }
        None => current.map_or(Vec::new(), |c| c.socd.clone()),
    };
    let settings = Settings { keys: keys.try_into().ok()?, main, fn_layer, socd };
    Some(Backup { path: path.to_owned(), settings: Box::new(settings) })
}

/// Cópia mais recente do perfil.
pub fn latest(dir: &Path, snapshot: &Snapshot) -> Option<Backup> {
    let prefix = format!("perfil{}-", snapshot.profile.get() + 1);
    let mut names: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&prefix)))
        .collect();
    names.sort();
    names.iter().rev().find_map(|p| load(p, Some(&snapshot.settings)))
}

/// Data e hora em UTC, em ordem alfabética igual à cronológica.
fn stamp(now: SystemTime) -> String {
    let secs = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, time) = ((secs / 86_400) as i64, secs % 86_400);
    // Conversão de dias para data civil, de Howard Hinnant.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + (month <= 2) as i64;
    format!("{year:04}-{month:02}-{day:02}-{:02}{:02}{:02}utc", time / 3600, time / 60 % 60, time % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn datas() {
        let at = |s| stamp(UNIX_EPOCH + Duration::from_secs(s));
        assert_eq!(at(0), "1970-01-01-000000utc");
        assert_eq!(at(1_709_210_096), "2024-02-29-123456utc");
        assert_eq!(at(1_798_113_599), "2026-12-24-115959utc");
    }
}
