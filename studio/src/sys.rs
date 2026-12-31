//! Windows, adb và ổ đĩa. Không biết gì về giao diện.
use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[cfg(windows)]
#[path = "sys_win.rs"]
mod os;
#[cfg(not(windows))]
#[path = "sys_mac.rs"]
mod os;
pub use os::*;

/// Tên tệp chạy được: Windows thêm .exe; macOS: tinydroid-multi là colidroid
pub fn exe(name: &str) -> String { if cfg!(windows) { format!("{name}.exe") } else if name == "tinydroid-multi" { "colidroid".into() } else { name.into() } }
/// Tên của phần chạy máy ảo trên giao diện: bản macOS gọi là ColiDroid
pub const ENGINE: &str = if cfg!(windows) { "Tinydroid" } else { "ColiDroid" };

// ---- máy ----
/// adb chỉ tự tìm các máy ở cổng 5555..5585
pub const MOST: u32 = 16;
pub fn folder(here: &Path, n: u32) -> PathBuf { here.join(if n == 1 { "storage".into() } else { format!("storage-{n}") }) }
/// Tệp này còn là thư mục của máy n đang chép dở. Nằm ngoài thư mục đó, và luôn bị xóa sau nó
pub fn mark(here: &Path, n: u32) -> PathBuf { here.join(format!("storage-{n}.copying")) }
/// Bỏ bản chép dở của máy n
#[allow(dead_code)] // chỉ bảng dùng
pub fn undo_copy(here: &Path, n: u32) -> io::Result<()> {
    let f = folder(here, n);
    if f.exists() { std::fs::remove_dir_all(f)?; }
    std::fs::remove_file(mark(here, n))
}
/// Số cho máy mới: chưa máy nào dùng, và không có dữ liệu cũ
pub fn free(here: &Path, used: impl Fn(u32) -> bool) -> Option<u32> { (1..=MOST).find(|n| !used(*n) && !folder(here, *n).exists() && !mark(here, *n).exists()) }
/// Những gì thấy được của một máy lúc này. wnd = 0: chưa có cửa sổ. procs: số tiến trình của nó còn sống
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Seen { pub wnd: isize, pub w: u32, pub h: u32, pub pid: u32, pub procs: u32 }
pub type Slots = Arc<Mutex<BTreeMap<u32, Slot>>>;

/// Theo dõi các máy ở luồng riêng: giao diện chỉ vẽ lại khi có gì thay đổi
pub fn watch(slots: Slots, changed: impl Fn() + Send + 'static) {
    std::thread::spawn(move || loop {
        let mut new = false;
        for s in slots.lock().unwrap().values_mut() { let was = s.seen; s.look(); new |= was != s.seen; }
        if new { changed(); }
        std::thread::sleep(Duration::from_millis(40));
    });
}

// ---- ổ đĩa ----
pub fn weigh(d: &Path) -> u64 {
    std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| match e.file_type() { Ok(t) if t.is_dir() => weigh(&e.path()), Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()), _ => 0 }).sum()
}
pub fn copy(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = to.join(e.file_name());
        if e.file_type()?.is_dir() { copy(&e.path(), &t)?; } else { std::fs::copy(e.path(), t)?; }
    }
    Ok(())
}

// ---- adb ----
/// Cổng trang web của máy n (macOS)
pub fn web(n: u32) -> u32 { 8079 + n }
pub fn port(n: u32) -> u32 { 5553 + 2 * n }
pub fn serial(n: u32) -> String { format!("emulator-{}", port(n) - 1) }
fn server(wait: Duration) -> io::Result<TcpStream> {
    let to = std::env::var("ANDROID_ADB_SERVER_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(5037u16);
    let s = TcpStream::connect_timeout(&([127, 0, 0, 1], to).into(), Duration::from_secs(1))?;
    s.set_read_timeout(Some(wait))?;
    Ok(s)
}
fn ask(s: &mut TcpStream, q: &str) -> io::Result<()> {
    write!(s, "{:04x}{q}", q.len())?;
    let mut r = [0; 4];
    s.read_exact(&mut r)?;
    if &r == b"OKAY" { return Ok(()); }
    let mut why = String::new();
    let _ = s.read_to_string(&mut why);
    Err(io::Error::other(why.get(4..).unwrap_or("adb không trả lời").to_owned()))
}
/// Một lệnh đang chạy trong máy: đọc kết quả từ đây, đóng lại là lệnh dừng
pub fn open(n: u32, cmd: &str, wait: Duration) -> io::Result<TcpStream> {
    let mut s = server(wait)?;
    ask(&mut s, &format!("host:transport:{}", serial(n)))?;
    ask(&mut s, &format!("exec:{cmd}"))?;
    Ok(s)
}
pub fn shell(n: u32, cmd: &str, secs: u64) -> io::Result<Vec<u8>> { let mut r = vec![]; open(n, cmd, Duration::from_secs(secs))?.read_to_end(&mut r)?; Ok(r) }
/// Máy n đang chạy thì báo cho adb biết, như chính máy làm lúc mở
#[allow(dead_code)] // chỉ droiddesk.exe dùng
pub fn announce(n: u32) -> bool {
    let q = format!("host:emulator:{}", port(n));
    TcpStream::connect_timeout(&([127, 0, 0, 1], port(n) as u16).into(), Duration::from_millis(100)).is_ok() && server(Duration::from_secs(1)).and_then(|mut s| write!(s, "{:04x}{q}", q.len())).is_ok()
}
/// Danh sách của "adb devices"
pub fn devices() -> io::Result<String> {
    let mut s = server(Duration::from_secs(2))?;
    ask(&mut s, "host:devices")?;
    let mut n = [0; 4];
    s.read_exact(&mut n)?;
    let mut r = String::new();
    s.read_to_string(&mut r)?;
    Ok(r)
}

/// Ghi web=always (hoặc bỏ dòng web=) trong data/system/prefs của máy. Chỉ gọi khi máy tắt: lúc chạy, máy giữ tệp này trong bộ nhớ
pub fn web_pref(folder: &Path, on: bool) -> std::io::Result<()> {
    let p = folder.join("data").join("system").join("prefs");
    let old = std::fs::read_to_string(&p).unwrap_or_default();
    let mut v: Vec<&str> = old.lines().filter(|l| !l.starts_with("web=")).collect();
    if on { v.push("web=always"); }
    let new = if v.is_empty() { String::new() } else { v.join("\n") + "\n" };
    if new == old || !p.parent().is_some_and(|d| d.is_dir()) { return Ok(()); }
    std::fs::write(&p, new)
}
