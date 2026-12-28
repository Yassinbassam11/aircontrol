use ac_core::{Rect, P2};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    En,
    Ar,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Letters,
    Symbols,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Char(char),
    Space,
    Backspace,
    Enter,
    Shift,
    ToggleLayer,
    ToggleLang,
    Tab,
    Escape,
    Left,
    Right,
    Suggest(usize),
    UndoWord,
    Close,
}

/// Geometry is in key units: a letter key is 1 wide and `ROW` tall.
#[derive(Clone, Debug)]
pub struct Key {
    pub action: Action,
    pub label: String,
    pub rect: Rect,
}

pub const ROW: f32 = 1.15;

#[derive(Clone, Debug)]
pub struct Layout {
    pub keys: Vec<Key>,
    pub width: f32,
    pub height: f32,
}

impl Layout {
    pub fn new(lang: Lang, layer: Layer) -> Self {
        let rows: &[&str] = match (lang, layer) {
            (Lang::En, Layer::Letters) => &["qwertyuiop", "asdfghjkl", "zxcvbnm"],
            (Lang::Ar, Layer::Letters) => &["ضصثقفغعهخحجد", "شسيبلاتنمكط", "ذئءؤرىةوزظ"],
            (Lang::En, Layer::Symbols) => &["1234567890", "@#$%&-+()/", "*\"':;!?_="],
            (Lang::Ar, Layer::Symbols) => &["1234567890-+", "أإآ@#%&()/", "\"':؛!؟_=*"],
        };
        let width = if lang == Lang::Ar { 12.0 } else { 10.0 };
        let mut keys = Vec::new();
        let mut put = |action, label: String, x: f32, y: f32, w: f32| keys.push(Key { action, label, rect: Rect::new(x, y, w, ROW) });

        // Row 0: undo, three suggestions, close.
        put(Action::UndoWord, "Undo".into(), 0.0, 0.0, 1.2);
        let sw = (width - 2.4) / 3.0;
        for i in 0..3 {
            put(Action::Suggest(i), String::new(), 1.2 + sw * i as f32, 0.0, sw);
        }
        put(Action::Close, "×".into(), width - 1.2, 0.0, 1.2);

        for (r, row) in rows.iter().enumerate() {
            let n = row.chars().count() as f32;
            let y = ROW * (r + 1) as f32;
            let last = r == 2;
            // The third row leaves room for shift on the left and backspace on the right.
            let shift = last && lang == Lang::En && layer == Layer::Letters;
            let back = if last { 1.5f32.min(width - n) } else { 0.0 };
            let x0 = if shift {
                1.5
            } else if last {
                (width - n - back).max(0.0) / 2.0
            } else {
                (width - n) / 2.0
            };
            if shift {
                put(Action::Shift, "⇧".into(), 0.0, y, 1.5);
            }
            for (i, c) in row.chars().enumerate() {
                put(Action::Char(c), c.to_string(), x0 + i as f32, y, 1.0);
            }
            if last {
                put(Action::Backspace, "⌫".into(), width - back, y, back);
            }
        }

        let y = ROW * 4.0;
        let comma = if lang == Lang::Ar { '،' } else { ',' };
        let mut x = 0.0;
        let letters = layer == Layer::Letters;
        let mut bottom: Vec<(Action, String, f32)> = vec![
            (
                Action::ToggleLayer,
                if letters {
                    "123"
                } else if lang == Lang::Ar {
                    "أبج"
                } else {
                    "abc"
                }
                .into(),
                1.3,
            ),
            (Action::ToggleLang, if lang == Lang::En { "ع" } else { "EN" }.into(), 1.0),
        ];
        if letters {
            bottom.push((Action::Char(comma), comma.to_string(), 1.0));
            bottom.push((Action::Space, String::new(), width - 6.0));
            bottom.push((Action::Char('.'), ".".into(), 1.0));
        } else {
            bottom.push((Action::Tab, "Tab".into(), 1.0));
            bottom.push((Action::Escape, "Esc".into(), 1.0));
            bottom.push((Action::Space, String::new(), width - 8.0));
            bottom.push((Action::Left, "←".into(), 1.0));
            bottom.push((Action::Right, "→".into(), 1.0));
        }
        bottom.push((Action::Enter, "↵".into(), 1.7));
        for (a, l, w) in bottom {
            put(a, l, x, y, w);
            x += w;
        }
        Self { keys, width, height: ROW * 5.0 }
    }

    pub fn hit(&self, p: P2) -> Option<usize> {
        self.keys.iter().position(|k| k.rect.contains(p))
    }
    pub fn char_pos(&self, c: char) -> Option<P2> {
        self.keys.iter().find(|k| k.action == Action::Char(c)).map(|k| k.rect.center())
    }
}

/// The key that a letter is swiped on. `None` for characters that are skipped.
pub fn fold(c: char) -> Option<char> {
    match c {
        '\'' => None,
        'أ' | 'إ' | 'آ' | 'ٱ' => Some('ا'),
        _ => Some(c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_fit_without_overlap() {
        for lang in [Lang::En, Lang::Ar] {
            for layer in [Layer::Letters, Layer::Symbols] {
                let l = Layout::new(lang, layer);
                for (i, a) in l.keys.iter().enumerate() {
                    let r = a.rect;
                    assert!(r.x >= -0.01 && r.x + r.w <= l.width + 0.01 && r.w >= 0.99, "{lang:?} {layer:?} {a:?}");
                    for b in &l.keys[i + 1..] {
                        let s = b.rect;
                        let ox = (r.x + r.w).min(s.x + s.w) - r.x.max(s.x);
                        let oy = (r.y + r.h).min(s.y + s.h) - r.y.max(s.y);
                        assert!(ox < 0.01 || oy < 0.01, "{lang:?} {layer:?} {a:?} overlaps {b:?}");
                    }
                }
            }
        }
    }
}
