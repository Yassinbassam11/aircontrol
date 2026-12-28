use super::Result;
use crate::Frame;
use windows::{
    core::{Error, Interface, PWSTR},
    Win32::{
        Foundation::E_FAIL,
        Media::{DirectShow::*, MediaFoundation::*},
        System::Com::*,
    },
};

#[derive(Clone, Debug)]
pub struct CameraInfo {
    pub name: String,
    /// width, height, frames per second
    pub modes: Vec<(u32, u32, f32)>,
}

pub struct Camera {
    reader: IMFSourceReader,
    source: IMFMediaSource,
    pub name: String,
    pub width: usize,
    pub height: usize,
    pub fps: f32,
    stride: i32,
}

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

fn start() -> Result<()> {
    // SAFETY: both calls are reference counted and allowed on every thread.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_LITE)
    }
}

fn devices() -> Result<Vec<(String, IMFActivate)>> {
    start()?;
    // SAFETY: the returned array is owned by us: each entry is taken once and
    // the array itself is freed with CoTaskMemFree, as documented.
    unsafe {
        let mut a = None;
        MFCreateAttributes(&mut a, 1)?;
        let a = a.ok_or_else(|| Error::from(E_FAIL))?;
        a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
        let (mut list, mut n) = (std::ptr::null_mut(), 0);
        MFEnumDeviceSources(&a, &mut list, &mut n)?;
        let mut out = vec![];
        if !list.is_null() {
            for d in std::slice::from_raw_parts_mut(list, n as usize).iter_mut().filter_map(|d| d.take()) {
                let (mut s, mut l) = (PWSTR::null(), 0);
                let name = match d.GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut s, &mut l) {
                    Ok(()) => {
                        let t = s.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(s.0.cast()));
                        t
                    }
                    Err(_) => "Camera".into(),
                };
                out.push((name, d));
            }
            CoTaskMemFree(Some(list.cast()));
        }
        Ok(out)
    }
}

fn native(reader: &IMFSourceReader) -> Vec<(IMFMediaType, (u32, u32, f32))> {
    let mut v = vec![];
    // SAFETY: the reader is valid; the loop ends at the first missing index.
    unsafe {
        for i in 0..400 {
            let Ok(t) = reader.GetNativeMediaType(VIDEO, i) else { break };
            // Compressed video modes buffer several frames, which feels like lag.
            if t.GetGUID(&MF_MT_SUBTYPE).is_ok_and(|g| [MFVideoFormat_H264, MFVideoFormat_HEVC].contains(&g)) {
                continue;
            }
            let (Ok(s), Ok(r)) = (t.GetUINT64(&MF_MT_FRAME_SIZE), t.GetUINT64(&MF_MT_FRAME_RATE)) else { continue };
            let fps = (r >> 32) as f32 / ((r & 0xffff_ffff) as f32).max(1.0);
            v.push((t, ((s >> 32) as u32, s as u32, fps)));
        }
    }
    v
}

fn open(d: &IMFActivate) -> Result<(IMFSourceReader, IMFMediaSource)> {
    // SAFETY: standard Media Foundation set-up with live interfaces.
    unsafe {
        let source: IMFMediaSource = d.ActivateObject()?;
        let mut a = None;
        MFCreateAttributes(&mut a, 2)?;
        let a = a.ok_or_else(|| Error::from(E_FAIL))?;
        a.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
        a.SetUINT32(&MF_LOW_LATENCY, 1)?;
        match MFCreateSourceReaderFromMediaSource(&source, &a) {
            Ok(r) => Ok((r, source)),
            Err(e) => {
                let _ = source.Shutdown();
                Err(e)
            }
        }
    }
}

/// Higher is better. Frame rate matters most, then a height near 720.
fn score((w, h, fps): (u32, u32, f32)) -> f32 {
    if h < 360 || w > 1920 {
        return -1000.0 + h as f32;
    }
    fps.min(60.0) * 10.0 - (h as f32 - 720.0).abs() / if h > 720 { 4.0 } else { 8.0 }
}

pub fn list_cameras() -> Result<Vec<CameraInfo>> {
    Ok(devices()?
        .into_iter()
        .map(|(name, d)| {
            let modes = open(&d).map(|(r, s)| {
                let mut m: Vec<_> = native(&r).into_iter().map(|t| t.1).collect();
                m.dedup();
                drop(r);
                // SAFETY: nothing uses the source after this.
                let _ = unsafe { s.Shutdown() };
                m
            });
            CameraInfo { name, modes: modes.unwrap_or_default() }
        })
        .collect())
}

