use crate::{
    decode::{path_len, Lexicon},
    layout::{Action, Lang, Layer, Layout},
};
use ac_core::P2;

/// What the application should type.
#[derive(Clone, Debug, PartialEq)]
pub enum TextAction {
    Text(String),
    Backspace(usize),
    Enter,
    Tab,
    Escape,
    Left,
    Right,
    Close,
}

/// A pinch in progress over the keyboard, in key units.
#[derive(Clone, Debug, Default)]
pub struct Stroke {
    pub points: Vec<P2>,
    pub swiping: bool,
}

/// A copy of what is on screen, so drawing never holds up typing.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub lang: Lang,
    pub layer: Layer,
    pub shift: bool,
    pub private: bool,
    pub suggestions: Vec<String>,
    pub stroke: Option<Stroke>,
    pub layout: Layout,
}

struct Committed {
    text: String,
    alternatives: Vec<String>,
}

pub struct Keyboard {
    pub lang: Lang,
    pub layer: Layer,
    pub shift: bool,
    /// Password field: no suggestions, no swiping, nothing remembered.
    pub private: bool,
    layouts: [Layout; 4],
    en: Lexicon,
    ar: Lexicon,
    stroke: Option<Stroke>,
    /// Letters tapped since the last word break, with their positions.
    word: String,
    taps: Vec<P2>,
    last: Option<Committed>,
    pub suggestions: Vec<String>,
}

