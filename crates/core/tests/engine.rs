use ac_core::gesture::Gesture;
use ac_core::{synth::*, *};

const FPS: f64 = 30.0;
struct Sim {
    e: Engine,
    t: f64,
    rng: Rng,
    noise: f32,
    ev: Vec<(f64, Event)>,
    out: Option<Output>,
}
impl Sim {
    fn new(cfg: Config) -> Self {
        let mut s = Self::off(cfg);
        s.e.set_mode(Mode::On);
        s.e.take_events();
        s.run(&Pose::default(), 0.5);
        s.ev.clear();
        s
    }
    fn off(cfg: Config) -> Self {
        Sim { e: Engine::new(cfg, Rect::new(0., 0., 1920., 1080.)), t: 1.0, rng: Rng(12345), noise: 0.008, ev: vec![], out: None }
    }
    fn frame(&mut self, p: Option<&Pose>) {
        self.t += 1.0 / FPS;
        let h = p.map(|p| hand(self.t, p, self.noise, &mut self.rng));
        self.e.on_frame(self.t, h.as_ref());
        for k in 0..4 {
            self.out = Some(self.e.tick(self.t + k as f64 / 120.0));
        }
        let t = self.t;
        self.ev.extend(self.e.take_events().into_iter().map(|e| (t, e)));
    }
    fn run(&mut self, p: &Pose, secs: f64) {
        for _ in 0..(secs * FPS) as usize {
            self.frame(Some(p));
        }
    }
    fn glide(&mut self, p: &mut Pose, to: P2, secs: f64) {
        let (a, n) = (p.at, (secs * FPS) as usize);
        for i in 1..=n {
            let x = i as f32 / n as f32;
            p.at = a.lerp(to, x * x * (3. - 2. * x));
            self.frame(Some(p));
        }
    }
    /// Fingers close and open, with the slight hand dip that real pinches cause.
    fn pinch(&mut self, p: &Pose, hold: f64) {
        let mut q = *p;
        for k in [0.35, 0.75, 1.0] {
            q.pinch = k;
            q.at.y = p.at.y + 0.006 * k;
            self.frame(Some(&q));
        }
        self.run(&q, hold);
        for k in [0.6, 0.2, 0.0] {
            q.pinch = k;
            q.at.y = p.at.y + 0.006 * k;
            self.frame(Some(&q));
        }
    }
    fn cur(&self) -> P2 {
        self.out.unwrap().cursor
    }
    fn count(&self, f: impl Fn(&Event) -> bool) -> usize {
        self.ev.iter().filter(|e| f(&e.1)).count()
    }
}
fn down(e: &Event) -> bool {
    matches!(e, Event::LeftDown(_))
}
fn up(e: &Event) -> bool {
    matches!(e, Event::LeftUp(_) | Event::LeftCancel(_))
}

