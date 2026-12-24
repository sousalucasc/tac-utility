//! Mostra a configuração do teclado conectado, em CSV. Não grava nada nele.

use device::{Connector, Snapshot, Usb};
use model::KEYS;

fn main() {
    let mut link = Usb::default().connect().expect("teclado não encontrado");
    let s = Snapshot::read(&mut link).expect("leitura instável");
    eprintln!("versão {}, perfil {}, {} Hz", s.version, s.profile.get() + 1, s.polling_hz);
    if let device::Firmware::Akko(akko) = &s.firmware {
        eprintln!("{:?}, switch {:?}", akko.options, akko.switch);
    }
    println!("slot,atuacao,rt,aperta,solta,topo,fundo");
    for (key, k) in KEYS.iter().zip(&s.settings.keys) {
        println!(
            "{},{},{},{},{},{},{}",
            key.slot, k.actuation, k.rapid_trigger as u8, k.press, k.release, k.top_deadzone, k.bottom_deadzone
        );
    }
}
