//! Teste no teclado real: muda os ajustes da tecla Insert, confere e volta ao
//! original. Use só com o app fechado.

use std::{
    thread::sleep,
    time::{Duration, Instant},
};

use device::{spawn, Event, Snapshot, Usb};
use model::KEYS;

fn main() {
    let ins = KEYS.iter().position(|k| k.label == "Ins").unwrap();
    let (connection, mut events) = spawn(Usb::default());
    let mut wait = || {
        let limit = Instant::now() + Duration::from_secs(15);
        while Instant::now() < limit {
            match events.try_recv() {
                Ok(Event::Depth(..)) => {}
                Ok(Event::Backup(b)) => println!("cópia: {}", b.path.display()),
                Ok(event) => return event,
                Err(_) => sleep(Duration::from_millis(5)),
            }
        }
        panic!("sem resposta do teclado");
    };
    let Event::Connected(original) = wait() else { panic!("teclado não encontrado") };
    println!("original: {:?}", original.settings.keys[ins]);

    let mut target = original.settings.clone();
    let k = &mut target.keys[ins];
    (k.actuation, k.top_deadzone, k.bottom_deadzone) = (1500, 200, 400);
    k.rapid_trigger = true;
    (k.split, k.press, k.release) = (true, 500, 350);

    let started = Instant::now();
    connection.writer().apply(1, target);
    let changed = match wait() {
        Event::Applied(1, now) => now,
        Event::Rejected(_, error, _) => panic!("não gravou: {error:?}"),
        _ => panic!("resposta inesperada"),
    };
    println!("gravado em {} ms: {:?}", started.elapsed().as_millis(), changed.settings.keys[ins]);
    let others = |a: &Snapshot, b: &Snapshot| {
        (0..KEYS.len()).filter(|i| *i != ins && a.settings.keys[*i] != b.settings.keys[*i]).count()
    };
    println!("outras teclas alteradas: {}", others(&original, &changed));

    let started = Instant::now();
    connection.writer().apply(2, original.settings.clone());
    match wait() {
        Event::Applied(2, now) => {
            println!("voltou em {} ms, tudo igual ao original: {}", started.elapsed().as_millis(), now == original)
        }
        Event::Rejected(_, error, _) => panic!("NÃO VOLTOU: {error:?}"),
        _ => panic!("resposta inesperada"),
    }
}
