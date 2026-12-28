//! `aircontrol.exe --selftest`: checks each part on this computer and writes a report.
use crate::{app::exe_dir, settings, vision};
use ac_platform::{Camera, Frame, Scanner};
use ac_vision::{Image, PixelFormat};
use std::{fmt::Write, time::Instant};

pub fn run(show: bool) {
    let mut r = String::from("AirControl self-test\n====================\n\n");
    let mut line = |ok: bool, s: String| {
        let _ = writeln!(r, "[{}] {s}", if ok { " OK " } else { "FAIL" });
    };
    let (cfg, problem) = settings::load();
    line(problem.is_none(), problem.unwrap_or_else(|| "Settings file".into()));

    let (all, main, _) = ac_platform::screens();
    line(main.w > 0.0, format!("Screen: main {}x{}, all monitors {}x{}", main.w, main.h, all.w, all.h));

    let mut tracker = match vision::load_tracker(&exe_dir(), cfg.threads) {
        Ok(t) => {
            line(true, "Hand tracking models loaded".into());
            Some(t)
        }
        Err(e) => {
            line(false, format!("Hand tracking models: {e}"));
            None
        }
    };

    match ac_platform::list_cameras() {
        Ok(c) if c.is_empty() => line(false, "Camera: none found".into()),
        Ok(c) => {
            for (i, c) in c.iter().enumerate() {
                let best = c.modes.iter().fold(0.0f32, |a, m| a.max(m.2));
                line(!c.modes.is_empty(), format!("Camera {i}: {} ({} modes, up to {best:.0} fps)", c.name, c.modes.len()));
            }
        }
        Err(e) => line(false, format!("Camera list: {e}")),
    }

    let mut skip: Vec<String> = vec![];
    let opened = loop {
        match Camera::open(&cfg.camera_name, &skip) {
            Ok(Some(mut c)) => {
                let mut f = Frame::default();
                for _ in 0..45 {
                    let _ = c.read(&mut f); // let the exposure settle
                }
                if f.width > 0 && vision::is_black(&f) && cfg.camera_name.is_empty() {
                    line(true, format!("Skipped {}: it sends a black picture", c.name));
                    skip.push(c.name.clone());
                    continue;
                }
                break Ok(Some(c));
            }
            other => break other,
        }
    };
    match opened {
        Ok(Some(mut c)) => {
            line(true, format!("Using {}: {}x{} at {:.0} fps", c.name, c.width, c.height, c.fps));
            let (mut f, mut n, mut hands, mut ms, mut light) = (Frame::default(), 0, 0, vec![], 0.0);
            let start = Instant::now();
            while n < 120 && start.elapsed().as_secs() < 12 {
                if !matches!(c.read(&mut f), Ok(true)) {
                    continue;
                }
                n += 1;
                let img = Image { data: &f.data, width: f.width, height: f.height, stride: f.width * 4, format: PixelFormat::Bgrx };
                light = img.brightness();
                if let Some((_, t)) = tracker.as_mut() {
                    let s = Instant::now();
                    if let Ok(h) = t.process(&img) {
                        hands += (!h.is_empty()) as usize;
                        ms.push(s.elapsed().as_secs_f32() * 1000.0);
                    }
                }
            }
            let fps = n as f32 / start.elapsed().as_secs_f32();
            line(fps > 20.0, format!("Real camera speed: {fps:.1} fps"));
            line(light > 40.0, format!("Brightness: {light:.0} of 255 (below 40 is too dark)"));
            ms.sort_by(f32::total_cmp);
            if !ms.is_empty() {
                let p95 = ms[ms.len() * 95 / 100];
                line(p95 < 25.0, format!("Tracking time: median {:.1} ms, 95% under {p95:.1} ms (goal 25)", ms[ms.len() / 2]));
                line(hands > 0, format!("Hand seen in {hands} of {n} frames (show your hand during the test)"));
            }
        }
        Ok(None) => line(false, "No camera gives a picture. Check the privacy cover or key.".into()),
        Err(e) => line(false, format!("Camera: {e}")),
    }

    match Scanner::new() {
        Ok(s) => {
            let p = ac_platform::cursor().unwrap_or_default();
            let t = Instant::now();
            match s.scan(Scanner::root_at(p)) {
                Ok(f) => {
                    line(true, format!("Button snapping: {} controls found in {:.0} ms", f.rects.len(), t.elapsed().as_secs_f32() * 1000.0))
                }
                Err(e) => line(false, format!("Button snapping: {e}")),
            }
        }
        Err(e) => line(false, format!("Button snapping: {e}")),
    }

    let path = settings::dir().join("selftest.txt");
    let _ = std::fs::create_dir_all(settings::dir());
    let _ = std::fs::write(&path, &r);
    if show {
        ac_platform::open_file(&path);
    }
}
