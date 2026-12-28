//! Decides what each gesture means: a click on the desktop, a key, or a button
//! of our own status bar. Produces plain `Act`s for the operating system layer.
use ac_core::{snap, Config, Engine, Event, HandFrame, Mode, Output, Rect, P2};
use ac_keyboard::{Keyboard, TextAction};
use ac_ui::{pill_buttons, pill_size, PillButton, PAD};

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Move(P2),
    LeftDown(P2),
    LeftUp(P2),
    RightClick(P2),
    Wheel(i32),
    Type(TextAction),
    /// Settings changed by the user; the app should save them.
    Save,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Route {
    None,
    Desktop,
    Board,
    Pill(PillButton),
}

/// Clickable controls found on screen.
#[derive(Clone, Debug, Default)]
pub struct Targets {
    /// When the search *started*: results older than the last change are ignored.
    pub at: f64,
    pub rects: Vec<Rect>,
}

struct Calibration {
    closed: bool,
    since: f64,
    samples: Vec<f32>,
    open_value: f32,
}

/// Everything the overlay needs to draw one frame.
#[derive(Clone, Debug)]
pub struct View {
    pub out: Output,
    pub highlight: Option<Rect>,
    pub board_open: bool,
    pub board_pointer: Option<P2>,
    pub over_ui: bool,
    pub hover: Option<PillButton>,
    pub message: Option<String>,
}

pub struct Session {
    pub engine: Engine,
    pub board: Keyboard,
    pub board_open: bool,
    pub preview: bool,
    /// Area of the main screen that is free of the taskbar.
    work: Rect,
    screen_h: f32,
    targets: Targets,
    stale_before: f64,
    highlight: Option<Rect>,
    route: Route,
    /// Where the pinch began, and where the click was actually sent.
    press_at: Option<(P2, P2)>,
    now: f64,
    sent: [P2; 6],
    mouse_until: f64,
    calib: Option<Calibration>,
    note: Option<(f64, String)>,
    acts: Vec<Act>,
}

const CALIB_SECS: f64 = 2.5;

impl Session {
    /// `desktop` covers all monitors, `main` is the primary one.
    pub fn new(cfg: Config, board: Keyboard, desktop: Rect, main: Rect, work: Rect) -> Self {
        let preview = cfg.preview;
        let mut engine = Engine::new(cfg, desktop);
        engine.set_screen_height(main.h);
        engine.set_cursor(main.center());
        Self {
            engine,
            board,
            board_open: false,
            preview,
            work,
            screen_h: main.h,
            targets: Targets::default(),
            stale_before: 0.0,
            highlight: None,
            route: Route::None,
            press_at: None,
            now: 0.0,
            sent: [main.center(); 6],
            mouse_until: 0.0,
            calib: None,
            note: None,
            acts: vec![],
        }
    }

    pub fn set_screens(&mut self, desktop: Rect, main: Rect, work: Rect) {
        self.engine.set_bounds(desktop);
        self.engine.set_screen_height(main.h);
        self.work = work;
        self.screen_h = main.h;
        self.invalidate_targets();
    }
    pub fn calibrating(&self) -> bool {
        self.calib.is_some()
    }
    /// Whether anything needs the camera at the moment.
    pub fn wants_camera(&self) -> bool {
        self.engine.mode() == Mode::On || self.engine.config().palm_toggle || self.preview || self.calibrating()
    }
    /// A new search for controls would be useful now.
    pub fn wants_targets(&self) -> bool {
        self.engine.mode() == Mode::On && self.engine.config().snapping && self.route == Route::None
    }
    pub fn targets_stale(&self) -> bool {
        self.targets.at < self.stale_before
    }
    pub fn apply_config(&mut self, c: Config) {
        self.preview = c.preview;
        self.engine.set_config(c);
        self.pump();
    }

    pub fn scale(&self) -> f32 {
        self.screen_h / 1080.0
    }
    /// Size of one key in pixels.
    pub fn unit(&self) -> f32 {
        let l = self.board.layout();
        (84.0 * self.scale()).min(self.work.w * 0.96 / (l.width + 2.0 * PAD)).min(self.work.h * 0.55 / (l.height + 2.0 * PAD))
    }
    pub fn board_rect(&self) -> Rect {
        let (l, u) = (self.board.layout(), self.unit());
        let (w, h) = ((l.width + 2.0 * PAD) * u, (l.height + 2.0 * PAD) * u);
        Rect::new(self.work.x + (self.work.w - w) / 2.0, self.work.y + self.work.h - h - 60.0 * self.scale(), w, h)
    }
    pub fn pill_rect(&self) -> Rect {
        let s = self.scale();
        let (w, h) = pill_size(s);
        Rect::new(self.work.x + self.work.w - w - 12.0 * s, self.work.y + self.work.h - h - 8.0 * s, w, h)
    }
    fn to_board(&self, p: P2) -> P2 {
        let (r, u) = (self.board_rect(), self.unit());
        P2::new((p.x - r.x) / u - PAD, (p.y - r.y) / u - PAD)
    }
    fn pill_at(&self, p: P2) -> Option<PillButton> {
        let r = self.pill_rect();
        let q = P2::new(p.x - r.x, p.y - r.y);
        pill_buttons(self.scale()).into_iter().find(|b| b.1.contains(q)).map(|b| b.0)
    }

