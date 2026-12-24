//! Põe o ícone no executável. O GPUI usa o recurso 1 na janela, e o Windows, no
//! arquivo e na barra de tarefas.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon/icon.ico");
    embed_resource::compile("icon.rc", embed_resource::NONE).manifest_required().expect("ícone no executável");
}
