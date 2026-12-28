//! Camera and hand-tracking threads.
use crate::{app::Shared, settings::log};
use ac_core::{hand::P3, HandFrame};
use ac_platform::{Camera, Frame};
use ac_vision::{Hand, Image, PixelFormat, Runtime, Tracker, TrackerOptions};
use std::{
    path::{Path, PathBuf},
    sync::{atomic::Ordering, Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

/// Holds only the newest frame. An old one is overwritten, never queued.
#[derive(Default)]
pub struct Slot {
    inner: Mutex<(Frame, Option<Instant>)>,
    ready: Condvar,
}

impl Slot {
    fn put(&self, f: &mut Frame, at: Instant) {
        if let Ok(mut g) = self.inner.lock() {
            std::mem::swap(&mut g.0, f);
            g.1 = Some(at);
        }
        self.ready.notify_one();
    }
    fn take(&self, f: &mut Frame, wait: Duration) -> Option<Instant> {
        let g = self.inner.lock().ok()?;
        let (mut g, _) = self.ready.wait_timeout_while(g, wait, |g| g.1.is_none()).ok()?;
        let at = g.1.take()?;
        std::mem::swap(&mut g.0, f);
        Some(at)
    }
}

/// A recorded clip in place of the camera, for testing: raw RGB frames.
#[derive(Clone, Debug)]
pub struct Clip {
    pub path: PathBuf,
    pub width: usize,
    pub height: usize,
    pub fps: f32,
}

pub fn camera_thread(sh: Arc<Shared>, slot: Arc<Slot>, clip: Option<Clip>) {
    if let Some(c) = clip {
        return play_clip(&sh, &slot, &c);
    }
    let mut cam: Option<Camera> = None;
    let mut frame = Frame::default();
    let mut chosen = String::new();
    // Cameras that only sent black pictures, and how many such frames in a row.
    let (mut skip, mut black): (Vec<String>, u32) = (vec![], 0);
    while sh.running() {
        let (want, prefer) = match sh.session.lock() {
            Ok(s) => (s.wants_camera(), s.engine.config().camera_name.clone()),
            Err(_) => return,
        };
        if !want || prefer != chosen {
            cam = None;
            skip.clear();
            chosen = prefer;
        }
        if !want {
            std::thread::sleep(Duration::from_millis(60));
            continue;
        }
        if cam.is_none() {
            black = 0;
            match Camera::open(&chosen, &skip) {
                Ok(Some(c)) => {
                    log(&format!("camera: {} {}x{} at {:.0} fps", c.name, c.width, c.height, c.fps));
                    cam = Some(c);
                }
                Ok(None) if skip.is_empty() => sh.say("No camera found. Connect one, then wait a moment.", 4.0),
                Ok(None) => {
                    skip.clear();
                    sh.say("The camera picture is black. Open its privacy cover or add light.", 6.0);
                }
                Err(e) => {
                    log(&format!("camera error: {e}"));
                    let denied = e.code().0 as u32 == 0x8007_0005;
                    sh.say(
                        if denied {
                            "Windows blocks the camera. Allow it in Settings > Privacy > Camera."
                        } else {
                            "The camera could not start. Is another app using it?"
                        },
                        4.0,
                    );
                }
            }
            if cam.is_none() {
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
        }
        match cam.as_mut().map(|c| c.read(&mut frame)) {
            Some(Ok(true)) => {
                black = if is_black(&frame) { black + 1 } else { 0 };
                slot.put(&mut frame, Instant::now());
                if black > 60 {
                    if let Some(c) = cam.take() {
                        log(&format!("{} only sends black pictures", c.name));
                        skip.push(c.name.clone());
                    }
                    if !chosen.is_empty() {
                        sh.say("The chosen camera sends a black picture. Is the phone connected?", 6.0);
                        std::thread::sleep(Duration::from_secs(2));
                    }
                }
            }
            Some(Err(e)) => {
                log(&format!("camera stopped: {e}"));
                sh.say("The camera stopped. Trying again.", 3.0);
                cam = None;
                std::thread::sleep(Duration::from_millis(800));
            }
            _ => {}
        }
    }
}

pub fn is_black(f: &Frame) -> bool {
    let img = Image { data: &f.data, width: f.width, height: f.height, stride: f.width * 4, format: PixelFormat::Bgrx };
    img.brightness() < 6.0
}

fn play_clip(sh: &Shared, slot: &Slot, c: &Clip) {
    let Ok(data) = std::fs::read(&c.path) else {
        log("clip not readable");
        return;
    };
    let mut frame = Frame::default();
    let size = c.width * c.height * 3;
    while sh.running() && data.len() >= size {
        for rgb in data.chunks_exact(size) {
            if !sh.running() {
                return;
            }
            frame.width = c.width;
            frame.height = c.height;
            frame.data.clear();
            for p in rgb.as_chunks::<3>().0 {
                frame.data.extend_from_slice(&[p[2], p[1], p[0], 255]);
            }
            slot.put(&mut frame, Instant::now());
            std::thread::sleep(Duration::from_secs_f32(1.0 / c.fps));
        }
    }
}

/// Pixels to mirrored image-height units, so moving right increases x.
pub fn to_hand_frame(h: &Hand, w: usize, height: usize, t: f64) -> HandFrame {
    let s = 1.0 / height as f32;
    HandFrame {
        t,
        lm: h.px.map(|p| P3 { x: (w as f32 - p.x) * s, y: p.y * s, z: p.z * s }),
        world: h.world.map(|p| P3 { x: -p.x, ..p }),
        score: h.presence,
        right: h.right > 0.5,
    }
}

pub const PREVIEW: (u32, u32) = (288, 216);

fn preview(f: &Frame, out: &mut Vec<u8>) -> (u32, u32) {
    let w = PREVIEW.0 as usize;
    let h = (w * f.height / f.width.max(1)).clamp(1, PREVIEW.1 as usize * 2);
    out.clear();
    for y in 0..h {
        let row = y * f.height / h * f.width;
        for x in 0..w {
            let i = (row + (w - 1 - x) * f.width / w) * 4;
            out.extend_from_slice(&[f.data[i + 2], f.data[i + 1], f.data[i]]);
        }
    }
    (w as u32, h as u32)
}

pub fn load_tracker(dir: &Path, threads: usize) -> ac_vision::Result<(Runtime, Tracker)> {
    let rt = Runtime::load(&dir.join("onnxruntime.dll"))?;
    let t = Tracker::new(&rt, &dir.join("models"), TrackerOptions { threads, ..Default::default() })?;
    Ok((rt, t))
}

pub fn vision_thread(sh: Arc<Shared>, slot: Arc<Slot>, mut tracker: Tracker, record: Option<PathBuf>) {
    ac_platform::raise_thread_priority();
    let mut rec = record.and_then(|p| std::fs::File::create(p).ok()).map(std::io::BufWriter::new);
    let mut frame = Frame::default();
    let mut small = Vec::new();
    let (mut n, mut last_preview) = (0u64, Instant::now());
    let mut times: Vec<f32> = Vec::with_capacity(2048);
    let mut since = Instant::now();
    let (mut dark, mut warned) = (0, None::<Instant>);
    while sh.running() {
        let Some(at) = slot.take(&mut frame, Duration::from_millis(250)) else { continue };
        if frame.width == 0 || frame.data.len() < frame.width * frame.height * 4 {
            continue;
        }
        n += 1;
        let busy = match sh.session.lock() {
            Ok(s) => s.engine.mode() == ac_core::Mode::On || s.calibrating(),
            Err(_) => return,
        };
        // While paused, look for the open palm at a third of the rate.
        if !busy && n % 3 != 0 {
            continue;
        }
        let img = Image { data: &frame.data, width: frame.width, height: frame.height, stride: frame.width * 4, format: PixelFormat::Bgrx };
        let hands = match tracker.process(&img) {
            Ok(h) => h,
            Err(e) => {
                log(&format!("tracking error: {e}"));
                tracker.reset();
                continue;
            }
        };
        let t = sh.time(at);
        let hf = hands.first().map(|h| to_hand_frame(h, frame.width, frame.height, t));
        if let Ok(mut s) = sh.session.lock() {
            s.on_frame(t, hf.as_ref());
        }
        sh.wake();
        times.push(at.elapsed().as_secs_f32() * 1000.0);

        if let (Some(r), Some(h)) = (rec.as_mut(), hf.as_ref()) {
            use std::io::Write;
            if serde_json::to_writer(&mut *r, h).is_ok() {
                let _ = r.write_all(b"\n");
            }
        }
        if sh.preview_on.load(Ordering::Relaxed) && last_preview.elapsed() > Duration::from_millis(60) {
            last_preview = Instant::now();
            let size = preview(&frame, &mut small);
            if let Ok(mut p) = sh.preview.lock() {
                p.0.clone_from(&small);
                p.1 = size;
                p.2 = hf;
                p.3 += 1;
            }
        }
        if n % 30 == 0 {
            dark = if img.brightness() < 40.0 { dark + 1 } else { 0 };
        }
        if since.elapsed() > Duration::from_secs(20) && busy {
            let fps = times.len() as f32 / since.elapsed().as_secs_f32();
            times.sort_by(f32::total_cmp);
            let q = |p: f32| times.get(((times.len() as f32 - 1.0) * p) as usize).copied().unwrap_or(0.0);
            log(&format!("{fps:.1} fps, frame to pointer: median {:.1} ms, 95% {:.1} ms", q(0.5), q(0.95)));
            let quiet = warned.is_none_or(|w| w.elapsed() > Duration::from_secs(300));
            if quiet && (dark > 5 || fps < 20.0) {
                warned = Some(Instant::now());
                sh.say(
                    if dark > 5 {
                        "It is dark. More light makes tracking much steadier."
                    } else {
                        "The camera is running slowly. More light often helps."
                    },
                    6.0,
                );
            }
            times.clear();
            since = Instant::now();
        } else if !busy {
            times.clear();
            since = Instant::now();
        }
    }
}

/// Feed hand positions saved with `--record` instead of using the camera.
pub fn replay_thread(sh: Arc<Shared>, path: PathBuf) {
    let Ok(text) = std::fs::read_to_string(&path) else {
        log("replay file not readable");
        return;
    };
    let hands: Vec<HandFrame> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let (start, t0) = (Instant::now() + Duration::from_secs(1), hands.first().map(|h| h.t).unwrap_or(0.0));
    for mut h in hands {
        let at = start + Duration::from_secs_f64((h.t - t0).max(0.0));
        std::thread::sleep(at.saturating_duration_since(Instant::now()));
        if !sh.running() {
            return;
        }
        h.t = sh.time(Instant::now());
        if let Ok(mut s) = sh.session.lock() {
            s.on_frame(h.t, Some(&h));
        }
        sh.wake();
    }
    log("replay finished");
    while sh.running() {
        std::thread::sleep(Duration::from_millis(50));
    }
}
