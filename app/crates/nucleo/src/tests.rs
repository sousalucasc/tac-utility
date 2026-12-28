use model::{KeyEngine, KeySettings};

use super::*;

const TIKKEN: u8 = 0;
/// Curva 0 da Akko, a que o teclado usa hoje.
const AKKO: u8 = 1;
const CAL: Calibration = Calibration { rest: 1000, bottom: 2600 };

fn config() -> Config {
    Config {
        actuation: 400,
        top_deadzone: 0,
        bottom_deadzone: 150,
        press: 100,
        release: 100,
        rapid_trigger: true,
        continuous: false,
    }
}

/// Leitura que dá a profundidade pedida.
fn reading(curve: Curve, depth: u16) -> u16 {
    (CAL.rest..=CAL.bottom).find(|r| curve.depth(CAL, *r) >= depth).unwrap()
}

/// Fundo em uso no firmware da Akko (rotina 0x0800DCB8 da 5.02): desce sozinho
/// até a leitura mais funda do aperto e só volta com a tecla solta.
struct Stock {
    bottom: u16,
}

impl Stock {
    fn depth(&mut self, curve: Curve, reading: u16) -> u16 {
        self.bottom = self.bottom.max(reading);
        curve.depth(Calibration { bottom: self.bottom, ..CAL }, reading)
    }
}

/// O caso da tecla M: a batida passa do fundo calibrado e a tecla assenta nele.
#[test]
fn apertar_ate_o_fundo_mostra_o_curso_inteiro() {
    let hit = [1000, 1800, 2690, 2660, 2620, 2600, 2595, 2600];
    let akko = Curve::new(AKKO).unwrap();
    let mut stock = Stock { bottom: CAL.bottom };
    let old: Vec<u16> = hit.iter().map(|r| stock.depth(akko, *r)).collect();
    assert_eq!(old[2], 3500, "marca o fundo na batida");
    assert!(*old.last().unwrap() < 3450, "e cai com a tecla ainda no fundo: {old:?}");

    for index in [AKKO, TIKKEN] {
        let curve = Curve::new(index).unwrap();
        let travel = curve.travel();
        let shown: Vec<u16> = hit.iter().map(|r| config().shown(curve.depth(CAL, *r), travel)).collect();
        assert!(shown[2..].iter().all(|d| *d == travel), "{shown:?}");
    }
}

#[test]
fn oscilar_na_folga_nunca_solta_em_nenhuma_velocidade() {
    let curve = Curve::new(TIKKEN).unwrap();
    let edge = reading(curve, 4000 - 150);
    for step in [1, 7, 40, 400] {
        let mut state = State::default();
        let mut r = CAL.rest;
        while r < 2700 {
            state.update(&config(), curve.depth(CAL, r), 4000);
            r += step;
        }
        for i in 0..1000u16 {
            let r = edge + (i * 37) % (2700 - edge);
            assert!(state.update(&config(), curve.depth(CAL, r), 4000), "passo {step}, leitura {r}");
        }
        // Fora da folga, a sensibilidade vale normalmente.
        assert!(state.update(&config(), 3750, 4000));
        assert!(!state.update(&config(), 3749, 4000));
    }
}

/// Um dedo parado no ponto de atuação treme, e o sensor tem ruído.
#[test]
fn tremer_no_ponto_de_atuacao_e_um_toque_so() {
    for actuation in [100, 200, 400, 1600, 2000] {
        for (rapid_trigger, continuous) in [(false, false), (true, false), (true, true)] {
            for top_deadzone in [0, 200.min(actuation)] {
                let c = Config { actuation, top_deadzone, rapid_trigger, continuous, ..config() };
                let (mut state, mut was, mut changes) = (State::default(), false, 0);
                let shake = 40.min(actuation as i32 / 2 - 10);
                let mut feel = |depth: i32| {
                    let now = state.update(&c, depth.max(0) as u16, 4000);
                    changes += (now != was) as u32;
                    was = now;
                };
                (0..actuation as i32).for_each(&mut feel);
                (0..2000).for_each(|i| feel(actuation as i32 + (i * 37) % (2 * shake + 1) - shake));
                (0..=actuation as i32).rev().for_each(&mut feel);
                assert_eq!(changes, 2, "{c:?}");
            }
        }
    }
}