    pub fn set_targets(&mut self, t: Targets) {
        self.targets = t;
    }
    /// The screen probably changed: do not snap until a newer search arrives.
    pub fn invalidate_targets(&mut self) {
        self.stale_before = self.now;
        self.highlight = None;
    }
    pub fn say(&mut self, text: &str, secs: f64) {
        self.note = Some((self.now + secs, text.into()));
    }

    pub fn toggle(&mut self) {
        let m = if self.engine.mode() == Mode::Off { Mode::On } else { Mode::Off };
        self.engine.set_mode(m);
        self.pump();
    }
    pub fn pause(&mut self) {
        self.engine.set_mode(Mode::Off);
        self.pump();
    }
    pub fn toggle_board(&mut self) {
        self.board_open = !self.board_open;
        self.board.reset();
        self.board.cancel();
        if self.route == Route::Board {
            self.route = Route::None;
        }
    }
    pub fn toggle_preview(&mut self) {
        self.preview = !self.preview;
        let mut c = self.engine.config().clone();
        c.preview = self.preview;
        self.engine.set_config(c);
        self.pump();
        self.acts.push(Act::Save);
    }
    pub fn start_calibration(&mut self) {
        self.engine.set_mode(Mode::Off);
        self.pump();
        self.calib = Some(Calibration { closed: false, since: self.now + 1.0, samples: vec![], open_value: 0.0 });
    }

    pub fn on_frame(&mut self, t: f64, hand: Option<&HandFrame>) {
        self.now = self.now.max(t);
        if self.calib.is_some() {
            self.calibrate(t, hand);
            return;
        }
        // While the real mouse is in use, the hand must not fight it.
        let hand = if t < self.mouse_until { None } else { hand };
        self.engine.linear = self.board_open
            && (self.route == Route::Board || (self.route == Route::None && self.board_rect().contains(self.engine.target())));
        self.engine.on_frame(t, hand);
        self.pump();
    }

    fn pump(&mut self) {
        for e in self.engine.take_events() {
            match e {
                Event::LeftDown(p) => self.down(p),
                Event::LeftUp(p) => self.up(p, true),
                Event::LeftCancel(p) => self.up(p, false),
                Event::RightClick(p) => {
                    if !self.over_ui(p) {
                        let p = self.snapped(p);
                        self.acts.push(Act::RightClick(p));
                        self.invalidate_targets();
                    }
                }
                Event::Wheel(n) => {
                    self.acts.push(Act::Wheel(n));
                    self.invalidate_targets();
                }
                Event::Mode(m) => {
                    self.highlight = None;
                    if m == Mode::On {
                        self.note = None; // the start hint has done its job
                    }
                }
            }
        }
    }

    fn over_ui(&self, p: P2) -> bool {
        (self.board_open && self.board_rect().contains(p)) || self.pill_rect().contains(p)
    }
    fn find(&self, p: P2) -> Option<(Rect, P2)> {
        let c = self.engine.config();
        if !c.snapping || self.targets.at < self.stale_before {
            return None;
        }
        snap::choose(p, &self.targets.rects, c.snap_radius * self.scale(), self.highlight)
    }
    fn snapped(&self, p: P2) -> P2 {
        self.find(p).map(|f| f.1).unwrap_or(p)
    }

    fn down(&mut self, p: P2) {
        if let Some(b) = self.pill_at(p) {
            self.route = Route::Pill(b);
        } else if self.board_open && self.board_rect().contains(p) {
            self.route = Route::Board;
            let q = self.to_board(p);
            self.board.press(q);
        } else if !self.pill_rect().contains(p) {
            self.route = Route::Desktop;
            let q = self.snapped(p);
            self.acts.push(Act::LeftDown(q));
            self.sent_at(q);
            self.press_at = Some((p, q));
        }
    }

