//! make_replay <out.jsonl> [words...]: a simulated hand opens the keyboard and
//! swipes the words. Play it with `aircontrol.exe --start --replay out.jsonl`.
//! Also prints what should be typed.
use ac_core::{synth::*, *};
use ac_keyboard::*;
use ac_session::*;
use std::io::Write;

struct Sim {
    s: Session,
    t: f64,
    rng: Rng,
    real: P2,
    cur: P2,
    pose: Pose,
    out: std::io::BufWriter<std::fs::File>,
    text: String,
}
impl Sim {
    fn frame(&mut self) {
        self.t += 1. / 30.;
        let h = hand(self.t, &self.pose, 0.004, &mut self.rng);
        serde_json::to_writer(&mut self.out, &h).unwrap();
        self.out.write_all(b"\n").unwrap();
        self.s.on_frame(self.t, Some(&h));
        for k in 0..4 {
            let (v, acts) = self.s.tick(self.t + k as f64 / 120., self.real);
            self.cur = v.out.cursor;
            for a in acts {
                match a {
                    Act::Move(p) | Act::LeftDown(p) | Act::LeftUp(p) => self.real = p,
                    Act::Type(TextAction::Text(t)) => self.text += &t,
                    Act::Type(TextAction::Backspace(n)) => (0..n).for_each(|_| {
                        self.text.pop();
                    }),
                    _ => {}
                }
            }
        }
    }
    fn run(&mut self, n: usize) {
        for _ in 0..n {
            self.frame();
        }
    }
    fn go(&mut self, to: P2, near: f32, calm_for: i32) {
        let mut calm = 0;
        for _ in 0..300 {
            let d = to - self.cur;
            if d.len() < near {
                calm += 1;
                if calm > calm_for {
                    return;
                }
                self.frame();
                continue;
            }
            calm = 0;
            self.pose.at = self.pose.at + d * ((d.len() / 640. * 0.2 * 0.5).min(0.03) / d.len());
            self.frame();
        }
    }
    fn pinch(&mut self, on: bool) {
        for k in if on { [0.35, 0.75, 1., 1.] } else { [0.6, 0.2, 0., 0.] } {
            self.pose.pinch = k;
            self.frame();
        }
    }
    fn key(&self, a: Action) -> P2 {
        let (r, u) = (self.s.board_rect(), self.s.unit());
        let c = self.s.board.layout().keys.iter().find(|k| k.action == a).unwrap().rect.center();
        P2::new(r.x + (c.x + ac_ui::PAD) * u, r.y + (c.y + ac_ui::PAD) * u)
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = Rect::new(0., 0., 1920., 1080.);
    let k = Keyboard::new(
        Lexicon::parse(include_str!("../../../assets/words_en.txt"), Lang::En),
        Lexicon::parse(include_str!("../../../assets/words_ar.txt"), Lang::Ar),
        Lang::En,
    );
    let out = std::io::BufWriter::new(std::fs::File::create(&a[0]).unwrap());
    let mut s = Sim {
        s: Session::new(Config::default(), k, d, d, d),
        t: 0.,
        rng: Rng(3),
        real: d.center(),
        cur: d.center(),
        pose: Pose::default(),
        out,
        text: String::new(),
    };
    s.s.toggle();
    s.run(15);
    let (r, b) = (s.s.pill_rect(), ac_ui::pill_buttons(1.0)[0].1.center());
    s.go(P2::new(r.x + b.x, r.y + b.y), 5., 6);
    s.pinch(true);
    s.pinch(false);
    for w in &a[1..] {
        let arabic = w.chars().any(|c| c > '\u{600}');
        if arabic != (s.s.board.lang == Lang::Ar) {
            let p = s.key(Action::ToggleLang);
            s.go(p, 5., 6);
            s.pinch(true);
            s.pinch(false);
        }
        let c: Vec<char> = w.chars().filter_map(layout::fold).collect();
        let p = s.key(Action::Char(c[0]));
        s.go(p, 6., 6);
        s.pinch(true);
        for c in &c[1..] {
            let p = s.key(Action::Char(*c));
            s.go(p, 26., 0);
        }
        s.pinch(false);
    }
    s.run(30);
    println!("{}", s.text);
}
