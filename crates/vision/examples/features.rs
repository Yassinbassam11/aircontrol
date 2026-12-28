//! features <ort lib> <model dir> <file.rgb> <w> <h> <max hands>: print pose features per frame.
use ac_core::hand::{HandFrame, P3};
use ac_vision::*;
fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let rt = Runtime::load(a[1].as_ref())?;
    let (w, h, n): (usize, usize, usize) = (a[4].parse()?, a[5].parse()?, a[6].parse()?);
    let mut t = Tracker::new(&rt, a[2].as_ref(), TrackerOptions { max_hands: n, ..Default::default() })?;
    for (i, f) in std::fs::read(&a[3])?.chunks_exact(w * h * 3).enumerate() {
        for hd in t.process(&Image { data: f, width: w, height: h, stride: w * 3, format: PixelFormat::Rgb })? {
            let s = 1.0 / h as f32;
            let f = HandFrame {
                t: 0.0,
                lm: hd.px.map(|p| P3 { x: p.x * s, y: p.y * s, z: p.z * s }),
                world: hd.world,
                score: hd.presence,
                right: hd.right > 0.5,
            }
            .features();
            println!(
                "{i:3} palm {:.3} idx {:.2} mid {:.2} ext {:.2?} spread {:.2} thumb {:.2} up {:.2}",
                f.palm, f.pinch_index, f.pinch_middle, f.ext, f.spread, f.thumb_out, f.upright
            );
        }
    }
    Ok(())
}
