//! Quay màn hình một máy thành mp4: trong máy không có screenrecord, nên lấy liền nhau các ảnh của screencap và để Windows (Media Foundation) mã hóa
#[cfg(not(windows))]
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub static ENOUGH: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
mod imp {
use crate::sys;
use image::{RgbImage, imageops};
use std::io::{self, Read};
use std::path::Path;
use std::sync::{atomic::Ordering::Relaxed, mpsc::sync_channel};
use std::thread;
use std::time::{Duration, Instant};
use windows::{Win32::Media::MediaFoundation::*, core::HSTRING};
use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;

const FPS: u32 = 20;
/// Bộ mã hóa H.264 của Windows không nhận hình lớn hơn
const MOST: f64 = 4096. * 2304.;
use super::ENOUGH;
unsafe extern "system" fn ctrl(_: u32) -> i32 { ENOUGH.store(true, Relaxed); 1 }

/// Một ảnh PNG trong dòng các ảnh liền nhau
fn png(r: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut v = vec![0; 8];
    r.read_exact(&mut v)?;
    if v != b"\x89PNG\r\n\x1a\n" { return Err(io::Error::other("máy không trả ảnh")); }
    loop {
        let at = v.len();
        v.resize(at + 8, 0);
        r.read_exact(&mut v[at..])?;
        let n = u32::from_be_bytes(v[at..at + 4].try_into().unwrap()) as usize;
        if n > 64 << 20 { return Err(io::Error::other("ảnh hỏng")); }
        let end = &v[at + 4..at + 8] == b"IEND";
        v.resize(at + 12 + n, 0);
        r.read_exact(&mut v[at + 8..])?;
        if end { return Ok(v); }
    }
}
/// Ảnh vừa khung w x h, còn thừa thì để đen: máy có thể xoay hay gập khi đang quay. Ra BGRA
fn fit(i: RgbImage, w: u32, h: u32) -> Vec<u8> {
    let (iw, ih) = i.dimensions();
    let i = if iw & !1 == w && ih & !1 == h { i } else {
        let k = (w as f64 / iw as f64).min(h as f64 / ih as f64);
        imageops::thumbnail(&i, ((iw as f64 * k) as u32).clamp(1, w), ((ih as f64 * k) as u32).clamp(1, h))
    };
    let (iw, ih) = i.dimensions();
    let (x, y) = (w.saturating_sub(iw) / 2, h.saturating_sub(ih) / 2);
    let mut o = vec![0; (w * h * 4) as usize];
    for (to, from) in o.chunks_exact_mut(w as usize * 4).skip(y as usize).zip(i.chunks_exact(iw as usize * 3)) {
        for (t, f) in to[x as usize * 4..].chunks_exact_mut(4).zip(from.chunks_exact(3)) { t.copy_from_slice(&[f[2], f[1], f[0], 255]); }
    }
    o
}
struct Out { w: IMFSinkWriter, n: u32 }
impl Out {
    fn new(f: &Path, w: u32, h: u32) -> windows::core::Result<Self> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET)?;
            let out = MFCreateSinkWriterFromURL(&HSTRING::from(f.as_os_str()), None, None)?;
            let kind = |sub| -> windows::core::Result<IMFMediaType> {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, sub)?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, (w as u64) << 32 | h as u64)?;
                t.SetUINT64(&MF_MT_FRAME_RATE, (FPS as u64) << 32 | 1)?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                Ok(t)
            };
            let t = kind(&MFVideoFormat_H264)?;
            t.SetUINT32(&MF_MT_AVG_BITRATE, (w * h * 2).clamp(1_000_000, 12_000_000))?;
            let n = out.AddStream(&t)?;
            let t = kind(&MFVideoFormat_RGB32)?;
            t.SetUINT32(&MF_MT_DEFAULT_STRIDE, w * 4)?; // dương: dòng trên cùng đứng trước
            out.SetInputMediaType(n, &t, None)?;
            out.BeginWriting()?;
            Ok(Out { w: out, n })
        }
    }
    fn put(&self, px: &[u8], at: Duration) -> windows::core::Result<()> {
        unsafe {
            let b = MFCreateMemoryBuffer(px.len() as u32)?;
            let mut p = std::ptr::null_mut();
            b.Lock(&mut p, None, None)?;
            std::ptr::copy_nonoverlapping(px.as_ptr(), p, px.len());
            b.Unlock()?;
            b.SetCurrentLength(px.len() as u32)?;
            let s = MFCreateSample()?;
            s.AddBuffer(&b)?;
            s.SetSampleTime((at.as_nanos() / 100) as i64)?;
            s.SetSampleDuration(10_000_000 / FPS as i64)?;
            self.w.WriteSample(self.n, &s)
        }
    }
}
/// Quay chừng đó giây, hay đến khi bấm Ctrl+C hay máy tắt. Trả về số giây và số hình đã quay
pub fn record(n: u32, secs: u64, f: &Path) -> Result<(f32, u32), String> {
    unsafe { SetConsoleCtrlHandler(Some(ctrl), 1); }
    // screencap không gửi được nữa thì báo lỗi, nên đóng kết nối là vòng này dừng
    let mut s = sys::open(n, "while screencap -p; do :; done", Duration::from_secs(10)).map_err(|e| e.to_string())?;
    // mã hóa không kịp thì bỏ hình, để giờ của mỗi hình vẫn đúng
    let (tx, rx) = sync_channel(2);
    thread::spawn(move || while let Ok(p) = png(&mut s) { if let Err(std::sync::mpsc::TrySendError::Disconnected(_)) = tx.try_send((Instant::now(), p)) { break; } });
    let (mut out, mut at, mut count) = (None, Duration::ZERO, 0);
    let mut begin = None;
    let r = (|| {
        while let Ok((t, p)) = rx.recv() {
            let begin = *begin.get_or_insert(t);
            let now = t - begin;
            let last = now.as_secs() >= secs || ENOUGH.load(Relaxed);
            // (hình cuối giữ cho đủ giờ)
            if last || count == 0 || now >= at + Duration::from_millis(1000 / FPS as u64 - 5) {
                let i = image::load_from_memory(&p).map_err(|e| e.to_string())?.into_rgb8();
                if out.is_none() { let k = (MOST / (i.width() as f64 * i.height() as f64)).sqrt().min(1.); let (w, h) = ((i.width() as f64 * k) as u32 & !1, (i.height() as f64 * k) as u32 & !1); out = Some((Out::new(f, w, h).map_err(|e| e.to_string())?, w, h)); }
                let (o, w, h) = out.as_ref().unwrap();
                o.put(&fit(i, *w, *h), now).map_err(|e| e.to_string())?;
                (at, count) = (now, count + 1);
            }
            if last { break; }
        }
        let Some((o, ..)) = &out else { return Err("máy không trả hình nào".to_owned()) };
        unsafe { o.w.Finalize() }.map_err(|e| e.to_string())
    })();
    drop(out);
    r.map(|()| (at.as_secs_f32(), count))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames() {
        let mut one = vec![];
        RgbImage::from_pixel(4, 2, image::Rgb([1, 2, 3])).write_to(&mut io::Cursor::new(&mut one), image::ImageFormat::Png).unwrap();
        let two = [one.clone(), one.clone(), one[..20].to_vec()].concat();
        let mut r = &two[..];
        assert_eq!(png(&mut r).unwrap(), one);
        assert_eq!(png(&mut r).unwrap(), one);
        assert!(png(&mut r).is_err() && png(&mut &b"error: closed"[..]).is_err());
        let i = image::load_from_memory(&one).unwrap().into_rgb8();
        assert_eq!(fit(i.clone(), 4, 2), [3, 2, 1, 255].repeat(8));
        // máy xoay: thu nhỏ vào giữa, trên dưới đen
        let v = fit(i, 2, 4);
        assert_eq!((&v[..8], &v[8..16], &v[16..]), (&[0; 8][..], &[3, 2, 1, 255, 3, 2, 1, 255][..], &[0; 16][..]));
        assert_eq!(fit(RgbImage::new(5, 3), 4, 2).len(), 32);
    }
}
}
#[cfg(windows)]
pub use imp::record;
/// Chưa quay được trên hệ điều hành này
#[cfg(not(windows))]
pub fn record(_: u32, _: u64, _: &Path) -> Result<(f32, u32), String> { Err("quay video chưa có trên hệ điều hành này".into()) }
