use crate::{settings, settings::log, vision, vision::Clip};
use ac_core::{gesture::Gesture, Config, HandFrame, Mode, Rect, P2};
use ac_keyboard::{Keyboard, Lang, Lexicon, TextAction};
use ac_platform::{cursor, screens, Command, Input, Key, Overlay, Scanner, Shell};
use ac_session::{Act, Session, Targets, View};
use ac_ui::{pill_size, Painter, PillView};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex,
    },
    time::{Duration, Instant},
};

type Preview = (Vec<u8>, (u32, u32), Option<HandFrame>, u64);

pub struct Shared {
    pub session: Mutex<Session>,
    pub preview: Mutex<Preview>,
    pub preview_on: AtomicBool,
    view: Mutex<Option<View>>,
    stop: AtomicBool,
    start: Instant,
    signal: (Mutex<bool>, Condvar),
}

impl Shared {
    pub fn running(&self) -> bool {
        !self.stop.load(Ordering::Relaxed)
    }
    pub fn time(&self, at: Instant) -> f64 {
        at.duration_since(self.start).as_secs_f64()
    }
    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
    pub fn say(&self, text: &str, secs: f64) {
        if let Ok(mut s) = self.session.lock() {
            s.say(text, secs);
        }
    }
    /// A new hand position is ready: act on it now, not at the next tick.
    pub fn wake(&self) {
        if let Ok(mut g) = self.signal.0.lock() {
            *g = true;
        }
        self.signal.1.notify_one();
    }
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default()
}

pub fn main() {
    ac_platform::init_process();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str, i: usize| args.iter().position(|a| a == name).and_then(|p| args.get(p + 1 + i)).cloned();

    std::panic::set_hook(Box::new(|info| {
        Input::release_all();
        log(&format!("crash: {info}"));
    }));
    if args.iter().any(|a| a == "--selftest") {
        return crate::selftest::run(!args.iter().any(|a| a == "--quiet"));
    }
    if !ac_platform::single_instance() {
        ac_platform::message_box("AirControl is already running. Look for its icon near the clock.", false);
        return;
    }
    let clip = value("--clip", 0).map(|p| {
        let num = |i, d: f32| value("--clip", i).and_then(|v| v.parse().ok()).unwrap_or(d);
        Clip { path: p.into(), width: num(1, 640.0) as usize, height: num(2, 480.0) as usize, fps: num(3, 30.0) }
    });
    if let Err(e) =
        run(clip, value("--record", 0).map(PathBuf::from), value("--replay", 0).map(PathBuf::from), args.iter().any(|a| a == "--start"))
    {
        Input::release_all();
        log(&format!("stopped: {e}"));
        ac_platform::message_box(&format!("AirControl could not start.\n\n{e}"), true);
    }
}

