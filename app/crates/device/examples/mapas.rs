//! Lê os mapas dos quatro perfis e as duas camadas Fn. Só leitura.

use device::{Connector, Link, Usb, UsbKeyboard};
use model::{Binding, Layer, KEYS};
use proto_akko::{decode_map, Bank, ProfileIndex, Request};

fn main() {
    let UsbKeyboard::Akko(mut link) = Usb::default().connect().expect("teclado não encontrado") else {
        panic!("este exemplo só lê o firmware da Akko");
    };
    let mut banks: Vec<(String, Bank, Layer)> =
        (0..4).map(|p| (format!("perfil{}", p + 1), Bank::Main(ProfileIndex::new(p).unwrap()), Layer::Main)).collect();
    banks.push(("fn1".into(), Bank::Fn { second: false }, Layer::Fn));
    banks.push(("fn2".into(), Bank::Fn { second: true }, Layer::Fn));
    println!("{{");
    for (n, (name, bank, layer)) in banks.iter().enumerate() {
        let read = |link: &mut device::UsbLink| -> Vec<_> {
            (0..Bank::PAGES).map(|page| link.query(Request::Map { bank: *bank, page }).unwrap()).collect()
        };
        let pages = read(&mut link);
        assert_eq!(pages, read(&mut link), "leitura instável");
        let map = decode_map(&pages).unwrap();
        let changed: Vec<String> = KEYS
            .iter()
            .zip(layer.defaults())
            .filter(|(k, d)| Binding(map[k.slot as usize]) != **d)
            .map(|(k, d)| format!("{}: {} -> {}", k.label, d.label(), Binding(map[k.slot as usize]).label()))
            .collect();
        eprintln!("{name}: {} mudanças {changed:?}", changed.len());
        let hex: Vec<String> =
            pages.iter().map(|p| format!("\"{}\"", p.iter().map(|b| format!("{b:02X}")).collect::<String>())).collect();
        println!("\"{name}\": [{}]{}", hex.join(",\n"), if n + 1 < banks.len() { "," } else { "" });
    }
    println!("}}");
}