#[test]
fn synthetic_poses_have_realistic_features() {
    for (n, p) in [
        ("rest", Pose::default()),
        ("pinch", Pose { pinch: 1.0, ..Default::default() }),
        ("fist", Pose { fingers: Pose::FIST, ..Default::default() }),
        ("scroll", Pose { fingers: Pose::SCROLL, ..Default::default() }),
        ("open", Pose { fingers: Pose::OPEN, spread: 1.6, ..Default::default() }),
    ] {
        println!("{n}: {:.2?}", hand(0.0, &p, 0.0, &mut Rng(1)).features());
    }
}
#[test]
fn still_hand_keeps_pointer_steady() {
    let mut s = Sim::new(Config::default());
    let (mut lo, mut hi) = (s.cur(), s.cur());
    for _ in 0..300 {
        s.frame(Some(&Pose::default()));
        let c = s.cur();
        lo = P2::new(lo.x.min(c.x), lo.y.min(c.y));
        hi = P2::new(hi.x.max(c.x), hi.y.max(c.y));
    }
    println!("jitter over 10 s: {:.1} x {:.1} px", hi.x - lo.x, hi.y - lo.y);
    assert!(hi.x - lo.x < 9.0 && hi.y - lo.y < 9.0);
    assert!(s.ev.is_empty(), "{:?}", s.ev);
}
#[test]
fn hand_right_moves_pointer_right_and_reaches_the_edge() {
    let mut s = Sim::new(Config::default());
    let (mut p, a) = (Pose::default(), s.cur());
    s.glide(&mut p, P2::new(1.2, 0.5), 0.5);
    s.run(&p, 0.2);
    assert!(s.cur().x > a.x + 600.0, "{:?}", s.cur());
    assert!((s.cur().y - a.y).abs() < 60.0);
}
#[test]
fn one_pinch_is_exactly_one_click_and_does_not_drag() {
    let mut s = Sim::new(Config::default());
    let p = Pose::default();
    for _ in 0..50 {
        let c = s.cur();
        s.ev.clear();
        s.pinch(&p, 0.1);
        s.run(&p, 0.8);
        assert_eq!((s.count(down), s.count(up)), (1, 1), "{:?}", s.ev);
        let (Event::LeftDown(a), Event::LeftUp(b)) = (s.ev[0].1, s.ev[1].1) else { panic!() };
        assert_eq!(a, b);
        assert!(a.dist(c) < 14.0, "click landed {} px away", a.dist(c));
    }
}
#[test]
fn double_click_hits_one_spot() {
    let mut s = Sim::new(Config::default());
    let p = Pose::default();
    s.pinch(&p, 0.0);
    s.run(&p, 0.07);
    s.pinch(&p, 0.0);
    s.run(&p, 0.2);
    let d: Vec<_> = s.ev.iter().filter_map(|e| if let Event::LeftDown(a) = e.1 { Some((e.0, a)) } else { None }).collect();
    assert_eq!(d.len(), 2);
    assert_eq!(d[0].1, d[1].1);
    assert!(d[1].0 - d[0].0 < 0.5);
}
#[test]
fn drag_moves_while_held() {
    let mut s = Sim::new(Config::default());
    let mut p = Pose { pinch: 1.0, ..Default::default() };
    s.run(&p, 0.3);
    let a = s.cur();
    s.glide(&mut p, P2::new(1.1, 0.6), 0.6);
    s.run(&p, 0.2);
    let b = s.cur();
    p.pinch = 0.0;
    s.run(&p, 0.3);
    assert_eq!((s.count(down), s.count(up)), (1, 1));
    assert!(b.x > a.x + 200.0);
}
#[test]
fn losing_the_hand_releases_the_button() {
    let mut s = Sim::new(Config::default());
    s.run(&Pose { pinch: 1.0, ..Default::default() }, 0.3);
    assert!(s.e.is_pressed());
    for _ in 0..12 {
        s.frame(None);
    }
    assert!(!s.e.is_pressed());
    assert_eq!(s.count(up), 1);
}
#[test]
fn camera_stall_releases_the_button() {
    let mut s = Sim::new(Config::default());
    s.run(&Pose { pinch: 1.0, ..Default::default() }, 0.3);
    for k in 0..100 {
        s.e.tick(s.t + k as f64 * 0.01);
    }
    assert!(!s.e.is_pressed());
}
#[test]
fn one_missed_frame_does_not_break_a_drag() {
    let mut s = Sim::new(Config::default());
    let p = Pose { pinch: 1.0, ..Default::default() };
    for _ in 0..10 {
        s.run(&p, 0.2);
        s.frame(None);
        s.frame(None);
    }
    assert_eq!((s.count(down), s.count(up)), (1, 0));
}
#[test]
fn fist_lifts_the_pointer() {
    let mut s = Sim::new(Config::default());
    let mut p = Pose { fingers: Pose::FIST, ..Default::default() };
    s.run(&p, 0.3);
    let a = s.cur();
    assert_eq!(s.out.unwrap().gesture, Gesture::Fist);
    s.glide(&mut p, P2::new(0.6, 0.6), 0.5);
    assert!(s.cur().dist(a) < 2.0);
    assert_eq!(s.count(down), 0);
}
#[test]
fn two_fingers_scroll_without_moving_or_clicking() {
    let mut s = Sim::new(Config::default());
    let mut p = Pose { fingers: Pose::SCROLL, ..Default::default() };
    s.run(&p, 0.3);
    let a = s.cur();
    s.glide(&mut p, P2::new(0.9, 0.35), 0.5);
    let w: i32 = s.ev.iter().filter_map(|e| if let Event::Wheel(n) = e.1 { Some(n) } else { None }).sum();
    println!("wheel {w}");
    assert!(w >= 360, "{w}");
    assert!(s.cur().dist(a) < 2.0);
    assert_eq!(s.count(down), 0);
}
#[test]
fn pointing_with_thumb_on_curled_middle_is_not_a_right_click() {
    // Measured on real hands: thumb-middle 0.13..0.21, middle extension ~0.5.
    let mut s = Sim::new(Config::default());
    s.run(&Pose { fingers: [0.95, 0.32, 0.3, 0.3], pinch_middle: 1.0, ..Default::default() }, 2.0);
    assert_eq!(s.count(|e| matches!(e, Event::RightClick(_))), 0);
    assert_eq!(s.count(down), 0);
}
#[test]
fn middle_pinch_right_clicks_once() {
    let mut s = Sim::new(Config::default());
    let mut p = Pose { fingers: [0.95, 0.72, 0.85, 0.85], ..Default::default() };
    s.run(&p, 0.3);
    p.pinch_middle = 1.0;
    s.run(&p, 0.3);
    p.pinch_middle = 0.0;
    s.run(&p, 0.3);
    assert_eq!(s.count(|e| matches!(e, Event::RightClick(_))), 1, "{:?}", s.ev);
    assert_eq!(s.count(down), 0);
}
#[test]
fn open_palm_toggles_once_per_hold() {
    let mut s = Sim::off(Config::default());
    let p = Pose { fingers: Pose::OPEN, spread: 1.6, ..Default::default() };
    s.run(&p, 4.0);
    assert_eq!(s.ev.iter().map(|e| e.1).collect::<Vec<_>>(), [Event::Mode(Mode::On)]);
    s.run(&Pose::default(), 0.3);
    s.run(&p, 2.0);
    assert_eq!(s.e.mode(), Mode::Off);
}
#[test]
fn nothing_happens_while_off() {
    let mut s = Sim::off(Config::default());
    let mut p = Pose::default();
    s.pinch(&p, 0.2);
    s.glide(&mut p, P2::new(0.5, 0.3), 0.5);
    s.run(&Pose { fingers: Pose::SCROLL, ..p }, 0.5);
    assert!(s.ev.is_empty());
    assert_eq!(s.cur(), P2::new(960., 540.));
}
#[test]
fn hand_already_pinched_on_entry_waits_before_clicking() {
    let mut s = Sim::new(Config::default());
    for _ in 0..12 {
        s.frame(None);
    }
    s.run(&Pose { pinch: 1.0, ..Default::default() }, 0.12);
    assert_eq!(s.count(down), 0);
}
/// Random movement and finger wiggling for 30 simulated minutes.
#[test]
fn accidental_clicks_are_rare() {
    let mut s = Sim::new(Config::default());
    let mut r = Rng(777);
    let mut p = Pose::default();
    while s.t < 1800.0 {
        let to = P2::new(0.5 + r.uniform() * 0.8, 0.25 + r.uniform() * 0.5);
        let f = [0.7 + 0.3 * r.uniform(), 0.5 + 0.5 * r.uniform(), 0.4 + 0.6 * r.uniform(), 0.4 + 0.6 * r.uniform()];
        p.fingers = f;
        p.pinch = r.uniform() * 0.55;
        s.glide(&mut p, to, 0.3 + r.uniform() as f64);
    }
    println!("accidental clicks in 30 min: {}", s.count(down) + s.count(|e| matches!(e, Event::RightClick(_))));
    assert!(s.count(down) <= 1);
    assert!(s.count(|e| matches!(e, Event::RightClick(_))) <= 1);
}
#[test]
fn bad_numbers_never_escape() {
    let mut s = Sim::new(Config::default());
    let mut h = hand(s.t + 0.03, &Pose::default(), 0.0, &mut Rng(1));
    for p in h.lm.iter_mut() {
        p.x = f32::NAN;
    }
    s.e.on_frame(s.t + 0.03, Some(&h));
    let c = s.e.tick(s.t + 0.04).cursor;
    assert!(c.x.is_finite() && c.y.is_finite());
}