fn run(clip: Option<Clip>, record: Option<PathBuf>, replay: Option<PathBuf>, start: bool) -> Result<(), String> {
    let (cfg, problem) = settings::load();
    let (_rt, tracker) = vision::load_tracker(&exe_dir(), cfg.threads).map_err(|e| {
        format!("Hand tracking did not load. Keep onnxruntime.dll and the models folder next to aircontrol.exe.\nIf they are there, install the Microsoft Visual C++ Redistributable (x64).\n\nDetails: {e}")
    })?;
    let lang = if cfg.language == "ar" { Lang::Ar } else { Lang::En };
    let board = Keyboard::new(
        Lexicon::parse(include_str!("../../../assets/words_en.txt"), Lang::En),
        Lexicon::parse(include_str!("../../../assets/words_ar.txt"), Lang::Ar),
        lang,
    );
    let (desktop, main, work) = screens();
    let mut session = Session::new(cfg.clone(), board, desktop, main, work);
    if let Some(p) = cursor() {
        session.engine.set_cursor(p);
    }
    let hint = if cfg.palm_toggle { "Hold an open palm to the camera, or press Ctrl+Alt+Space." } else { "Press Ctrl+Alt+Space to start." };
    session.say(problem.as_deref().unwrap_or(hint), 8.0);
    if start {
        session.toggle();
    }

    let sh = Arc::new(Shared {
        session: Mutex::new(session),
        preview: Mutex::new((vec![], (0, 0), None, 0)),
        preview_on: AtomicBool::new(cfg.preview),
        view: Mutex::new(None),
        stop: AtomicBool::new(false),
        start: Instant::now(),
        signal: (Mutex::new(false), Condvar::new()),
    });
    let slot = Arc::new(vision::Slot::default());
    let mut threads = vec![];
    let mut spawn = |name: &str, f: Box<dyn FnOnce() + Send>| {
        threads.push((name.to_string(), std::thread::Builder::new().name(name.into()).spawn(f).map_err(|e| e.to_string())?));
        Ok::<_, String>(())
    };
    if let Some(r) = replay {
        let s = sh.clone();
        spawn("replay", Box::new(move || vision::replay_thread(s, r)))?;
    } else {
        let (s, l) = (sh.clone(), slot.clone());
        spawn("camera", Box::new(move || vision::camera_thread(s, l, clip)))?;
        let s = sh.clone();
        spawn("vision", Box::new(move || vision::vision_thread(s, slot, tracker, record)))?;
    }
    let s = sh.clone();
    spawn("control", Box::new(move || control_thread(s)))?;
    let s = sh.clone();
    // Not joined at exit: another program may be blocking its call.
    std::thread::Builder::new().name("controls".into()).spawn(move || target_thread(s)).map_err(|e| e.to_string())?;

    let result = ui_loop(&sh, &threads);
    if let Ok(mut s) = sh.session.lock() {
        s.pause();
    }
    sh.wake();
    std::thread::sleep(Duration::from_millis(30));
    sh.stop.store(true, Ordering::Relaxed);
    Input::release_all();
    // The camera thread may be waiting for a frame; give everyone a moment.
    let end = Instant::now() + Duration::from_millis(800);
    while Instant::now() < end && threads.iter().any(|t| !t.1.is_finished()) {
        std::thread::sleep(Duration::from_millis(10));
    }
    log("closed normally");
    result
}

/// Moves the pointer about 120 times a second and performs clicks and typing.
fn control_thread(sh: Arc<Shared>) {
    ac_platform::raise_thread_priority();
    let mut input = Input::new();
    while sh.running() {
        if let Ok(g) = sh.signal.0.lock() {
            if let Ok((mut g, _)) = sh.signal.1.wait_timeout_while(g, Duration::from_millis(8), |w| !*w) {
                *g = false;
            }
        }
        let Some(real) = cursor() else { continue }; // lock screen or permission prompt
        let (view, acts, cfg) = {
            let Ok(mut s) = sh.session.lock() else { return };
            let (v, a) = s.tick(sh.now(), real);
            let c = a.contains(&Act::Save).then(|| s.engine.config().clone());
            (v, a, c)
        };
        for a in acts {
            match a {
                Act::Move(p) => input.move_to(p),
                Act::LeftDown(p) => input.left_down(p),
                Act::LeftUp(p) => input.left_up(Some(p)),
                Act::RightClick(p) => input.right_click(p),
                Act::Wheel(n) => input.wheel(n),
                Act::Type(t) => match t {
                    TextAction::Text(s) => input.text(&s),
                    TextAction::Backspace(n) => input.press(Key::Backspace, n),
                    TextAction::Enter => input.press(Key::Enter, 1),
                    TextAction::Tab => input.press(Key::Tab, 1),
                    TextAction::Escape => input.press(Key::Escape, 1),
                    TextAction::Left => input.press(Key::Left, 1),
                    TextAction::Right => input.press(Key::Right, 1),
                    TextAction::Close => {}
                },
                Act::Save => {}
            }
        }
        if let Some(c) = cfg {
            // Saving touches the disk, so it must not run on this thread.
            std::thread::spawn(move || settings::save(&c));
        }
        if let Ok(mut v) = sh.view.lock() {
            *v = Some(view);
        }
    }
}

