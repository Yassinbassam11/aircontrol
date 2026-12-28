//! Renders every element to PNG for checking by eye: shots <out dir>
use ac_core::{gesture::Gesture, P2};
use ac_keyboard::*;
use ac_ui::*;
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let mut p = Painter::new();
    let lex = |s, l| Lexicon::parse(s, l);
    let mut k = Keyboard::new(
        lex(include_str!("../../../assets/words_en.txt"), Lang::En),
        lex(include_str!("../../../assets/words_ar.txt"), Lang::Ar),
        Lang::En,
    );
    let swipe = |k: &mut Keyboard, w: &str, end: bool| {
        let l = k.layout().clone();
        let c: Vec<P2> = w.chars().filter_map(layout::fold).filter_map(|c| l.char_pos(c)).collect();
        k.press(c[0]);
        for s in c.windows(2) {
            for i in 0..=12 {
                k.drag(s[0].lerp(s[1], i as f32 / 12.0));
            }
        }
        if end {
            k.release();
        }
    };
    let save = |pm: Option<Pixmap>, n: &str| pm.unwrap().save_png(format!("{dir}/{n}.png")).unwrap();
    swipe(&mut k, "hello", true);
    swipe(&mut k, "world", false);
    let last = *k.stroke().unwrap().points.last().unwrap();
    save(p.keyboard(&k.snapshot(), 84.0, Some(last), 1.0), "kb_en");
    k.cancel();
    k.press(k.layout().keys.iter().find(|x| x.action == Action::ToggleLang).unwrap().rect.center());
    k.release();
    swipe(&mut k, "مرحبا", true);
    save(p.keyboard(&k.snapshot(), 74.0, Some(P2::new(4.4, 1.7)), 0.3), "kb_ar");
    k.layer = Layer::Symbols;
    save(p.keyboard(&k.snapshot(), 74.0, None, 0.0), "kb_sym");
    let t = std::time::Instant::now();
    for i in 0..60 {
        p.keyboard(&k.snapshot(), 84.0, Some(P2::new(i as f32 * 0.1, 2.0)), 0.5);
    }
    println!("keyboard frame {:.2} ms", t.elapsed().as_secs_f64() * 1000.0 / 60.0);
    let mut sheet = Pixmap::new(1000, 230).unwrap();
    sheet.fill(tiny_skia_color());
    let mut put =
        |pm: Option<Pixmap>, x: i32, y: i32| sheet.draw_pixmap(x, y, pm.unwrap().as_ref(), &Default::default(), Default::default(), None);
    for (i, (pinch, g, tog, on)) in [
        (0.0, Gesture::Point, 0.0, true),
        (0.6, Gesture::Point, 0.0, true),
        (1.0, Gesture::PinchIndex, 0.0, true),
        (0.0, Gesture::Scroll, 0.0, true),
        (0.0, Gesture::Fist, 0.0, true),
        (0.0, Gesture::Point, 0.6, false),
        (0.0, Gesture::Point, 0.7, true),
    ]
    .into_iter()
    .enumerate()
    {
        put(p.ring(1.0, pinch, g, tog, on), 10 + i as i32 * 85, 10);
    }
    put(p.highlight(120.0, 34.0, 1.0), 640, 30);
    let v = PillView { on: true, hand: true, keyboard: true, camera: false, hover: Some(PillButton::Camera), message: None };
    put(p.pill(&v, 1.0), 10, 110);
    put(
        p.pill(
            &PillView {
                on: true,
                hand: false,
                keyboard: false,
                hover: None,
                message: Some("Too dark for reliable tracking. Add some light.".into()),
                camera: true,
            },
            1.0,
        ),
        400,
        100,
    );
    sheet.save_png(format!("{dir}/hud.png")).unwrap();
}
fn tiny_skia_color() -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(200, 206, 214, 255)
}
