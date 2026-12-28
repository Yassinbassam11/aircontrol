mod camera;
mod input;
mod overlay;
mod shell;
mod uia;

pub use camera::{list_cameras, Camera, CameraInfo};
pub use input::{cursor, Input};
pub use overlay::Overlay;
pub use shell::*;
pub use uia::{Scan, Scanner};

pub type Result<T> = windows::core::Result<T>;
pub use windows::core::Error;
