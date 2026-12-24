# TAC75 Config

App em Rust e GPUI para o Akko TAC75 HE. Etapa 1: modo demonstração, sem acesso ao teclado.

```powershell
cargo run -p tac75
```

- `crates/proto-akko`: pacotes do firmware original, só leitura
- `crates/model`: teclas, ajustes, desfazer e a regra de acionamento
- `crates/tac75`: interface

Testes: `cargo test`. Eles usam as medições em `../tac75-specs/dados`.

Para salvar imagens das telas:

```powershell
$env:TAC75_CAPTURA = "capturas"; cargo run -p tac75 --features captura
```

Requisitos: Rust estável e Visual Studio Build Tools com C++ e o SDK do Windows.

A fonte Nunito Sans é distribuída sob a licença OFL (`assets/fonts/OFL.txt`).
