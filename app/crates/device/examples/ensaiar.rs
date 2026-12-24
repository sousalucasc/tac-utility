//! Ensaio da troca de firmware: só as conferências de antes. Não muda nada.

use device::{
    update::{stock_board_matches, Finder, Found},
    Usb,
};

fn main() {
    let mut usb = Usb::default();
    println!("programa da Akko aberto: {}", usb.is_busy());
    match usb.find().expect("erro ao procurar") {
        Found::Stock(mut keyboard) => {
            let memory = keyboard.memory().expect("o teclado parou de responder");
            println!(
                "firmware da Akko; {} bytes lidos; placa compatível: {}",
                memory.len(),
                stock_board_matches(&memory)
            );
            if let Some(path) = std::env::args().nth(1) {
                let before = std::fs::read(path).unwrap();
                println!("igual à cópia anterior: {}", before == memory);
            }
        }
        Found::Own(_) => println!("já está com o firmware próprio"),
        Found::Updating(_) => println!("em atualização, sem firmware"),
        Found::Nothing => println!("nenhum teclado"),
        Found::Several => println!("mais de um teclado"),
    }
}
