use ac_core::{synth::Rng, P2};
use ac_keyboard::*;

const EN: &str = include_str!("../../../assets/words_en.txt");
const AR: &str = include_str!("../../../assets/words_ar.txt");

fn curve(k: &[P2], per: usize) -> Vec<P2> {
    let g = |i: isize| k[i.clamp(0, k.len() as isize - 1) as usize];
    let mut out = vec![];
    for i in 0..k.len() as isize - 1 {
        let (a, b, c, d) = (g(i - 1), g(i), g(i + 1), g(i + 2));
        for s in 0..per {
            let t = s as f32 / per as f32;
            // Catmull-Rom at half tension: rounded corners, little overshoot.
            let m0 = (c - a) * 0.25;
            let m1 = (d - b) * 0.25;
            let (t2, t3) = (t * t, t * t * t);
            out.push(b * (2. * t3 - 3. * t2 + 1.) + m0 * (t3 - 2. * t2 + t) + c * (3. * t2 - 2. * t3) + m1 * (t3 - t2));
        }
    }
    out.push(k[k.len() - 1]);
    out
}
/// A sloppy swipe: every key missed by `s` key widths, whole word shifted, corners cut.
fn sloppy(k: &[P2], s: f32, r: &mut Rng) -> Vec<P2> {
    let off = P2::new(r.normal(), r.normal()) * (s * 0.5);
    let pts: Vec<P2> = k.iter().map(|p| *p + off + P2::new(r.normal(), r.normal()) * s).collect();
    let mut c = curve(&pts, 8);
    for _ in 0..3 {
        let o = c.clone();
        for i in 1..c.len() - 1 {
            c[i] = (o[i - 1] + o[i] * 2.0 + o[i + 1]) * 0.25;
        }
    }
    c
}
/// Accuracy over running text: words drawn by how often people use them.
fn accuracy(l: &Lexicon, s: f32, seed: u64) -> (f32, f32) {
    let mut r = Rng(seed);
    let words: Vec<_> = l
        .iter()
        .filter(|w| w.0.chars().count() > 1 && l.key_path(w.0).is_some_and(|p| p.len() > 1))
        .take(4000)
        .map(|w| (w.0.to_string(), w.1.exp()))
        .collect();
    let total: f32 = words.iter().map(|w| w.1).sum();
    let (mut top1, mut top4, n) = (0, 0, 1500);
    for _ in 0..n {
        let mut x = r.uniform() * total;
        let w = &words
            .iter()
            .find(|w| {
                x -= w.1;
                x <= 0.0
            })
            .unwrap_or(&words[0])
            .0;
        let m = l.swipe(&sloppy(l.key_path(w).unwrap(), s, &mut r), 4);
        if std::env::var("SHOW").is_ok() && !m.iter().any(|m| m.word == *w) {
            println!("  lost {w}: {:?}", m.iter().map(|m| format!("{} {:.1}", m.word, m.cost)).collect::<Vec<_>>());
        }
        top1 += (m.first().is_some_and(|m| m.word == *w)) as usize;
        top4 += m.iter().any(|m| m.word == *w) as usize;
    }
    (top1 as f32 / n as f32, top4 as f32 / n as f32)
}

#[test]
fn swipe_accuracy_on_simulated_swipes() {
    let (en, ar) = (Lexicon::parse(EN, Lang::En), Lexicon::parse(AR, Lang::Ar));
    println!("words: en {} ar {}", en.len(), ar.len());
    for s in [0.15, 0.25, 0.35] {
        let (a, b) = (accuracy(&en, s, 42), accuracy(&ar, s, 43));
        println!(
            "miss {s}: English top1 {:.1}% top4 {:.1}% | Arabic top1 {:.1}% top4 {:.1}%",
            a.0 * 100.,
            a.1 * 100.,
            b.0 * 100.,
            b.1 * 100.
        );
        if s == 0.25 {
            assert!(a.0 > 0.85 && a.1 > 0.95);
            assert!(b.0 > 0.75 && b.1 > 0.92);
        }
    }
    let p = sloppy(en.key_path("everything").unwrap(), 0.2, &mut Rng(5));
    let t = std::time::Instant::now();
    for _ in 0..50 {
        en.swipe(&p, 4);
    }
    println!("decode time {:.2} ms", t.elapsed().as_secs_f64() * 20.);
}