/// O app simula o firmware com `KeyEngine`; os dois precisam concordar sempre.
#[test]
fn igual_ao_simulador_do_app() {
    let mut seed = 0x2545_F491u32;
    let mut random = |limit: u32| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed % limit
    };
    for _ in 0..500 {
        let c = Config {
            actuation: 100 + random(3400) as u16,
            top_deadzone: random(500) as u16,
            bottom_deadzone: random(500) as u16,
            press: 50 + random(1000) as u16,
            release: 50 + random(1000) as u16,
            rapid_trigger: random(4) != 0,
            continuous: random(2) == 0,
        };
        let s = KeySettings {
            actuation: c.actuation,
            rapid_trigger: c.rapid_trigger,
            direct: false,
            split: true,
            press: c.press,
            release: c.release,
            continuous: c.continuous,
            top_deadzone: c.top_deadzone,
            bottom_deadzone: c.bottom_deadzone,
            switch: 0,
            spacer: 0,
        };
        let (mut state, mut engine, mut depth) = (State::default(), KeyEngine::default(), 0i32);
        for _ in 0..2000 {
            depth = (depth + random(601) as i32 - 300).clamp(0, 4000);
            assert_eq!(state.update(&c, depth as u16, 4000), engine.update(depth as u16, &s, 4000), "{c:?}");
        }
    }
}

/// Apertos reais da tecla D: o firmware da Akko soltou dentro da deadzone.
#[test]
fn medicoes_reais_nao_soltam_na_folga() {
    let run = include_str!("../../../../tac75-specs/dados/medicao-1-tecla-D.csv");
    let c = Config { bottom_deadzone: 300, press: 200, release: 200, ..config() };
    let (mut state, mut was, mut releases) = (State::default(), false, 0);
    for line in run.lines() {
        let f: Vec<&str> = line.split(',').collect();
        if f[1] != "z" || f[3].trim() != "1" {
            continue;
        }
        let depth = f[2].parse::<u16>().unwrap() * 5;
        let now = state.update(&c, depth, 3500);
        if was && !now {
            releases += 1;
            assert!(depth < 3200, "soltou em {depth}");
        }
        was = now;
    }
    assert!(releases > 0);
}

