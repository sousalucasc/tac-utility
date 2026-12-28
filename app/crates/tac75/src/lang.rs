//! Idioma das telas. O código traz os textos em português, e a tabela no fim deste
//! arquivo, a versão em inglês de cada um.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    fmt::Display,
    path::PathBuf,
    sync::LazyLock,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    English,
    Portuguese,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::English, Lang::Portuguese];

    /// No próprio idioma, para quem não lê o outro.
    pub fn name(self) -> &'static str {
        match self {
            Lang::Portuguese => "Português",
            Lang::English => "English",
        }
    }

    fn code(self) -> &'static str {
        match self {
            Lang::Portuguese => "pt",
            Lang::English => "en",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|lang| lang.code() == code.trim())
    }
}

// As telas são todas desenhadas em uma tarefa só, e cada teste roda na sua.
thread_local! {
    static NOW: Cell<Lang> = const { Cell::new(Lang::English) };
    /// Onde a escolha fica guardada. Vazio nos testes e nas capturas.
    static FILE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

pub fn now() -> Lang {
    NOW.get()
}

/// Usa o idioma guardado em `file` ou, sem ele, o inglês.
#[cfg_attr(feature = "captura", allow(dead_code))]
pub fn start(file: PathBuf) {
    let saved = std::fs::read_to_string(&file).ok().and_then(|code| Lang::from_code(&code));
    NOW.set(saved.unwrap_or(Lang::English));
    FILE.set(Some(file));
}

/// Troca o idioma e guarda a escolha. Se não der para guardar, vale até fechar.
pub fn choose(lang: Lang) {
    NOW.set(lang);
    FILE.with_borrow(|file| {
        if let Some(file) = file {
            let _ = file.parent().map_or(Ok(()), std::fs::create_dir_all);
            let _ = std::fs::write(file, lang.code());
        }
    });
}

/// O texto no idioma atual.
pub fn tr(portuguese: &'static str) -> &'static str {
    if now() == Lang::Portuguese {
        return portuguese;
    }
    let found = TABLE.get(portuguese).copied();
    // Fora dos testes, é melhor mostrar em português do que não mostrar.
    #[cfg(test)]
    assert!(found.is_some(), "sem tradução: {portuguese}");
    found.unwrap_or(portuguese)
}

/// Como `tr`, com cada `{}` trocado por um valor.
pub fn trf(portuguese: &'static str, values: &[&dyn Display]) -> String {
    let mut parts = tr(portuguese).split("{}");
    let mut out = parts.next().unwrap_or_default().to_string();
    for (value, part) in values.iter().zip(parts) {
        out += &value.to_string();
        out += part;
    }
    out
}

/// Nome de tecla, ação ou switch. A maioria é igual nos dois idiomas.
pub fn name(portuguese: &str) -> String {
    let one = |text: &str| match now() {
        Lang::Portuguese => None,
        Lang::English => TABLE.get(text).map(|t| t.to_string()),
    };
    // Combinações, como "L-Ctrl+Espaço", são traduzidas por partes.
    one(portuguese).unwrap_or_else(|| {
        let parts: Vec<String> = portuguese.split('+').map(|p| one(p).unwrap_or_else(|| p.to_string())).collect();
        parts.join("+")
    })
}

/// Nos testes, acusa um texto que chegou à tela sem passar por `tr`.
#[cfg(test)]
pub fn check(shown: &str) {
    let accents = shown.contains(|c| "ãõçáéíóúâêôàÃÕÇÁÉÍÓÚÂÊÔ".contains(c));
    let known = TABLE.contains_key(shown) && !ENGLISH.iter().any(|(_, english)| *english == shown);
    let bilingual = Lang::ALL.iter().any(|lang| lang.name() == shown);
    assert!(now() != Lang::English || bilingual || !accents && !known, "em português na tela em inglês: {shown}");
}

#[cfg(not(test))]
pub fn check(_: &str) {}

static TABLE: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| ENGLISH.iter().copied().collect());

#[rustfmt::skip]
pub const ENGLISH: &[(&str, &str)] = &[
    // Menus e barra de cima
    ("Teclado", "Keyboard"),
    ("Ajustes", "Settings"),
    ("Ajuda", "Help"),
    ("Perfis", "Profiles"),
    ("Configuração do Teclado", "Keyboard setup"),
    ("Ajustes do Teclado", "Keyboard settings"),
    ("Configurações rápidas", "Quick settings"),
    ("Meus perfis", "My profiles"),
    ("Ponto de Atuação", "Actuation point"),
    ("Definições de RGB", "RGB settings"),
    ("Remapear", "Remap"),
    ("Teclas Avançadas", "Advanced keys"),
    ("Configurações gerais", "General settings"),
    ("Seletor de switches", "Switch selector"),
    ("Calibração", "Calibration"),
    ("Teclado de demonstração", "Demo keyboard"),
    ("Desconectado", "Disconnected"),
    ("Desfazer (Ctrl+Z)", "Undo (Ctrl+Z)"),
    ("Refazer (Ctrl+Y)", "Redo (Ctrl+Y)"),
    ("Selecionar todas as teclas", "Select all keys"),
    ("Descartar seleção", "Clear selection"),
    ("BREVE", "SOON"),
    ("Esta tela ainda não está pronta.", "This screen is not ready yet."),

    // Situação
    ("Gravando", "Writing"),
    ("Trocando o firmware. Não tire o cabo.", "Replacing the firmware. Do not unplug the cable."),
    ("Calibrando", "Calibrating"),
    ("Enquanto a calibração dura, o teclado não digita.", "The keyboard does not type while calibrating."),
    ("Trocando…", "Switching…"),
    ("Lendo o outro perfil do teclado.", "Reading the other profile from the keyboard."),
    ("Gravando…", "Writing…"),
    ("Gravando no teclado e conferindo.", "Writing to the keyboard and checking."),
    ("Não gravado", "Not saved"),
    ("Conectado", "Connected"),
    ("O que você muda aqui é gravado no teclado.", "What you change here is written to the keyboard."),
    ("Modo demo", "Demo mode"),
    ("Nada do que você mudar aqui é gravado.", "Nothing you change here is saved."),
    ("Procurando o teclado.", "Looking for the keyboard."),

    // Problemas
    ("Outro programa mudou o teclado. O app mostra os valores atuais; refaça o ajuste.", "Another program changed the keyboard. The app now shows the current values; make your change again."),
    ("Não deu para salvar a cópia em Documentos, então nada foi gravado.", "The backup could not be saved to Documents, so nothing was written."),
    ("Algum valor está fora do que o teclado aceita. Nada foi gravado.", "A value is outside what the keyboard accepts. Nothing was written."),
    ("O teclado não aceitou o ajuste. Os valores anteriores foram restaurados.", "The keyboard did not accept the change. The previous values were restored."),
    ("O teclado não aceitou o ajuste nem a volta. Confira os valores e use a cópia em Configurações gerais.", "The keyboard accepted neither the change nor the rollback. Check the values and use the backup in General settings."),
    ("Nenhum TAC75 HE encontrado. Conecte pelo cabo USB.", "No TAC75 HE found. Connect it with the USB cable."),
    ("Este app já está aberto em outra janela, ou há um teste rodando.", "This app is already open in another window, or a test is running."),
    ("O teclado está em atualização. Conclua em Ajustes, na tela Firmware.", "The keyboard is in update mode. Finish in Settings, on the Firmware screen."),
    ("A conexão caiu. O app volta a ler sozinho quando o teclado responder.", "The connection was lost. The app will resume on its own when the keyboard responds."),
    ("Outro programa está usando o teclado. Feche o Akko Hub e aguarde.", "Another program is using the keyboard. Close Akko Hub and wait."),

    // Desenho do teclado
    ("CLIQUE NAS TECLAS PARA SIMULAR O APERTO ATÉ O FUNDO", "CLICK THE KEYS TO SIMULATE A FULL PRESS"),
    ("APERTE CADA TECLA DO TECLADO ATÉ O FUNDO", "PRESS EVERY KEY ON THE KEYBOARD ALL THE WAY DOWN"),
    ("ESCOLHA UMA TECLA PARA REMAPEAR", "CHOOSE A KEY TO REMAP"),
    ("PARA AJUSTAR OS SWITCHES, SELECIONE ALGUMAS TECLAS PRIMEIRO", "TO SET SWITCHES, SELECT SOME KEYS FIRST"),
    ("PARA FAZER AJUSTES, SELECIONE ALGUMAS TECLAS PRIMEIRO", "TO MAKE CHANGES, SELECT SOME KEYS FIRST"),
    ("1 TECLA SELECIONADA", "1 KEY SELECTED"),
    ("{} TECLAS SELECIONADAS", "{} KEYS SELECTED"),

    // Modo digitação
    ("Fn + {} liga o modo digitação: sem Rapid Trigger nem Snap Tap até você apertar de novo. O LED do Scroll Lock acende.", "Fn + {} turns on typing mode: no Rapid Trigger or Snap Tap until you press it again. The Scroll Lock LED lights up."),

    // Teclas avançadas
    ("CLIQUE EM DUAS TECLAS PARA FORMAR UM PAR", "CLICK TWO KEYS TO MAKE A PAIR"),
    ("AGORA CLIQUE NA OUTRA TECLA DO PAR", "NOW CLICK THE OTHER KEY OF THE PAIR"),
    ("SOCD é o nome disso nos jogos e em outros teclados. Vale na camada principal, em cada perfil.", "Games and other keyboards call this SOCD. It works on the main layer, separately in each profile."),
    ("Junta duas teclas opostas, como A e D. Com as duas apertadas, o teclado envia só uma, e você muda de lado sem precisar soltar a primeira.", "Links two opposite keys, like A and D. With both held, the keyboard sends only one, so you can change direction without releasing the first."),
    ("Precisa do firmware 2.20. Atualize na tela Firmware.", "Needs firmware 2.20. Update it on the Firmware screen."),
    ("Agora clique na outra tecla do par com {}.", "Now click the key to pair with {}."),
    ("Clique em duas teclas do desenho para criar um par.", "Click two keys in the drawing to make a pair."),
    ("Criar A + D e W + S", "Add A + D and W + S"),
    ("Proibido no osu! e nos servidores oficiais do CS2. Veja a regra de cada jogo e deixe em um perfil só para ele.", "Not allowed in osu! or on official CS2 servers. Check each game's rules, and keep it in a profile of its own."),
    ("Pares deste perfil", "Pairs in this profile"),
    ("Nenhum. As teclas funcionam cada uma por si.", "None. Every key works on its own."),
    ("Com as duas apertadas, vale", "With both held, send"),
    ("Crie ou escolha um par para mudar a regra dele.", "Add or choose a pair to change its rule."),
    ("A última apertada", "The last one pressed"),
    ("A mais funda", "The deepest one"),
    ("Sempre {}", "Always {}"),
    ("Nenhuma das duas", "Neither"),
    ("Snap tap: ao soltar a última, a outra volta.", "Snap tap: release the last and the other returns."),
    ("A que está mais embaixo, a cada instante.", "Whichever is further down at each moment."),
    ("Não importa qual veio antes.", "No matter which came first."),
    ("Uma cancela a outra.", "One cancels the other."),

    // Atuação e deadzones
    ("Distância que a tecla precisa descer para ser acionada.", "How far the key has to travel before it registers."),
    ("Define a que profundidade as teclas selecionadas são acionadas.", "Sets how deep the selected keys must go to register."),
    ("Definir o ponto de atuação", "Set the actuation point"),
    ("Profundidade exata em que a tecla passa a contar como apertada.", "The exact depth at which the key counts as pressed."),
    ("MUDANDO O PONTO DE ATUAÇÃO DE", "CHANGING THE ACTUATION POINT OF"),
    ("nenhuma tecla", "no keys"),
    ("1 tecla", "1 key"),
    ("{} teclas", "{} keys"),
    ("misto", "mixed"),
    ("Conecte o teclado para testar o ponto de atuação.", "Connect the keyboard to test the actuation point."),
    ("Pressione uma tecla para testar o ponto de atuação.", "Press a key to test the actuation point."),
    ("FEEDBACK VISUAL", "VISUAL FEEDBACK"),
    ("Feedback Visual", "Visual feedback"),
    ("Faixas no começo e no fim do curso em que pequenos movimentos são ignorados.", "Zones at the start and end of the travel where small movements are ignored."),
    ("Evita acionar sem querer no topo e soltar sem querer no fundo.", "Prevents accidental presses at the top and accidental releases at the bottom."),
    ("NO TOPO", "TOP"),
    ("NO FUNDO", "BOTTOM"),
    ("Em todo aperto", "On every press"),
    ("Em aperto rápido", "On fast presses"),
    ("{}, este firmware usa {} mm no lugar da deadzone do fundo.", "{}, this firmware uses {} mm instead of the bottom deadzone."),
    ("A deadzone do fundo é a folga: dentro dela a tecla marca o curso inteiro e não solta.", "The bottom deadzone is slack: inside it the key reads full travel and does not release."),
    ("No firmware original, a do fundo só vale em apertos lentos.", "On the original firmware, the bottom one only works on slow presses."),
    ("Profundidade ao vivo", "Live depth"),
    ("Aperte uma tecla no teclado para ver até onde ela desce.", "Press a key on the keyboard to see how deep it goes."),
    ("Dentro da folga do fundo, a tecla marca o curso inteiro.", "Inside the bottom slack, the key reads full travel."),
    ("O teclado envia a profundidade em passos de cerca de 0,10 mm.", "The keyboard reports depth in steps of about 0.10 mm."),
    ("TECLA {}", "KEY {}"),
    ("Ponto mais fundo: {} mm", "Deepest point: {} mm"),
    ("Amarelo: atuação", "Yellow: actuation"),
    ("Atuação", "Actuation"),
    ("Vermelho: deadzones", "Red: deadzones"),
    ("ACIONADA", "PRESSED"),
    ("SOLTA", "RELEASED"),
    ("Arraste o controle para descer a tecla e ver quando ela aciona e solta.", "Drag the slider to lower the key and see when it presses and releases."),

    // Rapid Trigger
    ("A tecla solta e volta a acionar conforme muda de direção, sem esperar passar por um ponto fixo.", "The key releases and presses again as it changes direction, without waiting to cross a fixed point."),
    ("Ativar o Rapid Trigger", "Enable Rapid Trigger"),
    ("A tecla solta assim que você começa a levantar o dedo e aciona de novo assim que volta a descer. Começa depois do ponto de atuação.", "The key releases as soon as you start lifting your finger and presses again as soon as it goes back down. It starts after the actuation point."),
    ("ATIVO EM", "ACTIVE ON"),
    ("TECLA", "KEY"),
    ("TECLAS", "KEYS"),
    ("Sensibilidade", "Sensitivity"),
    ("Quanto menor a distância, mais cedo a tecla reage. No começo do curso, abaixo de uns 0,15 mm, quem decide é o ruído do sensor.", "The shorter the distance, the sooner the key reacts. Near the top of the travel, below about 0.15 mm, sensor noise sets the limit."),
    ("Usa uma sensibilidade para apertar e outra para soltar.", "Uses one sensitivity for pressing and another for releasing."),
    ("Separar apertar e soltar", "Separate press and release"),
    ("APERTAR", "PRESS"),
    ("SOLTAR", "RELEASE"),
    ("SENSIBILIDADE", "SENSITIVITY"),
    ("ALTA", "HIGH"),
    ("BAIXA", "LOW"),
    ("RT Contínuo", "Continuous RT"),
    ("Ligado, o Rapid Trigger só termina quando a tecla é solta por completo. Desligado, termina no ponto de atuação.", "When on, Rapid Trigger only ends when the key is fully released. When off, it ends at the actuation point."),
    ("O firmware original não tem esta opção. Ela chega com o firmware novo.", "The original firmware does not have this option. It comes with the custom firmware."),

    // Configurações gerais
    ("Ainda não feita", "Not made yet"),
    ("Voltar aos ajustes da cópia", "Restore settings from backup"),
    ("Ligado", "On"),
    ("Desligado", "Off"),
    ("Modelo", "Model"),
    ("Conexão", "Connection"),
    ("Cabo USB", "USB cable"),
    ("Taxa de atualização", "Polling rate"),
    ("Perfil ativo", "Active profile"),
    ("Cópia dos ajustes", "Settings backup"),
    ("Comportamento", "Behavior"),
    ("Teclas com Rapid Trigger", "Keys with Rapid Trigger"),
    ("{} de {}", "{} of {}"),
    ("Gateron (genérico)", "Gateron (generic)"),
    ("Código {}", "Code {}"),
    ("Diferente entre as teclas", "Different across keys"),
    ("Switch configurado", "Configured switch"),
    ("Antitoque acidental", "Anti-mistouch"),
    ("Estabilidade do RT", "RT stability"),
    ("Próprio", "Custom"),
    ("Vale só para este app. O teclado não muda.", "Only affects this app. The keyboard does not change."),

    // Perfis
    ("Perfil {}", "Profile {}"),
    ("Perfis no teclado", "Profiles on the keyboard"),
    ("Os nomes ficam guardados neste computador. O teclado só conhece os números.", "Names are stored on this computer. The keyboard only knows the numbers."),
    ("Clique em um perfil para ativar. O atalho ao lado do nome troca direto no teclado.", "Click a profile to activate it. The shortcut next to the name switches directly on the keyboard."),
    ("Renomear", "Rename"),
    ("ATIVO", "ACTIVE"),
    ("Arquivos", "Files"),
    ("Exportar perfil ativo", "Export active profile"),
    ("Importar para o perfil ativo", "Import into active profile"),
    ("Um arquivo guarda os ajustes, os switches e as duas camadas de teclas do perfil.", "A file stores the profile's settings, switches and both key layers."),
    ("Um arquivo guarda os ajustes e o mapa das teclas. Importar também troca a camada Fn, que vale para os quatro perfis.", "A file stores the settings and the key map. Importing also replaces the Fn layer, which is shared by all four profiles."),
    ("Não deu para guardar o nome em Documentos.", "The name could not be saved to Documents."),
    ("Exportado para {}", "Exported to {}"),
    ("Não deu para exportar em Documentos.", "Could not export to Documents."),
    ("{} importado para este perfil. Ctrl+Z desfaz.", "{} imported into this profile. Ctrl+Z undoes it."),
    ("{} não é um perfil válido. Nada mudou.", "{} is not a valid profile. Nothing changed."),

    // Remapear
    ("Vale enquanto Fn está apertada. É a mesma para os quatro perfis.", "Active while Fn is held. It is shared by all four profiles."),
    ("Vale enquanto Fn está apertada. Cada perfil tem a sua.", "Active while Fn is held. Each profile has its own."),
    ("Nada", "Nothing"),
    ("Igual à principal", "Same as main layer"),
    ("Camada Principal", "Main layer"),
    ("Camada Fn", "Fn layer"),
    ("CAMADAS", "LAYERS"),
    ("Restaurar camada", "Reset layer"),
    ("Remapear Teclas", "Remap keys"),
    ("Clique em uma tecla do teclado e escolha ao lado o que ela faz. Também dá para arrastar.", "Click a key on the keyboard and choose what it does on the right. You can also drag."),
    ("Restaurar tecla", "Reset key"),
    ("Tecla {}", "Key {}"),
    ("Agora", "Now"),
    ("De fábrica", "Default"),
    ("Camada de fábrica", "Default layer"),
    ("1 tecla alterada", "1 key changed"),
    ("{} teclas alteradas", "{} keys changed"),
    ("Nenhuma tecla é Fn: os atalhos da camada Fn deixam de funcionar.", "No key is set to Fn: the Fn layer shortcuts will stop working."),
    ("Buscar uma tecla", "Search for a key"),
    ("Nenhuma tecla com esse nome.", "No key with that name."),

    // Switches
    ("Peça que encurta o curso. O tamanho dela é descontado do curso do switch.", "A part that shortens the travel. Its size is subtracted from the switch travel."),
    ("O firmware da Akko não usa o switch de cada tecla. Isto precisa do firmware próprio, em Firmware.", "The Akko firmware does not use a switch per key. This needs the custom firmware, under Firmware."),
    ("Os switches apagados e o espaçador precisam do firmware 1.04. Atualize na tela Firmware.", "The dimmed switches and the spacer need firmware 1.04. Update on the Firmware screen."),
    ("Buscar um switch", "Search for a switch"),
    ("Atribuir switches", "Assign switches"),
    ("Selecione teclas no desenho e escolha o switch que está nelas. Cada tecla pode ter um diferente.", "Select keys on the drawing and choose the switch installed in them. Each key can have a different one."),
    ("Nenhum switch com esse nome.", "No switch with that name."),
    ("Não achou o seu? Use um com o mesmo curso, de preferência da mesma marca. Os milímetros de cada switch são estimados pelo curso.", "Can't find yours? Use one with the same travel, preferably from the same brand. The millimeters for each switch are estimated from its travel."),
    ("curso suposto", "assumed travel"),
    ("Todas as marcas", "All brands"),
    ("Filtrar por marca", "Filter by brand"),
    ("Outros", "Other"),
    ("Genérico", "Generic"),
    ("Espaçadores", "Spacers"),
    ("Se você usa espaçadores, selecione essas teclas e informe o tamanho exato.", "If you use spacers, select those keys and enter the exact size."),
    ("TAMANHO", "SIZE"),
    ("Em passos de {} mm.", "In steps of {} mm."),
    ("Depois de pôr ou tirar um espaçador, calibre essas teclas de novo.", "After adding or removing a spacer, calibrate those keys again."),

    // Calibração
    ("Quando calibrar", "When to calibrate"),
    ("Depois de trocar um switch, pôr ou tirar um espaçador, ou se o fundo não marcar o curso inteiro.", "After changing a switch, adding or removing a spacer, or if the bottom does not read full travel."),
    ("Teclas com espaçador", "Keys with a spacer"),
    ("Auto calibração", "Auto calibration"),
    ("Precisa do firmware 1.20. Atualize na tela Firmware.", "Needs firmware 1.20. Update it on the Firmware screen."),
    ("O teclado aprende o fundo de cada tecla com os seus apertos completos, e só muda com ela solta.", "The keyboard learns where each key bottoms out from your full presses, and only changes it while the key is up."),
    ("Este firmware usa a escala dele, de {} mm, e não o curso real do switch.", "This firmware uses its own {} mm scale, not the real switch travel."),
    ("Calibração guiada", "Guided calibration"),
    ("Mede cada tecla solta e no fundo, para que os valores correspondam ao seu teclado.", "Measures each key at rest and fully pressed, so the values match your keyboard."),
    ("Teclado solto por 2 segundos", "Hands off the keyboard for 2 seconds"),
    ("Apertar cada tecla até o fundo, sem forçar", "Press each key all the way down, without forcing it"),
    ("Concluir para salvar", "Finish to save"),
    ("Apertar cada tecla uma vez até o fundo, como você usa", "Press each key once all the way down, as you normally do"),
    ("Segurar um instante no fundo, até ficar verde ao soltar", "Hold it at the bottom for a moment; it turns green on release"),
    ("Concluir para salvar, ou cancelar para manter a atual", "Finish to save, or cancel to keep the current one"),
    ("Simular calibração", "Simulate calibration"),
    ("Calibrar", "Calibrate"),
    ("Isto substitui a calibração atual", "This replaces the current calibration"),
    ("Não dá para desfazer: o teclado não aceita a calibração antiga de volta. Os ajustes e os mapas de teclas não mudam.", "This cannot be undone: the keyboard does not take the old calibration back. Your settings and key maps do not change."),
    ("Solte todas as teclas antes de começar. Durante a calibração o teclado não digita.", "Release all keys before you start. The keyboard does not type during calibration."),
    ("Substituir e calibrar", "Replace and calibrate"),
    ("Cancelar", "Cancel"),
    ("Não encoste no teclado", "Do not touch the keyboard"),
    ("Medindo a posição de repouso das teclas.", "Measuring the resting position of the keys."),
    ("Aperte cada tecla até o fundo", "Press each key all the way down"),
    ("Um aperto por tecla, segurando um instante no fundo. Ela fica verde ao soltar. Se não ficar, o aperto foi raso: repita. As que não ficarem verdes mantêm o fundo antigo.", "One press per key, holding it at the bottom for a moment. It turns green on release. If it does not, the press was too shallow: repeat it. Keys that do not turn green keep their old bottom."),
    ("As teclas medidas ficam verdes. Na demonstração, clique ou arraste no desenho.", "Measured keys turn green. In the demo, click or drag on the drawing."),
    ("Desça devagar até encostar no fundo, sem bater nem forçar: vale o ponto mais fundo. O verde só diz que a tecla foi medida. As que você não apertar mantêm o fundo antigo.", "Go down slowly until you touch the bottom, without slamming or forcing: the deepest point counts. Green only means the key was measured. Keys you do not press keep their old bottom."),
    ("{} DE {} TECLAS", "{} OF {} KEYS"),
    ("Concluir", "Finish"),
    ("Simulação concluída", "Simulation finished"),
    ("Calibração salva", "Calibration saved"),
    ("Nada foi gravado.", "Nothing was written."),
    (" O repouso foi medido em todas.", " The resting position was measured on all of them."),
    ("{} de {} teclas com fundo novo.{}", "{} of {} keys have a new bottom.{}"),
    ("Repetir", "Repeat"),

    // Firmware
    ("O Akko Cloud Driver está aberto e fala com o teclado. Feche-o também na bandeja do Windows e tente de novo. Nada foi mudado.", "Akko Cloud Driver is open and talking to the keyboard. Close it, including in the Windows tray, and try again. Nothing was changed."),
    ("Deixe só um TAC75 HE conectado, pelo cabo. Nada foi mudado.", "Leave only one TAC75 HE connected, by cable. Nothing was changed."),
    ("Não deu para copiar os ajustes para Documentos. Nada foi mudado.", "The settings could not be backed up to Documents. Nothing was changed."),
    ("Os sensores deste teclado não estão onde este firmware espera. Nada foi mudado.", "This keyboard's sensors are not where this firmware expects them. Nothing was changed."),
    ("O teclado não entrou em atualização. Tire e ponha o cabo. Se ele não voltar a digitar, instale de novo.", "The keyboard did not enter update mode. Unplug the cable and plug it back in. If it does not type again, reinstall."),
    ("A gravação não terminou. O teclado continua em atualização e não digita: tente de novo.", "Flashing did not finish. The keyboard is still in update mode and does not type: try again."),
    ("O firmware foi gravado, mas o teclado não respondeu. Tire e ponha o cabo. Se precisar, repita até 4 vezes: ele volta sozinho para atualização.", "The firmware was flashed, but the keyboard did not respond. Unplug the cable and plug it back in. If needed, repeat up to 4 times: it returns to update mode on its own."),
    ("O firmware foi gravado, mas os sensores não batem e ele não foi aprovado. Ligando e desligando 4 vezes, o teclado volta para atualização.", "The firmware was flashed, but the sensors do not match and it was not approved. Unplug and replug the keyboard 4 times to return it to update mode."),
    ("Este arquivo não é a 5.02 oficial do TAC75 HE.", "This file is not the official 5.02 for the TAC75 HE."),
    ("Firmware próprio", "Custom firmware"),
    ("Concluir a instalação", "Finish installation"),
    ("Atualizar", "Update"),
    ("Instalar de novo", "Reinstall"),
    ("Instalar", "Install"),
    ("Folga no fundo que funciona em qualquer velocidade, curva para o seu switch, calibração por aperto e Rapid Trigger contínuo.", "Bottom slack that works at any speed, a curve for your switch, press-based calibration and continuous Rapid Trigger."),
    ("A luz é de uma cor só, sem efeitos. Não tem troca WASD nem roda do mouse.", "The lighting is a single color, with no effects. It has no WASD swap or mouse wheel."),
    ("O teclado está em atualização e não digita até receber um firmware.", "The keyboard is in update mode and will not type until it receives a firmware."),
    ("Copiando ajustes e calibração", "Backing up settings and calibration"),
    ("Entrando em atualização", "Entering update mode"),
    ("Esperando o teclado voltar", "Waiting for the keyboard to come back"),
    ("Não tire o cabo", "Do not unplug the cable"),
    ("Os sensores foram conferidos. Seus ajustes, perfis e calibração continuam no teclado.", "The sensors were checked. Your settings, profiles and calibration are still on the keyboard."),
    ("Os sensores foram conferidos e a calibração da Akko foi aproveitada. Para trazer seus ajustes, use Configurações gerais, em Voltar aos ajustes da cópia. Depois, faça a calibração guiada.", "The sensors were checked and Akko's calibration was reused. To bring your settings back, go to General settings and use Restore settings from backup. Then run the guided calibration."),
    ("Pronto", "Done"),
    ("Fechar", "Close"),
    ("Não terminou", "Did not finish"),
    ("Tentar de novo", "Try again"),
    ("Nenhum, em atualização", "None, in update mode"),
    ("Nenhum teclado conectado", "No keyboard connected"),
    ("Neste teclado", "On this keyboard"),
    ("Vem com o app", "Included with the app"),

    // Troca de firmware
    ("Este TAC75 HE tem a outra placa, da BY Tech. Ela é igual por fora, mas o TEC e o firmware dele não servem nela.", "This TAC75 HE has the other board, made by BY Tech. It looks the same, but TEC and its firmware do not work on it."),
    ("O teclado conectado é de outro modelo. O TEC só funciona no Akko TAC75 HE.", "The connected keyboard is a different model. TEC only works with the Akko TAC75 HE."),
    ("Este teclado tem a versão {} da Akko, que o TEC não conhece. Ela pode ser de uma placa diferente, então o firmware próprio não pode ser instalado. Nada foi mudado.", "This keyboard has Akko version {}, which TEC does not know. It may belong to a different board, so the custom firmware cannot be installed. Nothing was changed."),
    ("O teclado entrou em atualização, e nesse estado ele não diz o modelo. Nada foi mudado. Tente de novo.", "The keyboard went into update mode, where it does not tell its model. Nothing was changed. Try again."),
    ("Não deu para baixar a 5.02 da Akko, e sem ela não há como voltar. Confira a internet, ou use um arquivo. Nada foi mudado.", "Could not download Akko's 5.02, and without it there is no way back. Check your internet connection, or use a file. Nothing was changed."),
    ("A 5.02 da Akko está guardada no PC.", "Akko's 5.02 is saved on this PC."),
    ("O FIRMWARE ATUAL SERÁ APAGADO E TROCADO PELA 5.02 OFICIAL DA AKKO.", "THE CURRENT FIRMWARE WILL BE ERASED AND REPLACED WITH AKKO'S OFFICIAL 5.02."),
    ("O FIRMWARE ATUAL SERÁ APAGADO E TROCADO PELA VERSÃO NOVA.", "THE CURRENT FIRMWARE WILL BE ERASED AND REPLACED WITH THE NEW VERSION."),
    ("O FIRMWARE ORIGINAL DA AKKO SERÁ APAGADO, E NÃO DÁ PARA COPIÁ-LO ANTES.", "AKKO'S ORIGINAL FIRMWARE WILL BE ERASED, AND IT CANNOT BE BACKED UP FIRST."),
    ("NESTE ESTADO O TECLADO NÃO DIZ O MODELO. SÓ CONTINUE SE ELE FOR O AKKO TAC75 HE COM FIO: EM OUTRO TECLADO, ISTO PODE INUTILIZÁ-LO.", "IN THIS STATE THE KEYBOARD DOES NOT TELL ITS MODEL. ONLY CONTINUE IF IT IS THE WIRED AKKO TAC75 HE: ON ANOTHER KEYBOARD, THIS CAN BRICK IT."),
    ("SE ALGO DER MUITO ERRADO, SÓ ABRINDO O TECLADO PARA RECUPERAR.", "IF SOMETHING GOES VERY WRONG, THE ONLY WAY TO RECOVER IS TO OPEN THE KEYBOARD."),
    ("ESTA VOLTA NUNCA FOI TESTADA EM UM TECLADO DE VERDADE, SÓ EM UM SIMULADO.", "GOING BACK HAS NEVER BEEN TESTED ON A REAL KEYBOARD, ONLY ON A SIMULATED ONE."),
    ("ESTE FIRMWARE SÓ FOI TESTADO EM UM TECLADO.", "THIS FIRMWARE HAS ONLY BEEN TESTED ON ONE KEYBOARD."),
    ("AJUSTES, PERFIS E CALIBRAÇÃO CONTINUAM NO TECLADO.", "SETTINGS, PROFILES AND CALIBRATION STAY ON THE KEYBOARD."),
    ("OS QUATRO PERFIS SERÃO APAGADOS. O APP SÓ TRAZ DE VOLTA O ATIVO: EXPORTE OS OUTROS ANTES.", "ALL FOUR PROFILES WILL BE ERASED. THE APP ONLY RESTORES THE ACTIVE ONE: EXPORT THE OTHERS FIRST."),
    ("NÃO TIRE O CABO NEM DESLIGUE O PC ATÉ TERMINAR. O TECLADO NÃO DIGITA NESSE TEMPO.", "DO NOT UNPLUG THE CABLE OR TURN OFF THE PC UNTIL IT FINISHES. THE KEYBOARD CANNOT TYPE IN THE MEANTIME."),
    ("Conferindo se é o teclado certo…", "Checking that this is the right keyboard…"),
    ("Teclado reconhecido: Akko TAC75 HE, ID 2782, firmware {}, com as 83 teclas no lugar certo.", "Keyboard recognized: Akko TAC75 HE, ID 2782, firmware {}, with all 83 keys in the right place."),
    ("ENTENDI OS RISCOS: APAGAR E GRAVAR", "I UNDERSTAND THE RISKS: ERASE AND FLASH"),
    ("LEIA O AVISO: {} s", "READ THE WARNING: {} s"),
    ("ATENÇÃO: ISTO PODE INUTILIZAR O SEU TECLADO", "WARNING: THIS CAN BRICK YOUR KEYBOARD"),
    ("Baixando a 5.02 da Akko", "Downloading Akko's 5.02"),
    ("Ela vem do servidor da própria Akko, e o TEC confere se é a oficial.", "It comes from Akko's own server, and TEC checks that it is the official one."),
    ("Guardando a 5.02 da Akko, para poder voltar", "Saving Akko's 5.02, so you can go back"),
    ("Voltar ao firmware da Akko", "Go back to Akko's firmware"),
    ("Usar um arquivo", "Use a file"),
    ("VOLTAR À AKKO", "BACK TO AKKO"),
    ("Grava a 5.02 oficial, que o TEC baixa do servidor da Akko e guarda no PC. A 5.03 original não pode ser copiada nem baixada.", "Flashes the official 5.02, which TEC downloads from Akko's server and keeps on this PC. The original 5.03 cannot be backed up or downloaded."),
    ("O teclado está com a 5.02 da Akko. Para trazer seus ajustes, use Configurações gerais, em Voltar aos ajustes da cópia.", "The keyboard now has Akko's 5.02. To bring your settings back, use General settings, under Restore the backup."),

    // Luz
    ("Uma cor só para todas as teclas. Embaixo, ela fica mais clara, até o branco.", "One color for every key. Towards the bottom it gets paler, down to white."),
    ("Brilho", "Brightness"),
    ("Em 100%, a luz é igual à máxima do firmware da Akko. A cor troca aos poucos, para não mexer com os sensores.", "At 100%, the light matches the maximum of Akko's firmware. The color changes gradually, so it does not disturb the sensors."),
    ("Fn + L liga e desliga a luz no teclado.", "Fn + L turns the light on and off from the keyboard."),
    ("LEDs brancos", "White LEDs"),
    ("Aceso com o Caps Lock ligado", "Lit while Caps Lock is on"),
    ("Aceso com o Scroll Lock ligado", "Lit while Scroll Lock is on"),
    ("Trava do Windows", "Windows lock"),
    ("Fn + Win liga e desliga", "Fn + Win turns it on and off"),
    ("Precisa do firmware 1.08. Atualize na tela Firmware.", "Needs firmware 1.08. Update on the Firmware screen."),
    ("Com o firmware da Akko, a luz é ajustada no programa dela ou pelos atalhos com Fn.", "With Akko's firmware, the lighting is set in its own program or with the Fn shortcuts."),

    // Teclas e ações
    ("Letras e números", "Letters and numbers"),
    ("Símbolos", "Symbols"),
    ("Edição e navegação", "Editing and navigation"),
    ("Modificadores", "Modifiers"),
    ("Função", "Function"),
    ("Teclado numérico", "Numpad"),
    ("Mouse", "Mouse"),
    ("Mídia e atalhos", "Media and shortcuts"),
    ("Outra", "Other"),
    ("Espaço", "Space"),
    ("Tocar", "Play"),
    ("Próxima", "Next"),
    ("Anterior", "Previous"),
    ("Parar", "Stop"),
    ("Mudo", "Mute"),
    ("E-mail", "Email"),
    ("Buscar", "Search"),
    ("Site", "Browser"),
    ("Clique E", "L-Click"),
    ("Clique D", "R-Click"),
    ("Clique M", "M-Click"),
    ("Voltar", "Back"),
    ("Avançar", "Forward"),
    ("Rolar ↑", "Scroll ↑"),
    ("Rolar ↓", "Scroll ↓"),
    ("Perfil 1", "Profile 1"),
    ("Perfil 2", "Profile 2"),
    ("Perfil 3", "Profile 3"),
    ("Perfil 4", "Profile 4"),
    ("Trava Win", "Win Lock"),
    ("Luz", "Light"),
    ("Digitar", "Typing"),
    ("Luz +", "Light +"),
    ("Luz -", "Light -"),
    ("Vel. +", "Speed +"),
    ("Vel. -", "Speed -"),
    ("Cor", "Color"),
];
