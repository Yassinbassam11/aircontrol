//! track_raw <ort lib> <model dir> <file.rgb> <w> <h> <max hands> [still]
//! Reads raw RGB frames and prints landmarks, one hand per line. Used to compare
//! with the reference MediaPipe build (see training/compare_mediapipe.py).
use ac_vision::*;
use std::time::Instant;
fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let rt = Runtime::load(a[1].as_ref())?;
    let (w, h, n): (usize, usize, usize) = (a[4].parse()?, a[5].parse()?, a[6].parse()?);
    let still = a.len() > 7;
    let mut t = Tracker::new(&rt, a[2].as_ref(), TrackerOptions { max_hands: n, threads: 2, ..Default::default() })?;
    let data = std::fs::read(&a[3])?;
    let (mut det, mut trk) = (vec![], vec![]);
    for (i, f) in data.chunks_exact(w * h * 3).enumerate() {
        if still {
            t.reset();
        }
        let s = Instant::now();
        let hands = t.process(&Image { data: f, width: w, height: h, stride: w * 3, format: PixelFormat::Rgb })?;
        let ms = s.elapsed().as_secs_f64() * 1e3;
        if t.ran_detector {
            det.push(ms)
        } else {
            trk.push(ms)
        }
        for hd in hands {
            print!("{i} {:.3} {:.3}", hd.presence, hd.right);
            for p in hd.px {
                print!(" {:.2} {:.2}", p.x, p.y);
            }
            println!();
        }
    }
    for (name, v) in [("with detector", &mut det), ("tracking only", &mut trk)] {
        v.sort_by(f64::total_cmp);
        if !v.is_empty() {
            eprintln!("{name}: n={} median {:.1} ms, p95 {:.1} ms", v.len(), v[v.len() / 2], v[v.len() * 95 / 100]);
        }
    }
    Ok(())
}