impl Camera {
    /// Opens the camera called `prefer`, or the best one not listed in `skip`.
    /// `Ok(None)` means nothing is left to try.
    pub fn open(prefer: &str, skip: &[String]) -> Result<Option<Self>> {
        let all = devices()?;
        let names: Vec<String> = all.iter().map(|d| d.0.clone()).collect();
        let Some(pick) = crate::choose_camera(&names, prefer, skip) else { return Ok(None) };
        let Some((name, dev)) = all.into_iter().nth(pick) else { return Ok(None) };
        let (reader, source) = open(&dev)?;
        // SAFETY: standard format negotiation on live interfaces.
        unsafe {
            // Low light: keep the frame rate instead of brightening by exposing longer.
            // Property 19 is KSPROPERTY_CAMERACONTROL_AUTO_EXPOSURE_PRIORITY; many
            // cameras lack it, which is fine.
            if let Ok(c) = source.cast::<IAMCameraControl>() {
                let _ = c.Set(19, 0, CameraControl_Flags_Manual.0);
            }
            let mut modes = native(&reader);
            modes.sort_by(|a, b| score(b.1).total_cmp(&score(a.1)));
            let mut last = Error::from(E_FAIL);
            for (t, (w, h, fps)) in modes.into_iter().take(12) {
                let set = || -> Result<i32> {
                    reader.SetCurrentMediaType(VIDEO, None, &t)?;
                    let o = MFCreateMediaType()?;
                    o.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                    o.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
                    o.SetUINT64(&MF_MT_FRAME_SIZE, ((w as u64) << 32) | h as u64)?;
                    reader.SetCurrentMediaType(VIDEO, None, &o)?;
                    let cur = reader.GetCurrentMediaType(VIDEO)?;
                    Ok(cur.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|s| s as i32).unwrap_or(w as i32 * 4))
                };
                match set() {
                    Ok(stride) => return Ok(Some(Self { reader, source, name, width: w as usize, height: h as usize, fps, stride })),
                    Err(e) => last = e,
                }
            }
            let _ = source.Shutdown();
            Err(last)
        }
    }

    /// Waits for the next frame. `Ok(false)` means nothing usable arrived this time.
    pub fn read(&mut self, out: &mut Frame) -> Result<bool> {
        let (mut flags, mut sample) = (0u32, None);
        // SAFETY: out-pointers are live locals; buffers are unlocked on every path.
        unsafe {
            self.reader.ReadSample(VIDEO, 0, None, Some(&mut flags), None, Some(&mut sample))?;
            if flags & (MF_SOURCE_READERF_ERROR.0 | MF_SOURCE_READERF_ENDOFSTREAM.0) as u32 != 0 {
                return Err(Error::from(E_FAIL));
            }
            let Some(sample) = sample else { return Ok(false) };
            let row = self.width * 4;
            out.width = self.width;
            out.height = self.height;
            out.data.resize(row * self.height, 0);
            let buf = sample.GetBufferByIndex(0)?;
            // The 2D interface reports the true row order; otherwise use the declared stride.
            if let Ok(b2) = buf.cast::<IMF2DBuffer>() {
                let (mut top, mut pitch) = (std::ptr::null_mut::<u8>(), 0i32);
                b2.Lock2D(&mut top, &mut pitch)?;
                for (y, d) in out.data.chunks_exact_mut(row).enumerate() {
                    std::ptr::copy_nonoverlapping(top.offset(pitch as isize * y as isize), d.as_mut_ptr(), row);
                }
                b2.Unlock2D()?;
                return Ok(true);
            }
            let (mut p, mut len) = (std::ptr::null_mut::<u8>(), 0u32);
            buf.Lock(&mut p, None, Some(&mut len))?;
            let step = self.stride.unsigned_abs() as usize;
            let ok = step >= row && len as usize >= step * (self.height - 1) + row;
            if ok {
                for (y, d) in out.data.chunks_exact_mut(row).enumerate() {
                    let line = if self.stride < 0 { self.height - 1 - y } else { y };
                    std::ptr::copy_nonoverlapping(p.add(line * step), d.as_mut_ptr(), row);
                }
            }
            buf.Unlock()?;
            Ok(ok)
        }
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        // SAFETY: turns the camera light off; the reader is not used afterwards.
        let _ = unsafe { self.source.Shutdown() };
    }
}
