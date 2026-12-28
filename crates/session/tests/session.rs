use ac_core::{synth::*, *};
use ac_keyboard::*;
use ac_session::*;

struct Sim {
    s: Session,
    t: f64,
    rng: Rng,
    real: P2,
    acts: Vec<Act>,
    view: Option<View>,
    pose: Pose,
}
impl Sim {
    fn new() -> Self {
        let k = Keyboard::new(
            Lexicon::parse(include_str!("../../../assets/words_en.txt"), Lang::En),
            Lexicon::parse("لا 1", Lang::Ar),
            Lang::En,
        );
        let d = Rect::new(0., 0., 1920., 1080.);
        let mut s = Sim {
            s: Session::new(Config::default(), k, d, d, Rect::new(0., 0., 1920., 1032.)),
            t: 1.,
            rng: Rng(9),
            real: d.center(),
            acts: vec![],
            view: None,
            pose: Pose::default(),
        };
        s.s.toggle();
        s.run(0.5);
        s.acts.clear();
        s
    }
    fn frame(&mut self) {
        self.t += 1. / 30.;
        let h = hand(self.t, &self.pose, 0.006, &mut self.rng);
        self.s.on_frame(self.t, Some(&h));
        for k in 0..4 {
            let (v, a) = self.s.tick(self.t + k as f64 / 120., self.real);
            for x in &a {
                if let Act::Move(p) | Act::LeftDown(p) | Act::LeftUp(p) = x {
                    self.real = *p;
                }
            }
            self.acts.extend(a);
            self.view = Some(v);
        }
    }
    fn run(&mut self, secs: f64) {
        for _ in 0..(secs * 30.) as usize {
            self.frame();
        }
    }
    /// Steer like a person: look at the pointer, move the hand towards the goal.
    fn go(&mut self, to: P2) {
        // Aim, let the pointer settle, correct: people do this without noticing.
        let mut calm = 0;
        for _ in 0..400 {
            let d = to - self.view.as_ref().unwrap().out.cursor;
            if d.len() < 5. {
                calm += 1;
                if calm > 6 {
                    break;
                }
                self.frame();
                continue;
            }
            calm = 0;
            let step = (d.len() / 640. * 0.2 * 0.45).min(0.03);
            self.pose.at = self.pose.at + d * (step / d.len());
            self.frame();
        }
    }
    fn close(&mut self) {
        for k in [0.35, 0.75, 1.0, 1.0] {
            self.pose.pinch = k;
            self.frame();
        }
    }
    fn open(&mut self) {
        for k in [0.6, 0.2, 0.0, 0.0] {
            self.pose.pinch = k;
            self.frame();
        }
    }
    fn click(&mut self) {
        self.close();
        self.open();
    }
    fn key(&self, a: Action) -> P2 {
        let (r, u) = (self.s.board_rect(), self.s.unit());
        let c = self.s.board.layout().keys.iter().find(|k| k.action == a).unwrap().rect.center();
        P2::new(r.x + (c.x + ac_ui::PAD) * u, r.y + (c.y + ac_ui::PAD) * u)
    }
    fn text(&self) -> String {
        let mut s = String::new();
        for a in &self.acts {
            match a {
                Act::Type(TextAction::Text(t)) => s += t,
                Act::Type(TextAction::Backspace(n)) => {
                    for _ in 0..*n {
                        s.pop();
                    }
                }
                _ => {}
            }
        }
        s
    }
}

