//! Conta os eventos recebidos do teclado durante 5 segundos.

use std::{collections::BTreeMap, thread::sleep, time::Duration};

use device::{spawn, Event, Usb};

fn main() {
    let (_connection, mut events) = spawn(Usb::default());
    let (mut connected, mut keys) = (0, BTreeMap::<usize, usize>::new());
    for _ in 0..500 {
        while let Ok(event) = events.try_recv() {
            match event {
                Event::Connected(_) => connected += 1,
                Event::Depth(key, _) => *keys.entry(key).or_default() += 1,
                Event::Disconnected(problem) => println!("{problem:?}"),
                _ => {}
            }
        }
        sleep(Duration::from_millis(10));
    }
    println!("leituras completas: {connected}, teclas: {}, eventos: {}", keys.len(), keys.values().sum::<usize>());
}
