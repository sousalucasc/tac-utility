//! Pares de teclas opostas, como A e D: o que vale quando as duas estão apertadas.

/// A ordem é a do firmware.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Snap tap: a última apertada.
    Last,
    First,
    Second,
    Neither,
    Deepest,
}

impl Rule {
    pub const ALL: [Rule; 5] = [Rule::Last, Rule::First, Rule::Second, Rule::Neither, Rule::Deepest];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Socd {
    /// Índices em `KEYS`.
    pub keys: [usize; 2],
    pub rule: Rule,
}

/// Quantos pares cabem em um perfil.
pub const MAX_SOCD: usize = 16;

/// Tira os pares que repetem uma tecla: cada uma só pode estar em um.
pub fn without_repeats(pairs: &[Socd]) -> Vec<Socd> {
    let mut kept: Vec<Socd> = Vec::new();
    for pair in pairs {
        let [a, b] = pair.keys;
        let used = kept.iter().any(|p| p.keys.contains(&a) || p.keys.contains(&b));
        if a != b && !used && kept.len() < MAX_SOCD {
            kept.push(*pair);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_tecla_fica_em_um_par_so() {
        let pair = |a, b| Socd { keys: [a, b], rule: Rule::Last };
        let kept = without_repeats(&[pair(1, 2), pair(2, 3), pair(4, 4), pair(5, 1), pair(5, 3)]);
        assert_eq!(kept, [pair(1, 2), pair(5, 3)]);
    }
}