#[test]
fn click_snaps_onto_a_small_button() {
    let mut s = Sim::new();
    let b = Rect::new(700., 300., 24., 24.);
    s.s.set_targets(Targets { at: 1e9, rects: vec![b, Rect::new(800., 300., 24., 24.)] });
    s.go(P2::new(690., 318.));
    assert_eq!(s.view.as_ref().unwrap().highlight, Some(b));
    s.click();
    let c: Vec<_> = s
        .acts
        .iter()
        .filter_map(|a| match a {
            Act::LeftDown(p) | Act::LeftUp(p) => Some(*p),
            _ => None,
        })
        .collect();
    assert_eq!(c.len(), 2);
    assert_eq!(c[0], c[1]);
    assert!(b.contains(c[0]), "{c:?}");
}
#[test]
fn small_targets_hit_rate() {
    for (size, snap_on) in [(48., false), (24., false), (24., true)] {
        let mut s = Sim::new();
        let mut r = Rng(4);
        let mut hit = 0;
        let n = 100;
        for _ in 0..n {
            let b = Rect::new(200. + r.uniform() * 1300., 150. + r.uniform() * 600., size, size);
            s.s.set_targets(Targets { at: 1e9, rects: if snap_on { vec![b] } else { vec![] } });
            s.pose.at = P2::new(0.9, 0.5);
            s.pose.fingers = Pose::FIST;
            s.run(0.2);
            s.pose.fingers = Pose::POINT;
            s.run(0.2);
            // Aim is a little off, as with a real person.
            s.go(b.center() + P2::new(r.normal(), r.normal()) * 9.);
            s.acts.clear();
            s.click();
            hit += s.acts.iter().any(|a| matches!(a, Act::LeftDown(p) if b.contains(*p))) as usize;
        }
        println!("{size} px, snapping {snap_on}: {hit}/{n}");
        if snap_on {
            assert!(hit >= 95);
        }
    }
}
#[test]
fn old_targets_are_ignored_after_a_click() {
    let mut s = Sim::new();
    s.s.set_targets(Targets { at: 1.0, rects: vec![Rect::new(0., 0., 1900., 1000.)] });
    s.click();
    s.run(0.3);
    assert_eq!(s.view.unwrap().highlight, None);
}
#[test]
fn real_mouse_wins() {
    let mut s = Sim::new();
    s.real = P2::new(300., 200.);
    s.acts.clear();
    s.pose.at.x += 0.05;
    s.run(0.4);
    assert!(s.acts.is_empty(), "{:?}", s.acts);
    s.run(1.0);
    let c = s.view.as_ref().unwrap().out.cursor;
    assert!(c.dist(P2::new(300., 200.)) < 40.);
    s.pose.at.x += 0.05;
    s.run(0.4);
    assert!(!s.acts.is_empty());
}
#[test]
fn type_by_pinching_keys() {
    let mut s = Sim::new();
    s.s.toggle_board();
    for c in "cat".chars() {
        let p = s.key(Action::Char(c));
        s.go(p);
        s.click();
    }
    assert_eq!(s.text(), "cat");
    assert!(!s.acts.iter().any(|a| matches!(a, Act::LeftDown(_))), "keys must not click the window below");
}
#[test]
fn swipe_words_with_a_simulated_hand() {
    let mut s = Sim::new();
    s.s.toggle_board();
    let words = ["hello", "today", "computer", "good", "morning", "because", "friend", "please", "work", "thanks"];
    let mut ok = 0;
    for w in words {
        let start = s.key(Action::Char(w.chars().next().unwrap()));
        s.go(start);
        let before = s.text();
        s.close();
        for c in w.chars().skip(1) {
            let to = s.key(Action::Char(c));
            for _ in 0..60 {
                let d = to - s.view.as_ref().unwrap().out.cursor;
                if d.len() < 28. {
                    break;
                }
                let st = (d.len() / 640. * 0.2 * 0.5).min(0.03);
                s.pose.at = s.pose.at + d * (st / d.len());
                s.frame();
            }
        }
        s.open();
        s.run(0.1);
        let got = s.text()[before.len()..].trim().to_string();
        println!("{w} -> {got}");
        ok += (got == w) as usize;
    }
    assert!(ok >= 8, "{ok}/10");
}
#[test]
fn status_bar_buttons_work_and_never_leak() {
    let mut s = Sim::new();
    let r = s.s.pill_rect();
    let b = ac_ui::pill_buttons(1.0)[0].1;
    s.go(P2::new(r.x + b.center().x, r.y + b.center().y));
    s.click();
    assert!(s.s.board_open);
    assert!(!s.acts.iter().any(|a| matches!(a, Act::LeftDown(_))));
}
#[test]
fn calibration_adapts_to_a_hand_whose_fingers_never_fully_touch() {
    let mut s = Sim::new();
    s.s.start_calibration();
    s.run(4.5);
    s.pose.pinch = 0.85;
    s.run(5.0);
    let c = s.s.engine.config();
    println!("close {:.2} open {:.2}", c.pinch_close, c.pinch_open);
    assert!(s.acts.contains(&Act::Save));
    assert!(c.pinch_close > 0.3);
}