/// Finds buttons to snap to, and notices password fields.
fn target_thread(sh: Arc<Shared>) {
    let scanner = match Scanner::new() {
        Ok(s) => s,
        Err(e) => return log(&format!("button snapping is unavailable: {e}")),
    };
    let (mut root, mut next, mut pw_check) = (0isize, 0.0, 0.0);
    while sh.running() {
        std::thread::sleep(Duration::from_millis(60));
        let now = sh.now();
        let (want, stale, board, at) = match sh.session.lock() {
            Ok(s) => (s.wants_targets(), s.targets_stale(), s.board_open, s.engine.target()),
            Err(_) => return,
        };
        if board && now >= pw_check {
            pw_check = now + 0.3;
            let private = scanner.password_focused();
            if let Ok(mut s) = sh.session.lock() {
                s.board.set_private(private);
            }
        }
        if !want {
            continue;
        }
        let r = Scanner::root_at(at);
        if r == 0 || (r == root && now < next && !stale) {
            continue;
        }
        let begin = sh.now();
        let rects = scanner.scan(r).map(|s| s.rects).unwrap_or_default();
        let took = sh.now() - begin;
        // Slow windows are scanned less often.
        next = sh.now() + (took * 5.0).clamp(0.7, 6.0);
        root = r;
        if let Ok(mut s) = sh.session.lock() {
            s.set_targets(Targets { at: begin, rects });
        }
    }
}

