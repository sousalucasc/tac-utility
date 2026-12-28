//! Tela Teclas Avançadas: pares de SOCD, como o snap tap em A e D.

use gpui::{div, prelude::*, px, Context, Div, Stateful};
use model::{Rule, Socd, KEYS, MAX_SOCD};

use crate::{
    icons::Icon,
    lang::{name, tr, trf},
    studio::Studio,
    theme as t,
    widgets::{button, card, card_title, icon_button, notice, text, Tone},
};

const HELP: &str = "SOCD é o nome disso nos jogos e em outros teclados. Vale na camada principal, em cada perfil.";
/// Os pares de andar, na maioria dos jogos.
const MOVEMENT: [[&str; 2]; 2] = [["A", "D"], ["W", "S"]];

fn key_name(key: usize) -> String {
    name(KEYS[key].label)
}

fn rule_name(rule: Rule, keys: [usize; 2]) -> String {
    match rule {
        Rule::Last => tr("A última apertada").into(),
        Rule::Deepest => tr("A mais funda").into(),
        Rule::First => trf("Sempre {}", &[&key_name(keys[0])]),
        Rule::Second => trf("Sempre {}", &[&key_name(keys[1])]),
        Rule::Neither => tr("Nenhuma das duas").into(),
    }
}

fn rule_about(rule: Rule) -> &'static str {
    match rule {
        Rule::Last => tr("Snap tap: ao soltar a última, a outra volta."),
        Rule::Deepest => tr("A que está mais embaixo, a cada instante."),
        Rule::First | Rule::Second => tr("Não importa qual veio antes."),
        Rule::Neither => tr("Uma cancela a outra."),
    }
}

impl Studio {
    pub fn has_socd(&self) -> bool {
        self.keyboard_data().is_none_or(|k| k.snapshot.has_socd())
    }

    fn can_pair(&self) -> bool {
        self.has_socd() && self.can_edit()
    }

    /// Clique em uma tecla do desenho: escolhe o par dela, ou começa e completa
    /// um novo.
    pub fn pick_for_pair(&mut self, key: usize) {
        if !self.can_pair() {
            return;
        }
        if let Some(pair) = self.profile.settings.pair_of(key) {
            (self.pair, self.pairing) = (pair, None);
            return;
        }
        match self.pairing.take() {
            Some(first) if first != key => self.add_pairs(vec![[first, key]]),
            Some(_) => {}
            None if self.profile.settings.socd.len() < MAX_SOCD => self.pairing = Some(key),
            None => {}
        }
    }

    fn add_pairs(&mut self, pairs: Vec<[usize; 2]>) {
        self.change(|this| {
            for keys in pairs {
                this.profile.settings.socd.push(Socd { keys, rule: Rule::Last });
            }
            this.pair = this.profile.settings.socd.len() - 1;
        });
    }

    fn remove_pair(&mut self, pair: usize) {
        self.change(|this| {
            if pair < this.profile.settings.socd.len() {
                this.profile.settings.socd.remove(pair);
            }
            if this.pair > pair {
                this.pair -= 1;
            }
        });
    }

    pub fn set_rule(&mut self, rule: Rule) {
        let pair = self.pair;
        self.change(|this| {
            if let Some(pair) = this.profile.settings.socd.get_mut(pair) {
                pair.rule = rule;
            }
        });
    }

    /// Teclas em destaque no desenho.
    pub fn in_chosen_pair(&self, key: usize) -> bool {
        match self.pairing {
            Some(first) => first == key,
            None => self.profile.settings.socd.get(self.pair).is_some_and(|p| p.keys.contains(&key)),
        }
    }

    /// Os pares de andar que ainda dá para criar.
    fn missing_movement(&self) -> Vec<[usize; 2]> {
        let find = |label: &str| KEYS.iter().position(|k| k.label == label).expect("tecla");
        let free = |key: &usize| self.profile.settings.pair_of(*key).is_none();
        let pairs = MOVEMENT.map(|pair| pair.map(find)).into_iter().filter(|pair| pair.iter().all(free));
        pairs.take(MAX_SOCD - self.profile.settings.socd.len().min(MAX_SOCD)).collect()
    }

    pub fn pairs_screen(&self, cx: &mut Context<Self>) -> Div {
        let row = div().flex().gap(px(16.)).w_full().child(self.new_pair(cx));
        if !self.has_socd() {
            return row;
        }
        row.child(self.pair_list(cx)).child(self.rules(cx))
    }

