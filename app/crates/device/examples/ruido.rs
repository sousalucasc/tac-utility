//! Pico de cada tecla solta acima do próprio mínimo, em unidades do sensor, por
//! 6 s. Só leitura. O portão do firmware é 24.
use std::time::{Duration, Instant};

use device::{
    update::{Finder, Found},
    Usb,
};
use model::KEYS;
use proto_hmk::{position, sensors, Request, POSITIONS};

fn main() {
    let Found::Own(mut link) = Usb::default().find().expect("erro ao procurar") else {
        panic!("nenhum teclado com o firmware próprio");
    };
    let mut all: Vec<Vec<u16>> = vec![Vec::new(); POSITIONS];
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(6) {
        for from in (0..POSITIONS).step_by(21) {
            let reply = link.exchange(&Request::Sensors { from: from as u8 }).expect("sem resposta");
            for (i, v) in sensors(&reply).into_iter().enumerate().filter(|(i, _)| from + i < POSITIONS) {
                all[from + i].push(v);
            }
        }
    }
    let mut keys: Vec<(u16, &str)> = KEYS
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let mut v = all[position(i) as usize].clone();
            v.sort();
            // Do repouso típico ao pico.
            (v[v.len() - 1] - v[v.len() / 2], k.label)
        })
        .collect();
    keys.sort();
    println!("{} leituras por tecla; pico mediano {}", all[0].len(), keys[41].0);
    println!("maiores: {:?}", keys.iter().rev().take(10).collect::<Vec<_>>());
    println!("B e M: {:?}", keys.iter().filter(|(_, l)| ["B", "M"].contains(l)).collect::<Vec<_>>());
}
