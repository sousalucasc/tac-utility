//! Grava a leitura e a profundidade da B e da M enquanto são apertadas. Só
//! leitura, e devagar o bastante para o app continuar funcionando.
//! Termina sozinho depois de 8 s de apertos, ou de 5 minutos.
use std::time::{Duration, Instant};

use device::{
    update::{Finder, Found},
    Usb,
};
use model::KEYS;
use proto_hmk::{depths, position, sensors, Request};

fn main() {
    let mut usb = Usb::default();
    let mut link = loop {
        if let Ok(Found::Own(link)) = usb.find() {
            break link;
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    let at = |label: &str| position(KEYS.iter().position(|k| k.label == label).unwrap()) as usize;
    let keys = [("B", at("B")), ("M", at("M"))];
    let from = keys[0].1.min(keys[1].1);
    let start = Instant::now();
    let (mut held, mut last) = (Duration::ZERO, start);
    println!("tecla,ms,leitura,profundidade");
    while start.elapsed() < Duration::from_secs(300) && held < Duration::from_secs(8) {
        std::thread::sleep(Duration::from_millis(2));
        let raw = link.exchange(&Request::Sensors { from: from as u8 });
        let depth = link.exchange(&Request::Depths { from: from as u8 });
        let (Ok(raw), Ok(depth)) = (raw, depth) else {
            println!("sem resposta,{},,", start.elapsed().as_millis());
            std::thread::sleep(Duration::from_millis(500));
            if let Ok(Found::Own(new)) = usb.find() {
                link = new;
            }
            continue;
        };
        let (raw, depth) = (sensors(&raw), depths(&depth));
        let mut pressed = false;
        for (label, p) in keys {
            if depth[p - from] > 0 {
                println!("{label},{},{},{}", start.elapsed().as_millis(), raw[p - from], depth[p - from]);
                pressed |= depth[p - from] > 1000;
            }
        }
        if pressed {
            held += last.elapsed().min(Duration::from_millis(50));
        }
        last = Instant::now();
    }
}
