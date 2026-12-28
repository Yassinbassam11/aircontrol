//! Everything that talks to the operating system lives here, and all `unsafe`
//! code with it. To support another OS, add a module next to `win` that offers
//! the same types.
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;

/// A camera frame converted to top-down BGRX.
#[derive(Clone, Default)]
pub struct Frame {
    pub data: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Backspace,
    Enter,
    Tab,
    Escape,
    Left,
    Right,
}

/// Software cameras (phone links, recorders) often send a black picture when
/// nothing is connected, so real ones are tried first.
fn is_virtual(name: &str) -> bool {
    let n = name.to_lowercase();
    ["virtual", "ivcam", "droidcam", "obs", "epoccam", "iriun", "manycam", "snap camera", "xsplit", "ndi", "camo", "nvidia broadcast"]
        .iter()
        .any(|v| n.contains(v))
}

/// Index of the camera to open.
pub fn choose_camera(names: &[String], prefer: &str, skip: &[String]) -> Option<usize> {
    if !prefer.is_empty() {
        if let Some(i) = names.iter().position(|n| n == prefer) {
            return Some(i);
        }
    }
    let free = |i: &usize| !skip.contains(&names[*i]);
    (0..names.len()).filter(free).min_by_key(|i| (is_virtual(&names[*i]), *i))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_camera_beats_a_phone_link() {
        let n = ["e2eSoft iVCam".to_string(), "Integrated Webcam".to_string()];
        assert_eq!(choose_camera(&n, "", &[]), Some(1));
        assert_eq!(choose_camera(&n, "e2eSoft iVCam", &[]), Some(0));
        assert_eq!(choose_camera(&n, "unplugged one", &[]), Some(1));
        assert_eq!(choose_camera(&n, "", &n[1..]), Some(0));
        assert_eq!(choose_camera(&n, "", &n), None);
    }
}