fn board() -> Keyboard {
    Keyboard::new(Lexicon::parse(EN, Lang::En), Lexicon::parse(AR, Lang::Ar), Lang::En)
}
fn screen(out: &mut String, a: Vec<TextAction>) {
    for a in a {
        match a {
            TextAction::Text(t) => out.push_str(&t),
            TextAction::Backspace(n) => {
                for _ in 0..n {
                    out.pop();
                }
            }
            TextAction::Enter => out.push('\n'),
            _ => {}
        }
    }
}
fn key(k: &mut Keyboard, a: Action, s: &mut String) {
    let p = k.layout().keys.iter().find(|x| x.action == a).unwrap().rect.center();
    k.press(p);
    k.drag(p + P2::new(0.05, 0.02));
    let r = k.release();
    screen(s, r);
}
fn swipe(k: &mut Keyboard, w: &str, s: &mut String) {
    let l = k.layout().clone();
    let mut pts: Vec<P2> = w.chars().filter_map(layout::fold).map(|c| l.char_pos(c).unwrap()).collect();
    pts.dedup();
    let c = curve(&pts, 10);
    k.press(c[0]);
    for p in &c {
        k.drag(*p);
    }
    let r = k.release();
    screen(s, r);
}

#[test]
fn write_a_sentence() {
    let (mut k, mut s) = (board(), String::new());
    key(&mut k, Action::Shift, &mut s);
    for w in ["hello", "how", "are", "you"] {
        swipe(&mut k, w, &mut s);
    }
    key(&mut k, Action::ToggleLayer, &mut s);
    key(&mut k, Action::Char('?'), &mut s);
    assert_eq!(s, "Hello how are you? ");
}
#[test]
fn arabic_swipe_and_punctuation() {
    let (mut k, mut s) = (board(), String::new());
    key(&mut k, Action::ToggleLang, &mut s);
    for w in ["شكرا", "جزيلا"] {
        swipe(&mut k, w, &mut s);
    }
    key(&mut k, Action::Char('.'), &mut s);
    println!("{s}");
    assert_eq!(s.replace('ً', ""), "شكرا جزيلا. ");
}
#[test]
fn undo_and_alternatives_leave_exact_text() {
    let (mut k, mut s) = (board(), String::from("x "));
    swipe(&mut k, "tomorrow", &mut s);
    assert_eq!(s, "x tomorrow ");
    let alt = k.suggestions.clone();
    if !alt.is_empty() {
        key(&mut k, Action::Suggest(0), &mut s);
        assert_eq!(s, format!("x {} ", alt[0]));
        key(&mut k, Action::Suggest(0), &mut s);
        assert_eq!(s, "x tomorrow ");
    }
    key(&mut k, Action::UndoWord, &mut s);
    assert_eq!(s, "x ");
    key(&mut k, Action::UndoWord, &mut s);
    assert_eq!(s, "x ");
}
#[test]
fn tapping_suggests_completions() {
    let (mut k, mut s) = (board(), String::new());
    for c in "compu".chars() {
        key(&mut k, Action::Char(c), &mut s);
    }
    assert!(k.suggestions.iter().any(|w| w == "computer"), "{:?}", k.suggestions);
    let i = k.suggestions.iter().position(|w| w == "computer").unwrap();
    key(&mut k, Action::Suggest(i), &mut s);
    assert_eq!(s, "computer ");
    key(&mut k, Action::Space, &mut s);
    assert_eq!(s, "computer ");
}
#[test]
fn password_fields_never_suggest_or_swipe() {
    let (mut k, mut s) = (board(), String::new());
    k.set_private(true);
    for c in "hell".chars() {
        key(&mut k, Action::Char(c), &mut s);
    }
    assert_eq!(s, "hell");
    assert!(k.suggestions.is_empty());
    swipe(&mut k, "hello", &mut s);
    assert_eq!(s, "hellh");
}
