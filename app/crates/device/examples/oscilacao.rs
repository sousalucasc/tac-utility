//! Quanto cada tecla solta oscila em 10 s. Só leitura; não encoste no teclado.
use std::time::{Duration, Instant};

use device::{
    update::{Finder, Found},
    Usb,
};
use model::KEYS;
use proto_hmk::{depths, position, Request, POSITIONS};

fn main() {
    let Found::Own(mut link) = Usb::default().find().expect("erro ao procurar") else {
        panic!("nenhum teclado com o firmware próprio");
    };
    let (mut max, mut reads) = ([0u16; POSITIONS], 0);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        for from in (0..POSITIONS).step_by(31) {
            let reply = link.exchange(&Request::Depths { from: from as u8 }).expect("sem resposta");
            for (i, d) in depths(&reply).into_iter().enumerate().filter(|(i, _)| from + i < POSITIONS) {
                max[from + i] = max[from + i].max(d);
            }
        }
        reads += 1;
    }
    let mut keys: Vec<(u16, &str)> =
        KEYS.iter().enumerate().map(|(i, k)| (max[position(i) as usize], k.label)).collect();
    keys.sort();
    println!("{reads} leituras; mediana do pico {} µm", keys[keys.len() / 2].0);
    println!("maiores: {:?}", keys.iter().rev().take(8).collect::<Vec<_>>());
    for limit in [100, 150, 200] {
        println!("passam de {limit} µm: {}", keys.iter().filter(|(d, _)| *d > limit).count());
    }
}
