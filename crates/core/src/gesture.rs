//! Turns pose features into one stable gesture at a time.
use crate::{config::Config, hand::Features};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// Hand visible, nothing special: moves the pointer.
    Point,
    PinchIndex,
    PinchMiddle,
    Scroll,
    /// Lifts the "mouse": the pointer stays while the hand moves.
    Fist,
}

#[derive(Clone, Debug)]
pub struct Recogniser {
    current: Gesture,
    candidate: Gesture,
    count: u32,
    close: f32,
    open: f32,
    right_click: bool,
}

/// Four curled fingers. A real pinch keeps the index finger well above this.
pub fn is_fist(f: &Features) -> bool {
    f.ext.iter().all(|e| *e < 0.57) && f.ext[0] < 0.52
}

/// `wide` asks for clearly stretched fingers. It is used for switching *off*,
/// because a relaxed hand resting on the pointer also looks fairly open.
pub fn is_open_palm(f: &Features, wide: bool) -> bool {
    let (ext, spread, thumb) = if wide { (0.91, 0.42, 0.52) } else { (0.88, 0.33, 0.45) };
    f.ext.iter().all(|e| *e > ext) && f.spread > spread && f.thumb_out > thumb && f.upright > 1.35 && f.pinch_index > 0.7
}

fn is_scroll(f: &Features, held: bool) -> bool {
    let (up, down) = if held { (0.80, 0.74) } else { (0.87, 0.64) };
    f.ext[0] > up && f.ext[1] > up && f.ext[2] < down && f.ext[3] < down + 0.1 && f.pinch_index > 0.5 && f.upright > 0.9
}

impl Recogniser {
    pub fn new(c: &Config) -> Self {
        Self {
            current: Gesture::Point,
            candidate: Gesture::Point,
            count: 0,
            close: c.pinch_close,
            open: c.pinch_open,
            right_click: c.right_click,
        }
    }
    pub fn reset(&mut self) {
        self.current = Gesture::Point;
        self.candidate = Gesture::Point;
        self.count = 0;
    }
    pub fn current(&self) -> Gesture {
        self.current
    }

    pub fn update(&mut self, f: &Features) -> Gesture {
        // `sure` gestures switch at once, the rest need two frames in a row.
        let (want, sure) = self.classify(f);
        if want == self.current {
            self.count = 0;
            self.candidate = want;
            return want;
        }
        if want == self.candidate {
            self.count += 1;
        } else {
            self.candidate = want;
            self.count = 1;
        }
        let need = match (sure, want) {
            (true, _) => 1,
            (_, Gesture::Fist | Gesture::Scroll) => 3,
            _ => 2,
        };
        if self.count >= need {
            self.current = want;
            self.count = 0;
        }
        self.current
    }

    fn classify(&self, f: &Features) -> (Gesture, bool) {
        use Gesture::*;
        match self.current {
            // Hold a pinch until it clearly opens, whatever the other fingers do.
            PinchIndex if f.pinch_index < self.open => return (PinchIndex, true),
            PinchMiddle if f.pinch_middle < self.open => return (PinchMiddle, true),
            PinchIndex => return (Point, f.pinch_index > self.open * 1.35),
            PinchMiddle => return (Point, f.pinch_middle > self.open * 1.35),
            Fist if f.ext[0] < 0.62 && f.ext[1] < 0.66 => return (Fist, true),
            Scroll if is_scroll(f, true) => return (Scroll, true),
            _ => {}
        }
        if is_fist(f) {
            return (Fist, false);
        }
        // Both fingers may be close to the thumb; the nearer one wins.
        if f.pinch_index < self.close && f.ext[0] > 0.52 && f.pinch_index <= f.pinch_middle + 0.03 {
            return (PinchIndex, f.pinch_index < self.close * 0.8);
        }
        // While pointing with one finger the thumb rests on a *curled* middle
        // finger. A deliberate middle pinch keeps that finger fairly straight.
        if self.right_click && f.pinch_middle < self.close && f.ext[1] > 0.66 && f.ext[2] > 0.6 && f.pinch_index > self.close + 0.06 {
            return (PinchMiddle, false);
        }
        if is_scroll(f, false) {
            return (Scroll, false);
        }
        (Point, false)
    }
}
