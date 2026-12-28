//! The control engine: hand frames in, pointer and button events out.
use crate::{
    config::Config,
    filter::OneEuro,
    gesture::{is_open_palm, Gesture, Recogniser},
    hand::{Features, HandFrame, P2},
    pointer::Gain,
    snap::Rect,
};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    On,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    LeftDown(P2),
    LeftUp(P2),
    /// The press must be undone: tracking was lost while it was held.
    LeftCancel(P2),
    RightClick(P2),
    /// Positive scrolls up, in wheel units (120 = one notch).
    Wheel(i32),
    Mode(Mode),
}

#[derive(Clone, Copy, Debug)]
pub struct Output {
    pub cursor: P2,
    pub mode: Mode,
    pub hand: bool,
    pub gesture: Gesture,
    /// 0 open .. 1 closed, for visual feedback before a click happens.
    pub pinch: f32,
    /// Progress of the open-palm toggle, 0..1.
    pub toggle: f32,
}

/// Lost for less than this: keep state and wait.
const GRACE: f64 = 0.16;
/// After a hand appears, ignore clicks for this long.
const SETTLE: f64 = 0.18;
const TOGGLE_ON: f64 = 0.7;
const TOGGLE_OFF: f64 = 1.5;

pub struct Engine {
    cfg: Config,
    bounds: Rect,
    screen_h: f32,
    mode: Mode,
    rec: Recogniser,
    filt: OneEuro,
    last_anchor: Option<P2>,
    /// Accumulated and filtered hand position, in palm lengths.
    anchor_acc: P2,
    anchor_f: P2,
    lost_since: Option<f64>,
    palm: f32,
    /// Where the pointer should be according to the latest frame.
    target: P2,
    /// Pixels per second, for prediction between camera frames.
    vel: P2,
    cursor: P2,
    last_tick: f64,
    last_frame: f64,
    frame_dt: f64,
    seen_since: Option<f64>,
    hist: VecDeque<(f64, P2, f32)>, // time, pointer, pinch value
    left: Option<Press>,
    last_click: Option<(f64, P2)>,
    scroll_acc: f32,
    palm_since: Option<f64>,
    palm_armed: bool,
    palm_last: f64,
    pinch: f32,
    /// Constant gain and no click lock: used over the keyboard.
    pub linear: bool,
    events: Vec<Event>,
}

struct Press {
    at: P2,
    anchor: P2,
    locked: bool,
}

