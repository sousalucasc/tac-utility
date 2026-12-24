/// Desfazer e refazer por cópias inteiras do estado.
pub struct History<T> {
    past: Vec<T>,
    future: Vec<T>,
}

const LIMIT: usize = 100;

impl<T> Default for History<T> {
    fn default() -> Self {
        History { past: Vec::new(), future: Vec::new() }
    }
}

impl<T: Clone + PartialEq> History<T> {
    /// Guarda o estado anterior a uma edição. Edições sem efeito são ignoradas.
    pub fn commit(&mut self, before: T, after: &T) {
        if before == *after {
            return;
        }
        self.past.push(before);
        if self.past.len() > LIMIT {
            self.past.remove(0);
        }
        self.future.clear();
    }

    pub fn undo(&mut self, current: &mut T) {
        if let Some(previous) = self.past.pop() {
            self.future.push(std::mem::replace(current, previous));
        }
    }

    pub fn redo(&mut self, current: &mut T) {
        if let Some(next) = self.future.pop() {
            self.past.push(std::mem::replace(current, next));
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desfaz_refaz_e_descarta_o_futuro() {
        let (mut h, mut v) = (History::default(), 1);
        for next in [2, 3] {
            let before = std::mem::replace(&mut v, next);
            h.commit(before, &v);
        }
        h.commit(3, &3);
        h.undo(&mut v);
        assert_eq!(v, 2);
        h.redo(&mut v);
        assert_eq!(v, 3);
        h.undo(&mut v);
        let before = std::mem::replace(&mut v, 9);
        h.commit(before, &v);
        assert!(!h.can_redo());
        h.undo(&mut v);
        assert_eq!(v, 2);
    }
}
