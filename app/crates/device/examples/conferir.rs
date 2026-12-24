//! Confere um teclado com o firmware próprio: sensores, ruído, calibração e
//! tempo de resposta. Só leitura. Use com o app fechado.

use std::time::Instant;

use device::{
    update::{Finder, Found},
    Usb,
};
use model::KEYS;
use proto_hmk::{board_matches, depths, identity, position, sensors, Request, POSITIONS};

fn main() {
    let Found::Own(mut link) = Usb::default().find().expect("erro ao procurar") else {
        panic!("nenhum teclado com o firmware próprio");
    };
    let mut ask = |request: Request| link.exchange(&request).expect("o teclado parou de responder");
    let id = identity(&ask(Request::Identity)).expect("não é o nosso firmware");
    println!("versão {:#06x}, aprovado: {}", id.version, id.confirmed);
    println!("ligado há {} s; motivo: {} ({:#04x})", id.uptime_ms / 1000, id.reset_reason(), id.reset_flags);

    let mut read = || -> Vec<u16> {
        (0..POSITIONS)
            .step_by(21)
            .flat_map(|from| sensors(&ask(Request::Sensors { from: from as u8 })))
            .take(POSITIONS)
            .collect()
    };
    let samples: Vec<Vec<u16>> = (0..300).map(|_| read()).collect();
    println!("placa bate: {}", board_matches(&samples[0]));

    let csv = include_str!("../../../../tac75-specs/dados/calibracao-lida-2026-12-24.csv");
    let mut akko = [None; POSITIONS];
    for line in csv.lines().skip(1) {
        let f: Vec<usize> = line.split(',').map(|v| v.parse().unwrap()).collect();
        akko[f[0] - 1] = Some(4095 - f[2] as i32);
    }
    let (mut worst_noise, mut offsets) = ((0, ""), Vec::new());
    for (key, k) in KEYS.iter().enumerate() {
        let at = position(key) as usize;
        let values = samples.iter().map(|s| s[at]);
        let (min, max) = (values.clone().min().unwrap(), values.max().unwrap());
        worst_noise = worst_noise.max((max - min, k.label));
        offsets.push((min as i32 - akko[at].unwrap(), k.label));
    }
    offsets.sort();
    println!("repouso, diferença para o que a Akko media: de {:?} a {:?}", offsets[0], offsets[offsets.len() - 1]);
    println!("mediana {:?}, maior ruído {worst_noise:?}", offsets[offsets.len() / 2].0);
    let empty: Vec<u16> = (0..POSITIONS).filter(|p| akko[*p].is_none()).map(|p| samples[0][p]).collect();
    println!("posições vazias: {empty:?}");

    let depth: Vec<u16> = (0..POSITIONS)
        .step_by(31)
        .flat_map(|from| depths(&ask(Request::Depths { from: from as u8 })))
        .take(POSITIONS)
        .collect();
    let moving: Vec<(&str, u16)> =
        KEYS.iter().enumerate().map(|(i, k)| (k.label, depth[position(i) as usize])).filter(|(_, d)| *d > 0).collect();
    println!("teclas fora do zero agora: {moving:?}");

    let mut times: Vec<u128> = (0..1000)
        .map(|_| {
            let start = Instant::now();
            ask(Request::Profile);
            start.elapsed().as_micros()
        })
        .collect();
    times.sort();
    println!("resposta pelo USB: mediana {} µs, 99% em até {} µs, pior {} µs", times[500], times[990], times[999]);
}
