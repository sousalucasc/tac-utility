//! Média de 200 leituras cruas e a profundidade de cada tecla, em CSV. Só leitura.
use device::{
    update::{Finder, Found},
    Usb,
};
use proto_hmk::{depths, sensors, Request, POSITIONS};

fn main() {
    let Found::Own(mut link) = Usb::default().find().expect("erro ao procurar") else {
        panic!("nenhum teclado com o firmware próprio");
    };
    let mut ask = |request: Request| link.exchange(&request).expect("o teclado parou de responder");
    let mut sum = vec![0u32; POSITIONS];
    for _ in 0..200 {
        for from in (0..POSITIONS).step_by(21) {
            for (i, v) in sensors(&ask(Request::Sensors { from: from as u8 })).into_iter().enumerate() {
                if from + i < POSITIONS {
                    sum[from + i] += v as u32;
                }
            }
        }
    }
    let depth: Vec<u16> =
        (0..POSITIONS).step_by(31).flat_map(|from| depths(&ask(Request::Depths { from: from as u8 }))).collect();
    println!("posicao,leitura,profundidade");
    for p in 0..POSITIONS {
        println!("{p},{:.1},{}", sum[p] as f32 / 200., depth[p]);
    }
}