    fn new_pair(&self, cx: &mut Context<Self>) -> Div {
        let body = card()
            .child(card_title("Snap Tap (SOCD)", Some(tr(HELP)), None))
            .child(text(
                tr("Junta duas teclas opostas, como A e D. Com as duas apertadas, o teclado envia só uma, e você muda de lado sem precisar soltar a primeira."),
                14.,
            ));
        if !self.has_socd() {
            return body.child(div().flex_1()).child(notice(if self.is_akko() {
                tr("O firmware original não tem esta opção. Ela chega com o firmware novo.")
            } else {
                tr("Precisa do firmware 2.20. Atualize na tela Firmware.")
            }));
        }
        let step = match self.pairing {
            Some(first) => trf("Agora clique na outra tecla do par com {}.", &[&key_name(first)]),
            None => tr("Clique em duas teclas do desenho para criar um par.").into(),
        };
        let ready = self.can_pair() && !self.missing_movement().is_empty();
        let movement = button("par-wasd", tr("Criar A + D e W + S"), Tone::Secondary, ready).when(ready, |el| {
            el.on_click(cx.listener(|this, _, _, cx| {
                this.pairing = None;
                let missing = this.missing_movement();
                this.add_pairs(missing);
                cx.notify();
            }))
        });
        let color = if self.pairing.is_some() { t::accent() } else { t::text_strong() };
        body.child(text(step, 14.).mt(px(12.)).font_weight(t::SEMIBOLD).text_color(color))
            .child(div().flex().mt(px(12.)).child(movement))
            .child(div().flex_1())
            .child(notice(tr(
                "Proibido no osu! e nos servidores oficiais do CS2. Veja a regra de cada jogo e deixe em um perfil só para ele.",
            )))
    }

    fn pair_list(&self, cx: &mut Context<Self>) -> Div {
        let pairs = &self.profile.settings.socd;
        let live = self.can_pair();
        let rows = pairs.iter().enumerate().map(|(n, pair)| {
            let chosen = self.pairing.is_none() && self.pair == n;
            let remove = icon_button("tirar-par", Icon::Close, live).when(live, |el| {
                el.on_click(cx.listener(move |this, _, _, cx| {
                    this.remove_pair(n);
                    cx.stop_propagation();
                    cx.notify();
                }))
            });
            div()
                .id(("par", n))
                .debug_selector(move || format!("par-{n}"))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .h(px(52.))
                .pl(px(12.))
                .pr(px(6.))
                .rounded(px(6.))
                .border_1()
                .border_color(if chosen { t::accent() } else { t::overlay() })
                .bg(t::overlay_weak())
                .cursor_pointer()
                .hover(|s| s.bg(t::overlay()))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            text(format!("{} + {}", key_name(pair.keys[0]), key_name(pair.keys[1])), 14.)
                                .font_weight(t::BOLD)
                                .text_color(t::text_strong()),
                        )
                        .child(text(rule_name(pair.rule, pair.keys), 12.).truncate()),
                )
                .child(div().id(("tirar", n)).debug_selector(move || format!("tirar-{n}")).child(remove))
                .on_click(cx.listener(move |this, _, _, cx| {
                    (this.pair, this.pairing) = (n, None);
                    cx.notify();
                }))
        });
        let rows: Vec<Stateful<Div>> = rows.collect();
        card().child(card_title(tr("Pares deste perfil"), None, None)).child(
            div()
                .id("pares")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(8.))
                .overflow_y_scroll()
                .when(pairs.is_empty(), |el| el.child(text(tr("Nenhum. As teclas funcionam cada uma por si."), 14.)))
                .children(rows),
        )
    }

    fn rules(&self, cx: &mut Context<Self>) -> Div {
        let body = card().child(card_title(tr("Com as duas apertadas, vale"), None, None));
        let Some(pair) = self.profile.settings.socd.get(self.pair).filter(|_| self.pairing.is_none()) else {
            return body.child(text(tr("Crie ou escolha um par para mudar a regra dele."), 14.));
        };
        let live = self.can_pair();
        let options = [Rule::Last, Rule::Deepest, Rule::First, Rule::Second, Rule::Neither].map(|rule| {
            let chosen = pair.rule == rule;
            div()
                .id(("regra", rule as usize))
                .debug_selector(move || format!("regra-{}", rule as usize))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(12.))
                .h(px(48.))
                .px(px(12.))
                .rounded(px(6.))
                .border_1()
                .border_color(if chosen { t::accent() } else { t::overlay() })
                .bg(t::overlay_weak())
                .when(!live, |el| el.opacity(0.4))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .size(px(16.))
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .border_2()
                        .border_color(if chosen { t::accent() } else { t::text_muted() })
                        .when(chosen, |el| el.child(div().size(px(8.)).rounded_full().bg(t::accent()))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            text(rule_name(rule, pair.keys), 14.)
                                .font_weight(t::SEMIBOLD)
                                .text_color(t::text_strong())
                                .truncate(),
                        )
                        .child(text(rule_about(rule), 12.).truncate()),
                )
                .when(live, |el| {
                    el.cursor_pointer().hover(|s| s.bg(t::overlay())).on_click(cx.listener(move |this, _, _, cx| {
                        this.set_rule(rule);
                        cx.notify();
                    }))
                })
        });
        body.child(div().flex().flex_col().gap(px(5.)).children(options))
    }
}