impl Keyboard {
    pub fn new(en: Lexicon, ar: Lexicon, lang: Lang) -> Self {
        Self {
            lang,
            layer: Layer::Letters,
            shift: false,
            private: false,
            layouts: [
                Layout::new(Lang::En, Layer::Letters),
                Layout::new(Lang::En, Layer::Symbols),
                Layout::new(Lang::Ar, Layer::Letters),
                Layout::new(Lang::Ar, Layer::Symbols),
            ],
            en,
            ar,
            stroke: None,
            word: String::new(),
            taps: vec![],
            last: None,
            suggestions: vec![],
        }
    }
    pub fn layout(&self) -> &Layout {
        &self.layouts[(self.lang == Lang::Ar) as usize * 2 + (self.layer == Layer::Symbols) as usize]
    }
    pub fn stroke(&self) -> Option<&Stroke> {
        self.stroke.as_ref()
    }
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            lang: self.lang,
            layer: self.layer,
            shift: self.shift,
            private: self.private,
            suggestions: self.suggestions.clone(),
            stroke: self.stroke.clone(),
            layout: self.layout().clone(),
        }
    }
    fn lex(&self) -> &Lexicon {
        if self.lang == Lang::Ar {
            &self.ar
        } else {
            &self.en
        }
    }
    /// Forget everything typed: the text field changed.
    pub fn reset(&mut self) {
        self.stroke = None;
        self.word.clear();
        self.taps.clear();
        self.last = None;
        self.suggestions.clear();
        self.shift = false;
    }
    pub fn set_private(&mut self, p: bool) {
        if p != self.private {
            self.reset();
            self.private = p;
        }
    }

    pub fn press(&mut self, p: P2) {
        self.stroke = Some(Stroke { points: vec![p], swiping: false });
    }
    pub fn cancel(&mut self) {
        self.stroke = None;
    }
    pub fn drag(&mut self, p: P2) {
        let on_letter = |l: &Layout, q: P2| l.hit(q).is_some_and(|i| matches!(l.keys[i].action, Action::Char(c) if c.is_alphabetic()));
        let can = !self.private && self.layer == Layer::Letters;
        let l = self.layout();
        let start_ok = self.stroke.as_ref().is_some_and(|s| on_letter(l, s.points[0]));
        let Some(s) = &mut self.stroke else { return };
        if s.points.last().is_some_and(|q| q.dist(p) > 0.04) && s.points.len() < 4000 {
            s.points.push(p);
        }
        if can && start_ok && !s.swiping && s.points[0].dist(p) > 0.75 {
            s.swiping = true;
        }
    }

    /// Fingers opened. `None` keeps the last dragged position.
    pub fn release(&mut self) -> Vec<TextAction> {
        let Some(s) = self.stroke.take() else { return vec![] };
        if s.swiping {
            return self.finish_swipe(&s.points);
        }
        let Some(i) = self.layout().hit(s.points[0]) else { return vec![] };
        let action = self.layout().keys[i].action;
        self.act(action, s.points[0])
    }

    fn finish_swipe(&mut self, pts: &[P2]) -> Vec<TextAction> {
        if path_len(pts) < 0.9 {
            return vec![];
        }
        let m = self.lex().swipe(pts, 4);
        if m.is_empty() {
            return vec![];
        }
        let cap = std::mem::take(&mut self.shift);
        let mut words: Vec<String> = m.into_iter().map(|m| style(&m.word, cap, self.lang)).collect();
        let first = words.remove(0);
        let mut out = vec![];
        if !self.word.is_empty() {
            out.push(TextAction::Text(" ".into())); // a tapped word was still open
        }
        self.word.clear();
        self.taps.clear();
        out.push(TextAction::Text(format!("{first} ")));
        self.suggestions = words.clone();
        words.truncate(3);
        self.last = Some(Committed { text: first, alternatives: words });
        out
    }

    fn act(&mut self, a: Action, at: P2) -> Vec<TextAction> {
        use TextAction as T;
        match a {
            Action::Char(c) if c.is_alphabetic() => {
                let c = if std::mem::take(&mut self.shift) { c.to_uppercase().next().unwrap_or(c) } else { c };
                self.last = None;
                if !self.private {
                    self.word.push(c);
                    self.taps.push(at);
                    self.refresh();
                }
                vec![T::Text(c.to_string())]
            }
            Action::Char(c) => {
                let closes = ".,!?:;،؛؟)".contains(c);
                let mut out = vec![];
                if closes && self.last.is_some() {
                    out.push(T::Backspace(1)); // remove the space added after the word
                    out.push(T::Text(format!("{c} ")));
                } else {
                    out.push(T::Text(c.to_string()));
                }
                self.end_word();
                out
            }
            Action::Space => {
                let extra = self.last.is_some(); // the word already has its space
                self.end_word();
                if extra {
                    vec![]
                } else {
                    vec![T::Text(" ".into())]
                }
            }
            Action::Backspace => {
                self.last = None;
                self.word.pop();
                self.taps.pop();
                self.refresh();
                vec![T::Backspace(1)]
            }
            Action::Enter => {
                self.end_word();
                vec![T::Enter]
            }
            Action::Tab => {
                self.end_word();
                vec![T::Tab]
            }
            Action::Escape => vec![T::Escape],
            Action::Left => {
                self.end_word();
                vec![T::Left]
            }
            Action::Right => {
                self.end_word();
                vec![T::Right]
            }
            Action::Shift => {
                self.shift = !self.shift;
                vec![]
            }
            Action::ToggleLayer => {
                self.layer = if self.layer == Layer::Letters { Layer::Symbols } else { Layer::Letters };
                vec![]
            }
            Action::ToggleLang => {
                self.lang = if self.lang == Lang::En { Lang::Ar } else { Lang::En };
                self.layer = Layer::Letters;
                self.end_word();
                vec![]
            }
            Action::Suggest(i) => self.pick(i),
            Action::UndoWord => {
                if let Some(c) = self.last.take() {
                    self.suggestions.clear();
                    vec![T::Backspace(count(&c.text) + 1)]
                } else if !self.word.is_empty() {
                    let n = count(&self.word);
                    self.end_word();
                    vec![T::Backspace(n)]
                } else {
                    vec![]
                }
            }
            Action::Close => {
                self.reset();
                vec![T::Close]
            }
        }
    }

    fn pick(&mut self, i: usize) -> Vec<TextAction> {
        let Some(w) = self.suggestions.get(i).cloned() else { return vec![] };
        if let Some(c) = self.last.take() {
            // Swap the swiped word; the old one becomes an alternative.
            let n = count(&c.text) + 1;
            let mut alt = c.alternatives;
            alt.retain(|a| *a != w);
            alt.insert(0, c.text);
            alt.truncate(3);
            self.suggestions = alt.clone();
            self.last = Some(Committed { text: w.clone(), alternatives: alt });
            return vec![TextAction::Backspace(n), TextAction::Text(format!("{w} "))];
        }
        let n = count(&self.word);
        self.end_word();
        self.last = Some(Committed { text: w.clone(), alternatives: vec![] });
        let mut out = vec![];
        if n > 0 {
            out.push(TextAction::Backspace(n));
        }
        out.push(TextAction::Text(format!("{w} ")));
        out
    }

    fn end_word(&mut self) {
        self.word.clear();
        self.taps.clear();
        self.last = None;
        self.suggestions.clear();
    }

    fn refresh(&mut self) {
        if self.taps.is_empty() {
            self.suggestions.clear();
            return;
        }
        let cap = self.word.chars().next().is_some_and(char::is_uppercase);
        self.suggestions = self.lex().complete(&self.taps, 3).into_iter().map(|m| style(&m.word, cap, self.lang)).collect();
    }
}

fn count(s: &str) -> usize {
    s.chars().count()
}

fn style(w: &str, cap: bool, lang: Lang) -> String {
    if lang == Lang::En && (cap || w == "i" || w.starts_with("i'")) {
        let mut c = w.chars();
        return c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
    }
    w.into()
}
