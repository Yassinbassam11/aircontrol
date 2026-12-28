use ac_core::Config;
use std::{fs, path::PathBuf, sync::Mutex, time::SystemTime};

pub fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("AirControl")
}
pub fn path() -> PathBuf {
    dir().join("settings.toml")
}

const HEADER: &str = "\
# AirControl settings. Saved changes apply within a second.
# hand: \"any\", \"right\" or \"left\"          speed: pointer speed, 1.0 is normal
# acceleration: 0 = off                    scroll_speed: 1.0 is normal
# pinch_close / pinch_open: set by calibration (Ctrl+Alt+C)
# snapping: click the nearest button       snap_radius: how far snapping reaches
# palm_toggle: open palm starts and pauses. If false, the camera is off while paused.
# language: \"en\" or \"ar\"                  camera_name: \"\" = automatic

";

pub fn load() -> (Config, Option<String>) {
    match fs::read_to_string(path()) {
        Err(_) => {
            let c = Config::default();
            save(&c);
            (c, None)
        }
        Ok(s) => match toml::from_str::<Config>(&s) {
            Ok(c) => (c.sanitised(), None),
            Err(_) => (Config::default(), Some("The settings file has a mistake. Using normal settings.".into())),
        },
    }
}

/// Write to a temporary file first, so a crash cannot leave half a file.
pub fn save(c: &Config) {
    let Ok(body) = toml::to_string(c) else { return };
    let _ = fs::create_dir_all(dir());
    let tmp = path().with_extension("tmp");
    if fs::write(&tmp, format!("{HEADER}{body}")).is_ok() {
        let _ = fs::rename(&tmp, path());
    }
}

pub fn modified() -> Option<SystemTime> {
    fs::metadata(path()).and_then(|m| m.modified()).ok()
}

static LOG: Mutex<Option<fs::File>> = Mutex::new(None);

/// Timings and errors only. Never typed text, never images.
pub fn log(line: &str) {
    use std::io::Write;
    let Ok(mut g) = LOG.lock() else { return };
    if g.is_none() {
        let _ = fs::create_dir_all(dir());
        *g = fs::File::create(dir().join("aircontrol.log")).ok();
    }
    if let Some(f) = g.as_mut() {
        let _ = writeln!(f, "{line}");
    }
}
