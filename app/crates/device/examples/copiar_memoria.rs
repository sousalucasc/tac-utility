//! Copia a memória de ajustes do firmware da Akko, com a **calibração**. Só leitura.

use device::{backup, update::Stock, Connector, Usb, UsbKeyboard};

fn main() {
    let UsbKeyboard::Akko(mut link) = Usb::default().connect().expect("teclado não encontrado") else {
        panic!("este exemplo só lê o firmware da Akko");
    };
    let memory = link.memory().expect("o teclado parou de responder");
    println!("{}", backup::save_memory(&backup::app_dir(), &memory).unwrap().display());
}