#[test]
fn curvas_crescem_e_terminam_no_curso() {
    let travels: Vec<u16> = (0..).map_while(Curve::new).map(Curve::travel).collect();
    let listed: Vec<u16> = model::SWITCHES.iter().map(|s| s.travel).collect();
    assert_eq!(travels, listed, "a lista do app segue a ordem das curvas");
    for curve in (0..).map_while(Curve::new) {
        let depths: Vec<u16> = (0..=4095).map(|r| curve.depth(CAL, r)).collect();
        assert!(depths.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!((depths[1000], depths[2600], depths[4095]), (0, curve.travel(), curve.travel()));
    }
}

/// O espaçador corta o fim do curso: a mesma força do ímã continua valendo a
/// mesma profundidade, e só o fundo muda de lugar.
#[test]
fn espacador_encurta_o_curso_sem_mudar_o_resto() {
    let plain = Curve::new(TIKKEN).unwrap();
    for units in 1..=40u8 {
        let short = plain.with_spacer(units);
        assert_eq!(short.travel(), 4000 - 50 * units as u16);
        let bottom = reading(plain, short.travel());
        let calibration = Calibration { bottom, ..CAL };
        for r in CAL.rest..=bottom {
            let (a, b) = (short.depth(calibration, r), plain.depth(CAL, r));
            assert!(a.abs_diff(b) <= 25, "{units}: {r} dá {a}, e sem espaçador {b}");
        }
        assert_eq!(short.depth(calibration, bottom), short.travel());
        assert_eq!(short.depth(calibration, 4095), short.travel());
    }
}

#[test]
fn calibracao_ruim_nao_dispara_a_tecla() {
    let curve = Curve::new(TIKKEN).unwrap();
    for (rest, bottom) in [(0, 0), (2000, 1000), (1000, 1499), (65535, 65535), (65535, 0)] {
        for r in [0, 1200, 4095, 65535] {
            assert_eq!(curve.depth(Calibration { rest, bottom }, r), 0);
        }
    }
    assert_eq!(curve.depth(Calibration { rest: 0, bottom: 65535 }, 65535), 4000);
}

#[test]
fn recusa_configuracao_impossivel() {
    assert!(config().is_valid(4000));
    let bad = [
        Config { actuation: 0, ..config() },
        Config { actuation: 3850, ..config() },
        Config { top_deadzone: 500, ..config() },
        Config { bottom_deadzone: 4000, ..config() },
        Config { release: 0, ..config() },
        Config { press: 3900, ..config() },
    ];
    for c in bad {
        assert!(!c.is_valid(4000), "{c:?}");
    }
}

/// Um aperto com batida até `peak` que assenta em `settled`, com tremor. Diz se
/// ele contou.
fn press(b: &mut BottomCalibration, peak: u16, settled: u16) -> bool {
    for r in (1000..peak).step_by(90) {
        b.feed(r);
    }
    for i in 0..60 {
        b.feed(settled + i % 5);
    }
    let counted = (1000..settled).rev().step_by(90).filter(|r| b.feed(*r)).count();
    assert!(counted <= 1, "um aperto conta no máximo uma vez");
    counted == 1
}

#[test]
fn um_aperto_calibra_pelo_assentado_e_nao_pela_batida() {
    let mut b = BottomCalibration::new(1000, 1100, 8, 40);
    assert_eq!(b.result(), None);
    assert!(press(&mut b, 2720, 2600));
    assert!((2600..2606).contains(&b.result().unwrap()));
    // Apertar de novo, mais raso mas completo, faz os dois chegarem ao fundo.
    assert!(press(&mut b, 2720, 2570));
    let bottom = b.result().unwrap();
    assert!((2570..2576).contains(&bottom), "{bottom}");
    let curve = Curve::new(TIKKEN).unwrap();
    assert_eq!(curve.depth(Calibration { rest: 1000, bottom }, 2600), 4000);
}

#[test]
fn aperto_pela_metade_nao_vira_fundo() {
    let mut b = BottomCalibration::new(1000, 1100, 8, 40);
    assert!(!press(&mut b, 1900, 1900), "não chega a 3/4 do fundo conhecido");
    assert_eq!(b.result(), None);
    assert!(press(&mut b, 2700, 2600));
    assert!(!press(&mut b, 2150, 2150), "passa do mínimo, mas é raso perto do outro");
    assert!((2600..2606).contains(&b.result().unwrap()));
    // Um primeiro aperto meio raso é trocado pelo completo.
    let mut b = BottomCalibration::new(1000, 1100, 8, 40);
    assert!(press(&mut b, 2150, 2150));
    assert!(press(&mut b, 2700, 2600));
    assert!((2600..2606).contains(&b.result().unwrap()));
}

/// Aperta até `at`, com a batida passando do ponto, segura e solta.
fn tap(learn: &mut Learn, at: u16, span: u16) -> Option<u16> {
    let way = (0..at).step_by(80).chain([at + 60, at + 30]).chain((0..60).map(|i| at + i % 4));
    way.for_each(|offset| assert_eq!(learn.feed(offset, false, span, 500), None, "nunca muda durante o aperto"));
    (0..at).rev().step_by(80).for_each(|offset| assert_eq!(learn.feed(offset, false, span, 500), None));
    learn.feed(0, true, span, 500)
}

/// Apertos até o fundo `real`, com força diferente em cada um, até aprender.
fn taps(real: u16, span: u16) -> Option<(u32, u16)> {
    let mut learn = Learn::default();
    (1..200).find_map(|n| tap(&mut learn, real - 12 + (n * 7 % 25) as u16, span).map(|found| (n, found)))
}

#[test]
fn fundo_se_ajusta_com_o_uso() {
    assert_eq!(taps(750, 750), None, "o certo fica como está");
    for span in [600, 700, 800, 950] {
        let (n, found) = taps(750, span).unwrap();
        assert!((735..765).contains(&found), "de {span} para {found}");
        assert!(n <= 40, "{span}: {n} apertos");
    }
    assert!(taps(750, 600).unwrap().0 < taps(750, 950).unwrap().0, "raso demais é corrigido antes");
}

#[test]
fn meio_aperto_nao_vira_fundo_aprendido() {
    let mut learn = Learn::default();
    // Digitação leve: para cada vez em um lugar, e às vezes vai até o fim.
    for n in 0..3000u32 {
        let at = 520 + (n.wrapping_mul(2654435761) >> 16) % 200;
        assert_eq!(tap(&mut learn, if n % 9 == 0 { 750 } else { at as u16 }, 750), None, "aperto {n}");
    }
    // Raso demais para ser um fundo.
    let mut learn = Learn::default();
    assert!((0..200).all(|_| tap(&mut learn, 400, 750).is_none()));
    // Toque que não para no fundo não conta.
    let mut learn = Learn::default();
    for _ in 0..200 {
        for offset in (0..900).step_by(60).chain((0..900).rev().step_by(60)) {
            assert_eq!(learn.feed(offset, false, 750, 500), None);
        }
        assert_eq!(learn.feed(0, true, 750, 500), None);
    }
}

/// Uma tecla no Direct Trigger, que já mediu o próprio ruído parada.
struct Finger {
    state: State,
    direct: Direct,
    config: Config,
}

impl Finger {
    fn new(sensitivity: u16) -> Self {
        let mut direct = Direct::default();
        (0..3000).for_each(|i| {
            direct.filter(CAL.rest + i % 3, true);
        });
        let config = Config { actuation: 100, press: sensitivity, release: sensitivity, continuous: true, ..config() };
        Finger { state: State::default(), direct, config }
    }

    /// Uma leitura nova, a cada 0,19 ms no teclado.
    fn feel(&mut self, reading: u16) -> bool {
        let curve = Curve::new(TIKKEN).unwrap();
        let r = self.direct.filter(reading, false);
        let depth = curve.depth(CAL, r);
        let margin = curve.depth(CAL, r + self.direct.margin()) - depth;
        self.state.update_direct(&mut self.direct, &self.config, depth, 4000, margin)
    }

    /// Vai até `reading` em `steps` leituras e devolve em qual mudou de estado.
    fn slide(&mut self, from: u16, to: u16, steps: u16) -> Option<u16> {
        let was = self.feel(from);
        (1..=steps).find(|i| {
            let at = from as i32 + (to as i32 - from as i32) * *i as i32 / steps as i32;
            self.feel(at as u16) != was
        })
    }
}

#[test]
fn direct_dedo_rapido_precisa_de_menos_distancia() {
    let moved = |steps: u16| {
        let mut finger = Finger::new(100);
        finger.slide(CAL.rest, 1900, 100);
        (0..200).for_each(|_| assert!(finger.feel(1900)));
        300 * finger.slide(1900, 1600, steps).unwrap() as u32 / steps as u32
    };
    let (fast, slow) = (moved(60), moved(3000));
    assert!(fast < slow, "rápido {fast}, devagar {slow}");
}

#[test]
fn direct_ignora_leitura_errada_e_tremida_depois_do_toque() {
    let mut finger = Finger::new(50);
    finger.slide(CAL.rest, 1900, 60);
    (0..100).for_each(|_| assert!(finger.feel(1900)));
    for i in 0..400 {
        assert!(finger.feel(if i % 20 == 0 { 1500 } else { 1900 }), "uma leitura solta");
    }
    // Logo depois de soltar, um repique pequeno não aperta de novo.
    let at = 1900 - 300 * finger.slide(1900, 1600, 60).unwrap() / 60;
    for i in 0..20 {
        assert!(!finger.feel(at + [0, 6, 12, 6][i % 4]), "repique {i}");
    }
    // Um toque de verdade, sim.
    assert!(finger.slide(at, at + 200, 40).is_some());
}

#[test]
fn direct_mede_o_ruido_da_tecla() {
    let noisy = |size: u16| {
        let mut direct = Direct::default();
        (0..5000u32).for_each(|i| {
            direct.filter(CAL.rest + (i.wrapping_mul(2654435761) >> 20) as u16 % (size + 1), true);
        });
        direct.margin()
    };
    assert_eq!(noisy(0), 8, "nunca menos que o mínimo");
    assert!(noisy(40) > noisy(10), "{} e {}", noisy(40), noisy(10));
    assert!(noisy(400) <= 48, "nem mais que o máximo");
}
