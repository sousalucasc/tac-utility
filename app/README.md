# TAC75 Config

App em Rust e GPUI para o Akko TAC75 HE. Etapa 3: lê, mostra a profundidade ao vivo, grava atuação, Rapid Trigger e deadzones, remapeia teclas, troca de perfil e calibra.

Antes da primeira gravação de cada conexão, salva uma cópia em `Documentos\TAC75 Config\copias`. Depois de gravar, relê e, se algo não bater, volta aos valores anteriores.

```powershell
cargo run -p tac75
```

Sem teclado, abre em modo demonstração. `cargo run -p tac75 -- --demo` força esse modo.

- `crates/proto-akko`: pacotes do firmware original, em lista fechada
- `crates/device`: USB em tarefa própria, com reconexão, cópia e conferência
- `crates/model`: teclas, ajustes, desfazer e a regra de acionamento
- `crates/tac75`: interface

Testes: `cargo test`. Eles usam as medições em `../tac75-specs/dados`.

Para salvar imagens das telas:

```powershell
$env:TAC75_CAPTURA = "capturas"; cargo run -p tac75 --features captura
```

A janela não aparece. Saem em inglês; com `$env:TAC75_IDIOMA = "pt"`, em português.

Os textos ficam em português no código, dentro de `tr` ou `trf`, e a versão em inglês, em `crates/tac75/src/lang.rs`. Os testes acusam um texto sem tradução.

Requisitos: Rust estável e Visual Studio Build Tools com C++ e o SDK do Windows.

A fonte Nunito Sans é distribuída sob a licença OFL (`assets/fonts/OFL.txt`).
