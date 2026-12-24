//! Repete um comando de leitura até o tempo acabar ou o teclado parar de
//! responder. Uso: estresse <perfil|sensores|profundidade|calibrar> <segundos>
use std::time::{Duration, Instant};

use device::{
    update::{Finder, Found},
    Usb,
};
use proto_hmk::Request;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let limit = Duration::from_secs(args[2].parse().unwrap());
    let Found::Own(mut link) = Usb::default().find().expect("erro ao procurar") else {
        println!("teclado fora do ar");
        std::process::exit(2);
    };
    if args[1] == "calibrar" {
        link.exchange(&Request::StartCalibration).expect("sem resposta");
    }
    let (start, mut count) = (Instant::now(), 0u32);
    let mut last = start;
    while start.elapsed() < limit {
        let from = (count % 3 * 21) as u8;
        let request = match args[1].as_str() {
            "sensores" => Request::Sensors { from },
            "profundidade" => Request::Depths { from },
            "calibrar" => Request::CalibrationStatus,
            _ => Request::Profile,
        };
        if link.exchange(&request).is_err() {
            println!("{}: PAROU depois de {count} respostas, {:.2} s", args[1], (last - start).as_secs_f32());
            std::process::exit(1);
        }
        last = Instant::now();
        count += 1;
    }
    if args[1] == "calibrar" {
        link.exchange(&Request::CancelCalibration).expect("sem resposta");
    }
    println!("{}: ok, {count} respostas em {} s", args[1], limit.as_secs());
}