fn ui_loop(sh: &Arc<Shared>, threads: &[(String, std::thread::JoinHandle<()>)]) -> Result<(), String> {
    let err = |e: ac_platform::Error| e.to_string();
    let shell = Shell::new().map_err(err)?;
    if !shell.missing_hotkeys.is_empty() {
        log(&format!("shortcuts already used by another app: {:?}", shell.missing_hotkeys));
        sh.say("Some shortcuts are used by another app. Use the icon near the clock.", 8.0);
    }
    let mut painter = Painter::new();
    let (mut ring, mut light, mut board, mut pill, mut cam) = (
        Overlay::new().map_err(err)?,
        Overlay::new().map_err(err)?,
        Overlay::new().map_err(err)?,
        Overlay::new().map_err(err)?,
        Overlay::new().map_err(err)?,
    );
    let mut drawn_ring = None;
    let mut drawn_light: Option<Rect> = None;
    let mut drawn_pill: Option<PillView> = None;
    let mut drawn_cam = 0u64;
    let (mut second, mut board_next) = (Instant::now(), Instant::now());
    let mut stamp = settings::modified();
    let mut scr = screens();

    loop {
        for c in shell.pump(7) {
            let Ok(mut s) = sh.session.lock() else { return Err("internal error".into()) };
            match c {
                Command::Toggle => s.toggle(),
                Command::Keyboard => s.toggle_board(),
                Command::Preview => s.toggle_preview(),
                Command::Calibrate => s.start_calibration(),
                Command::Settings => {
                    drop(s);
                    ac_platform::open_file(&settings::path());
                }
                Command::Quit => return Ok(()),
            }
        }
        if let Some(t) = threads.iter().find(|t| t.1.is_finished()) {
            return Err(format!("The {} part stopped. Details are in {}", t.0, settings::dir().join("aircontrol.log").display()));
        }
        let Some(v) = sh.view.lock().ok().and_then(|v| v.clone()) else { continue };
        let (scale, unit, board_rect, pill_rect, snap, preview) = {
            let Ok(s) = sh.session.lock() else { return Err("internal error".into()) };
            let due = s.board_open && board_next.elapsed() >= Duration::from_millis(14);
            (s.scale(), s.unit(), s.board_rect(), s.pill_rect(), due.then(|| s.board.snapshot()), s.preview)
        };
        sh.preview_on.store(preview, Ordering::Relaxed);
        let o = &v.out;
        let on = o.mode == Mode::On;

        // Pointer ring.
        if (on && o.hand && v.board_pointer.is_none()) || o.toggle > 0.0 {
            let look = ((o.pinch * 12.0) as i32, o.gesture, (o.toggle * 60.0) as i32, on, scale.to_bits());
            let half = (76.0 * scale).ceil() / 2.0;
            let (x, y) = ((o.cursor.x - half).round() as i32, (o.cursor.y - half).round() as i32);
            if drawn_ring != Some(look) || !ring.is_shown() {
                if let Some(p) = painter.ring(scale, o.pinch, if o.pinch >= 1.0 { Gesture::PinchIndex } else { o.gesture }, o.toggle, on) {
                    let _ = ring.show(p.data(), p.width(), p.height(), x, y);
                }
                drawn_ring = Some(look);
            } else {
                ring.move_to(x, y);
            }
        } else {
            ring.hide();
        }

        // Highlight of the control that a click would hit.
        match v.highlight {
            Some(r) if r.w < 900.0 && r.h < 300.0 => {
                if drawn_light != Some(r) || !light.is_shown() {
                    if let Some(p) = painter.highlight(r.w, r.h, scale) {
                        let _ = light.show(p.data(), p.width(), p.height(), r.x as i32 - 4, r.y as i32 - 4);
                    }
                    drawn_light = Some(r);
                }
            }
            _ => light.hide(),
        }

        // Keyboard.
        if !v.board_open {
            board.hide();
        } else if let Some(k) = snap {
            board_next = Instant::now();
            if let Some(p) = painter.keyboard(&k, unit, v.board_pointer, o.pinch) {
                let _ = board.show(p.data(), p.width(), p.height(), board_rect.x as i32, board_rect.y as i32);
            }
        }

        // Status bar.
        let look = PillView { on, hand: o.hand, keyboard: v.board_open, camera: preview, hover: v.hover, message: v.message.clone() };
        if drawn_pill.as_ref() != Some(&look) {
            if let Some(p) = painter.pill(&look, scale) {
                let (w, h) = pill_size(scale);
                let x = pill_rect.x + w - p.width() as f32;
                let y = pill_rect.y + h - p.height() as f32;
                let _ = pill.show(p.data(), p.width(), p.height(), x.round() as i32, y.round() as i32);
            }
            drawn_pill = Some(look);
        }

        // Camera view.
        if preview {
            if let Ok(p) = sh.preview.lock() {
                if p.3 != drawn_cam && p.1 .0 > 0 {
                    drawn_cam = p.3;
                    if let Some(m) = painter.preview(&p.0, p.1 .0, p.1 .1, p.2.as_ref()) {
                        let at = P2::new(pill_rect.x + pill_rect.w - m.width() as f32, pill_rect.y - 52.0 * scale - m.height() as f32);
                        let _ = cam.show(m.data(), m.width(), m.height(), at.x as i32, at.y as i32);
                    }
                }
            }
        } else {
            cam.hide();
        }

        if second.elapsed() > Duration::from_secs(1) {
            second = Instant::now();
            for w in [&light, &board, &cam, &pill, &ring] {
                if w.is_shown() {
                    w.raise();
                }
            }
            let now = screens();
            if now != scr {
                scr = now;
                drawn_pill = None;
                if let Ok(mut s) = sh.session.lock() {
                    s.set_screens(now.0, now.1, now.2);
                }
            }
            let m = settings::modified();
            if m != stamp {
                stamp = m;
                let (c, problem): (Config, _) = settings::load();
                if let Ok(mut s) = sh.session.lock() {
                    match problem {
                        Some(p) => s.say(&p, 6.0),
                        None if c != *s.engine.config() => s.apply_config(c),
                        None => {}
                    }
                }
            }
        }
    }
}