impl Engine {
    pub fn new(cfg: Config, bounds: Rect) -> Self {
        let c = bounds.center();
        Self {
            rec: Recogniser::new(&cfg),
            cfg,
            bounds,
            screen_h: bounds.h,
            mode: Mode::Off,
            filt: OneEuro::new(1.1, 2.4),
            last_anchor: None,
            anchor_acc: P2::default(),
            anchor_f: P2::default(),
            lost_since: None,
            palm: 0.0,
            target: c,
            vel: P2::default(),
            cursor: c,
            last_tick: 0.0,
            last_frame: 0.0,
            frame_dt: 1.0 / 30.0,
            seen_since: None,
            hist: VecDeque::with_capacity(64),
            left: None,
            last_click: None,
            scroll_acc: 0.0,
            palm_since: None,
            palm_armed: true,
            palm_last: 0.0,
            pinch: 0.0,
            linear: false,
            events: Vec::new(),
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn is_pressed(&self) -> bool {
        self.left.is_some()
    }
    pub fn config(&self) -> &Config {
        &self.cfg
    }
    pub fn set_config(&mut self, cfg: Config) {
        self.release();
        self.rec = Recogniser::new(&cfg);
        self.cfg = cfg;
    }
    pub fn set_bounds(&mut self, b: Rect) {
        self.bounds = b;
        self.target = self.clamp(self.target);
    }
    /// Height of the main screen: pointer speed scales with it.
    pub fn set_screen_height(&mut self, h: f32) {
        self.screen_h = h;
    }
    pub fn target(&self) -> P2 {
        self.target
    }
    /// The real mouse moved: continue from there.
    pub fn set_cursor(&mut self, p: P2) {
        self.target = self.clamp(p);
        self.cursor = self.target;
        self.vel = P2::default();
    }
    pub fn set_mode(&mut self, m: Mode) {
        if m == self.mode {
            return;
        }
        self.release();
        self.rec.reset();
        self.mode = m;
        self.palm_since = None;
        self.palm_armed = false;
        self.seen_since = None;
        self.last_anchor = None;
        self.vel = P2::default();
        self.events.push(Event::Mode(m));
    }
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    fn release(&mut self) {
        if self.left.take().is_some() {
            self.events.push(Event::LeftCancel(self.target));
        }
        self.scroll_acc = 0.0;
    }
    fn clamp(&self, p: P2) -> P2 {
        let b = self.bounds;
        P2::new(p.x.clamp(b.x, b.x + b.w - 1.0), p.y.clamp(b.y, b.y + b.h - 1.0))
    }

    /// Feed one camera frame. `None` means no hand was found in it.
    pub fn on_frame(&mut self, t: f64, hand: Option<&HandFrame>) {
        let dt = t - self.last_frame;
        if dt > 0.0 && dt < 0.2 {
            self.frame_dt += (dt - self.frame_dt) * 0.1;
        }
        self.last_frame = t;

        let wanted = |h: &&HandFrame| match self.cfg.hand.as_str() {
            "right" => h.right,
            "left" => !h.right,
            _ => true,
        };
        let Some(h) = hand.filter(wanted) else {
            self.vel = P2::default();
            self.lost_if_stale(t);
            return;
        };
        self.lost_since = None;
        let f = h.features();
        if !(f.palm.is_finite() && f.anchor.x.is_finite() && f.anchor.y.is_finite()) {
            return;
        }

        // A sudden jump or size change means a different hand or a bad fit.
        let jumped = match self.last_anchor {
            Some(a) => a.dist(f.anchor) > 1.1 * f.palm || (f.palm / self.palm.max(1e-4) - 1.0).abs() > 0.45,
            None => true,
        };
        if jumped || self.seen_since.is_none() {
            self.release();
            self.rec.reset();
            self.filt.reset();
            self.palm = f.palm;
            self.last_anchor = Some(f.anchor);
            self.anchor_acc = P2::default();
            self.anchor_f = self.filt.update(t, P2::default());
            self.vel = P2::default();
            self.hist.clear();
            self.seen_since = Some(t);
            self.palm_since = None;
            return;
        }
        self.palm += (f.palm - self.palm) * 0.08;

        // Work in palm units from here on.
        let raw_d = (f.anchor - self.last_anchor.unwrap_or(f.anchor)) * (1.0 / self.palm);
        self.last_anchor = Some(f.anchor);
        let before = self.anchor_f;
        self.anchor_acc = self.anchor_acc + raw_d;
        self.anchor_f = self.filt.update(t, self.anchor_acc);
        let d = self.anchor_f - before;
        let speed = self.filt.velocity().len();

        self.update_toggle(t, &f, speed);
        if self.mode == Mode::Off {
            self.pinch = 0.0;
            return;
        }

        let close = self.cfg.pinch_close;
        let near = f.pinch_index.min(if self.cfg.right_click && f.ext[1] > 0.66 { f.pinch_middle } else { 9.0 });
        self.pinch = (1.0 - (near - close) / (self.cfg.pinch_open + 0.25 - close)).clamp(0.0, 1.0);

        let settled = self.seen_since.is_some_and(|s| t - s > SETTLE);
        let was = self.rec.current();
        let g = if settled && h.score > 0.6 { self.rec.update(&f) } else { was };

        if g != was {
            self.transition(t, was, g);
        }

        // Moving.
        let mut step = P2::default();
        match g {
            Gesture::Point | Gesture::PinchIndex if h.score > 0.6 => {
                let gain = Gain { speed: self.cfg.speed, acceleration: self.cfg.acceleration, screen: self.screen_h / 1080.0 };
                step = gain.apply(d, speed, self.linear);
                if let Some(p) = &mut self.left {
                    if p.locked {
                        // A click must not turn into a tiny drag.
                        if p.anchor.dist(self.anchor_f) < 0.11 {
                            step = P2::default();
                        } else {
                            p.locked = false;
                        }
                    }
                } else if !self.linear && f.pinch_index < self.cfg.pinch_open + 0.08 && speed < 1.5 {
                    // Fingers are closing: steady the pointer for the click.
                    step = step * 0.45;
                }
            }
            Gesture::Scroll => {
                let k = d.y * (1.0 + speed.min(4.0) * 0.5);
                self.scroll_acc += -k * 1500.0 * self.cfg.scroll_speed;
                let n = (self.scroll_acc / 30.0).trunc();
                if n != 0.0 {
                    self.scroll_acc -= n * 30.0;
                    self.events.push(Event::Wheel((n * 30.0) as i32));
                }
            }
            _ => {}
        }
        self.target = self.clamp(self.target + step);
        let v = step * (1.0 / (dt.clamp(0.005, 0.2) as f32));
        self.vel = self.vel.lerp(v, 0.7);
        self.hist.push_back((t, self.target, f.pinch_index));
        while self.hist.front().is_some_and(|h| t - h.0 > 0.4) {
            self.hist.pop_front();
        }
    }

    fn transition(&mut self, t: f64, was: Gesture, g: Gesture) {
        if was == Gesture::PinchIndex {
            if let Some(p) = self.left.take() {
                let at = if p.locked { p.at } else { self.target };
                self.events.push(Event::LeftUp(at));
                if p.locked {
                    self.last_click = Some((t, p.at));
                }
            }
        }
        match g {
            Gesture::PinchIndex => {
                let mut at = self.aim_point(t);
                // Second click of a double click must land on the same spot.
                if let Some((t0, p)) = self.last_click {
                    if t - t0 < 0.6 && p.dist(at) < 30.0 * self.screen_h / 1080.0 {
                        at = p;
                    }
                }
                if !self.linear {
                    self.target = at;
                    self.vel = P2::default();
                }
                self.left = Some(Press { at, anchor: self.anchor_f, locked: !self.linear });
                self.events.push(Event::LeftDown(at));
            }
            Gesture::PinchMiddle => {
                let at = self.aim_point(t);
                self.target = at;
                self.events.push(Event::RightClick(at));
            }
            Gesture::Scroll => self.scroll_acc = 0.0,
            _ => {}
        }
        if g != Gesture::Point {
            self.vel = P2::default();
        }
    }

    /// The pointer position from just before the fingers started closing.
    fn aim_point(&self, t: f64) -> P2 {
        let recent: Vec<_> = self.hist.iter().filter(|h| t - h.0 < 0.22).collect();
        let max = recent.iter().map(|h| h.2).fold(0.0, f32::max);
        let level = self.cfg.pinch_close + 0.6 * (max - self.cfg.pinch_close);
        recent.iter().rev().find(|h| h.2 >= level).map(|h| h.1).unwrap_or(self.target)
    }

    fn update_toggle(&mut self, t: f64, f: &Features, speed: f32) {
        if !self.cfg.palm_toggle {
            return;
        }
        let open = is_open_palm(f, self.mode == Mode::On) && speed < 0.7 && self.left.is_none();
        if open {
            self.palm_last = t;
        } else if t - self.palm_last > 0.15 {
            // One noisy frame does not cancel a hold.
            self.palm_since = None;
            self.palm_armed = true;
            return;
        }
        if !self.palm_armed {
            return;
        }
        let since = match self.palm_since {
            Some(s) => s,
            None if open => *self.palm_since.insert(t),
            None => return,
        };
        let need = if self.mode == Mode::Off { TOGGLE_ON } else { TOGGLE_OFF };
        if t - since >= need {
            self.set_mode(if self.mode == Mode::Off { Mode::On } else { Mode::Off });
        }
    }

    fn lost_if_stale(&mut self, t: f64) {
        let since = *self.lost_since.get_or_insert(t);
        if t - since > GRACE {
            self.release();
            self.rec.reset();
            self.seen_since = None;
            self.last_anchor = None;
            self.palm_since = None;
            self.palm_armed = true;
            self.pinch = 0.0;
        }
    }

    /// Call at display rate. Moves the pointer smoothly between camera frames
    /// and notices when frames stop arriving.
    pub fn tick(&mut self, t: f64) -> Output {
        let dt = (t - self.last_tick).clamp(0.0, 0.1) as f32;
        self.last_tick = t;
        if t - self.last_frame > 0.35 && self.seen_since.is_some() {
            self.lost_since = Some(self.last_frame);
            self.lost_if_stale(t);
            self.vel = P2::default();
        }
        // Predict at most one frame ahead, so an abrupt stop overshoots little.
        let ahead = (t - self.last_frame).clamp(0.0, self.frame_dt) as f32;
        let goal = self.clamp(self.target + self.vel * (ahead * 0.8));
        self.cursor = self.cursor.lerp(goal, 1.0 - (-dt / 0.012).exp());
        if self.cursor.dist(goal) < 0.3 {
            self.cursor = goal;
        }
        let since = self.palm_since.map(|s| t - s).unwrap_or(0.0);
        let need = if self.mode == Mode::Off { TOGGLE_ON } else { TOGGLE_OFF };
        Output {
            cursor: self.cursor,
            mode: self.mode,
            hand: self.seen_since.is_some(),
            gesture: self.rec.current(),
            pinch: if self.left.is_some() { 1.0 } else { self.pinch },
            toggle: if since > 0.15 { (since / need).min(1.0) as f32 } else { 0.0 },
        }
    }
}
