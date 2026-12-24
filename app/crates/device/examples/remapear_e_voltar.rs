//! Teste no teclado real: remapeia Insert e Fn+Insert, troca de perfil e volta
//! ao original. Use só com o app fechado.

use std::{
    thread::sleep,
    time::{Duration, Instant},
};

use device::{spawn, Command, Event, ProfileIndex, Usb};
use model::{Binding, KEYS};

fn main() {
    let ins = KEYS.iter().position(|k| k.label == "Ins").unwrap();
    let (connection, mut events) = spawn(Usb::default());
    let mut wait = || {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            match events.try_recv() {
                Ok(Event::Depth(..) | Event::Backup(_)) => {}
                Ok(event) => return (event, start.elapsed().as_millis()),
                Err(_) => sleep(Duration::from_millis(2)),
            }
        }
        panic!("sem resposta do teclado");
    };
    let (Event::Connected(original), ms) = wait() else { panic!("teclado não encontrado") };
    println!("leitura completa em {ms} ms, perfil {}", original.profile.get() + 1);

    let mut target = original.settings.clone();
    target.main[ins] = Binding([0, 0, 72, 0]);
    target.fn_layer[ins] = Binding([3, 0, 0xCD, 0]);
    let writer = connection.writer();
    writer.apply(1, target.clone());
    match wait() {
        (Event::Applied(1, now), ms) => println!("remapeou em {ms} ms, certo: {}", now.settings == target),
        (Event::Rejected(_, error, _), _) => println!("não remapeou: {error:?}"),
        _ => println!("resposta inesperada"),
    }
    writer.apply(2, original.settings.clone());
    match wait() {
        (Event::Applied(2, now), ms) => println!("voltou em {ms} ms, igual ao original: {}", now == original),
        (Event::Rejected(_, error, _), _) => println!("NÃO VOLTOU: {error:?}"),
        _ => println!("resposta inesperada"),
    }
    for index in [1, 2, 3, 0] {
        writer.send(Command::SelectProfile(ProfileIndex::new(index).unwrap()));
        match wait() {
            (Event::Connected(now), ms) => {
                let same = now.settings.main == original.settings.main;
                let rt = now.settings.keys.iter().filter(|k| k.rapid_trigger).count();
                println!("perfil {} em {ms} ms, mapa de fábrica: {same}, teclas com RT: {rt}", now.profile.get() + 1);
                if index == 0 {
                    println!("perfil 1 igual ao original: {}", now == original);
                }
            }
            _ => println!("resposta inesperada"),
        }
    }
}