    fn up(&mut self, p: P2, ok: bool) {
        let press = self.press_at.take();
        match std::mem::replace(&mut self.route, Route::None) {
            Route::Desktop => {
                // A click ends exactly where it began.
                let q = match press {
                    Some((a, q)) if a == p => q,
                    _ => p,
                };
                self.acts.push(Act::LeftUp(q));
                self.sent_at(q);
                self.invalidate_targets();
            }
            Route::Board if ok => {
                for a in self.board.release() {
                    if a == TextAction::Close {
                        self.board_open = false;
                    } else {
                        self.acts.push(Act::Type(a));
                    }
                }
            }
            Route::Board => self.board.cancel(),
            Route::Pill(b) if ok && self.pill_at(p) == Some(b) => match b {
                PillButton::Power => self.toggle(),
                PillButton::Keyboard => self.toggle_board(),
                PillButton::Camera => self.toggle_preview(),
            },
            _ => {}
        }
    }

    fn sent_at(&mut self, p: P2) {
        self.sent.rotate_right(1);
        self.sent[0] = p;
    }

    /// Run at display rate. `real` is where the system pointer is right now.
    pub fn tick(&mut self, t: f64, real: P2) -> (View, Vec<Act>) {
        self.now = self.now.max(t);
        // The pointer is somewhere we did not put it: the user took the mouse.
        // Several recent positions are accepted because the system lags a little.
        if self.sent.iter().all(|s| s.dist(real) > 4.0) {
            self.mouse_until = t + 0.7;
            self.engine.set_cursor(real);
            self.sent = [real; 6];
        }
        let out = self.engine.tick(t);
        self.pump();
        let on = out.mode == Mode::On && out.hand;
        let over = self.over_ui(out.cursor);

        if on && t >= self.mouse_until {
            match self.route {
                Route::Board => {
                    let q = self.to_board(out.cursor);
                    self.board.drag(q);
                }
                Route::Desktop => {
                    // Follow only once the press became a drag.
                    let locked = self.press_at.is_some_and(|(p, _)| p.dist(out.cursor) < 1.0);
                    if !locked {
                        self.press_at = None;
                        self.move_to(out.cursor);
                    }
                }
                Route::None if !over => self.move_to(out.cursor),
                _ => {}
            }
        }
        self.highlight = if on && !over && self.route == Route::None && out.gesture == ac_core::gesture::Gesture::Point {
            self.find(out.cursor).map(|f| f.0)
        } else {
            None
        };
        if self.note.as_ref().is_some_and(|n| t > n.0) {
            self.note = None;
        }
        let view = View {
            out,
            highlight: self.highlight,
            board_open: self.board_open,
            board_pointer: (on && self.board_open && self.board_rect().contains(out.cursor)).then(|| self.to_board(out.cursor)),
            over_ui: over,
            hover: if on { self.pill_at(out.cursor) } else { None },
            message: self.calib_message().or_else(|| self.note.as_ref().map(|n| n.1.clone())),
        };
        (view, std::mem::take(&mut self.acts))
    }

    fn move_to(&mut self, p: P2) {
        let q = P2::new(p.x.round(), p.y.round());
        if q != self.sent[0] {
            self.sent_at(q);
            self.acts.push(Act::Move(q));
        }
    }

    fn calib_message(&self) -> Option<String> {
        let c = self.calib.as_ref()?;
        Some(if c.closed { "2 of 2: touch thumb and index finger, and hold" } else { "1 of 2: hold your hand relaxed and open" }.into())
    }

    fn calibrate(&mut self, t: f64, hand: Option<&HandFrame>) {
        let Some(c) = &mut self.calib else { return };
        if t < c.since {
            return;
        }
        if t - c.since > 25.0 {
            self.calib = None;
            self.say("Calibration stopped: no steady hand was seen.", 5.0);
            return;
        }
        let Some(h) = hand else { return };
        let v = h.features().pinch_index;
        if c.closed && v > c.open_value * 0.7 {
            return; // not pinching yet
        }
        c.samples.push(v);
        if (c.samples.len() as f64) < CALIB_SECS * 20.0 {
            return;
        }
        c.samples.sort_by(f32::total_cmp);
        if !c.closed {
            // A low percentile: how close the fingers get while still "open".
            c.open_value = c.samples[c.samples.len() / 5];
            c.closed = true;
            c.samples.clear();
            c.since = t + 1.0;
            return;
        }
        let shut = c.samples[c.samples.len() * 3 / 4];
        let open = c.open_value;
        self.calib = None;
        if open - shut < 0.2 {
            self.say("Calibration failed: open and pinched looked alike. Try again.", 5.0);
            return;
        }
        let mut cfg = self.engine.config().clone();
        cfg.pinch_close = shut + (open - shut) * 0.24;
        cfg.pinch_open = shut + (open - shut) * 0.45;
        self.engine.set_config(cfg.sanitised());
        self.pump();
        self.acts.push(Act::Save);
        self.say("Calibration saved. Hold an open palm to start.", 5.0);
    }
}
