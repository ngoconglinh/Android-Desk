//! Phần macOS (và Unix khác) của sys: Tinydroid không có cửa sổ riêng, mỗi máy là một tiến trình phục vụ trang web; lệnh từ droiddesk qua socket.
use super::Seen;
use std::fs::File;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::process::{Child, Command, Output};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

fn text(cmd: &str, a: &[&str]) -> String { Command::new(cmd).args(a).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default() }

/// Các tiến trình của một máy. web: cổng trang của nó, mở được là máy đã lên (wnd = 1)
pub struct Slot { kids: Vec<Child>, web: u16, pub seen: Seen }
impl Slot {
    pub fn new(web: isize) -> io::Result<Slot> { Ok(Slot { kids: vec![], web: web as u16, seen: Seen::default() }) }
    pub fn run(&mut self, c: &mut Command) -> io::Result<()> { self.kids.push(c.spawn()?); Ok(()) }
    pub fn place(&mut self, _: Option<[i32; 4]>) {}
    /// Bảo máy tắt đàng hoàng (SIGTERM)
    pub fn stop(&self) { for k in &self.kids { let _ = Command::new("kill").arg(k.id().to_string()).status(); } }
    pub(super) fn look(&mut self) {
        self.kids.retain_mut(|k| k.try_wait().is_ok_and(|s| s.is_none()));
        let mut now = Seen { procs: self.kids.len() as u32, pid: self.kids.first().map_or(0, Child::id), ..Seen::default() };
        if now.procs > 0 && (self.seen.wnd != 0 || TcpStream::connect_timeout(&([127, 0, 0, 1], self.web).into(), Duration::from_millis(50)).is_ok()) { now.wnd = 1; }
        self.seen = now;
    }
}
impl Drop for Slot { fn drop(&mut self) { for k in &mut self.kids { let _ = k.kill(); } } }

pub fn focus(_: isize) {}

/// Nối vào trang web của máy (web socket) chỉ để gửi chạm, phím, cuộn; hình vẫn lấy qua adb.
/// Máy không nhận ack nên chỉ gửi tối đa một khung hình rồi thôi.
pub fn pad(web: u32) -> io::Result<TcpStream> {
    let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], web as u16).into(), Duration::from_millis(300))?;
    s.set_nodelay(true)?;
    s.set_read_timeout(Some(Duration::from_millis(800)))?;
    s.set_write_timeout(Some(Duration::from_millis(300)))?;
    write!(s, "GET /ws HTTP/1.1\r\nHost: 127.0.0.1:{web}\r\nOrigin: http://127.0.0.1:{web}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n")?;
    let mut head = vec![];
    let mut b = [0u8];
    while !head.ends_with(b"\r\n\r\n") { if s.read(&mut b)? == 0 || head.len() > 4096 { return Err(io::ErrorKind::UnexpectedEof.into()); } head.push(b[0]); }
    if !head.starts_with(b"HTTP/1.1 101") { return Err(io::Error::other("máy không nhận")); }
    // đọc bỏ những gì máy gửi, để nó không đầy
    let mut r = s.try_clone()?;
    r.set_read_timeout(None)?;
    std::thread::spawn(move || { let mut b = [0u8; 4096]; while r.read(&mut b).is_ok_and(|n| n > 0) {} });
    Ok(s)
}
/// Một tin chữ, che bằng khóa như web socket đòi
pub fn pad_send(s: &mut TcpStream, msg: &str) -> io::Result<()> {
    let m = msg.as_bytes();
    let mut f = vec![0x81];
    if m.len() < 126 { f.push(0x80 | m.len() as u8); } else { f.push(0x80 | 126); f.extend((m.len().min(65535) as u16).to_be_bytes()); }
    let k = [0x5a, 0xa5, 0x3c, 0xc3];
    f.extend(k);
    f.extend(m.iter().take(65535).enumerate().map(|(i, x)| x ^ k[i % 4]));
    s.write_all(&f)
}

/// Giữ khóa đến hết chương trình. false: có bản khác đang giữ
fn lock(name: &str, wait: bool) -> bool {
    let Ok(f) = File::create(std::env::temp_dir().join(name)) else { return true };
    let ok = if wait { f.lock().is_ok() } else { f.try_lock().is_ok() };
    std::mem::forget(f);
    ok
}
pub fn only_one(_: &str) -> bool { lock("droiddesk-studio.lock", false) }

// ---- droiddesk ----
static ASKED: OnceLock<Box<dyn Fn(&[u8]) -> i32 + Send + Sync>> = OnceLock::new();
/// Nghe lệnh từ droiddesk, qua socket panel.sock trong thư mục này. Trả lời 0: đã nhận
pub fn listen(here: &Path, f: impl Fn(&[u8]) -> i32 + Send + Sync + 'static) {
    let _ = ASKED.set(Box::new(f));
    let p = here.join("panel.sock");
    let _ = std::fs::remove_file(&p);
    let Ok(l) = UnixListener::bind(&p) else { return };
    std::thread::spawn(move || for mut s in l.incoming().flatten() {
        let mut b = vec![];
        if s.read_to_end(&mut b).is_ok() { let r = ASKED.get().map_or(0, |f| f(&b)); let _ = write!(s, "{r}"); }
    });
}
#[allow(dead_code)] // chỉ droiddesk dùng
/// Nhắn cho bảng của thư mục này, nhận về lời đáp. None: bảng chưa mở
pub fn ask_panel(here: &Path, what: &str) -> Option<i32> {
    let mut s = UnixStream::connect(here.join("panel.sock")).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    s.write_all(what.as_bytes()).ok()?;
    s.shutdown(std::net::Shutdown::Write).ok()?;
    let mut r = String::new();
    s.read_to_string(&mut r).ok()?;
    Some(r.trim().parse().unwrap_or(0))
}
#[allow(dead_code)] // chỉ droiddesk dùng
pub fn alone() { lock("droiddesk-create.lock", true); }

// ---- tài nguyên ----
pub fn ram_of(pid: u32) -> u64 { text("ps", &["-o", "rss=", "-p", &pid.to_string()]).trim().parse::<u64>().unwrap_or(0) << 10 }
/// (đang dùng, tất cả)
pub fn ram() -> (u64, u64) {
    let total: u64 = text("sysctl", &["-n", "hw.memsize"]).trim().parse().unwrap_or(0);
    let v = text("vm_stat", &[]);
    let pages = |k: &str| v.lines().find(|l| l.starts_with(k)).and_then(|l| l.split(':').nth(1)).and_then(|x| x.trim().trim_end_matches('.').parse::<u64>().ok()).unwrap_or(0);
    let page = v.split("page size of ").nth(1).and_then(|x| x.split_whitespace().next()).and_then(|x| x.parse::<u64>().ok()).unwrap_or(4096);
    let free = (pages("Pages free") + pages("Pages inactive") + pages("Pages speculative")) * page;
    (total.saturating_sub(free), total)
}
/// (rảnh, tất cả)
// ponytail: macOS không có bộ đếm tick dễ lấy; cộng dồn mỗi lần đo phần trăm của top, đủ cho đồng hồ CPU 2 giây một lần
pub fn ticks() -> (u64, u64) {
    static T: Mutex<(u64, u64)> = Mutex::new((0, 0));
    let idle = text("top", &["-l", "1", "-n", "0"]).lines().find(|l| l.starts_with("CPU usage")).and_then(|l| l.split(',').find(|x| x.contains("idle"))).and_then(|x| x.split('%').next()?.trim().parse::<f64>().ok()).unwrap_or(100.0);
    let mut t = T.lock().unwrap();
    *t = (t.0 + (idle * 10.0) as u64, t.1 + 1000);
    *t
}
pub fn stamp() -> String { text("date", &["+%Y%m%d-%H%M%S"]).trim().to_owned() }

// ---- ổ đĩa ----
const ENOSPC: i32 = 28;
/// Ổ đĩa của thư mục này chứa thêm được chừng đó byte mà vẫn dư 1 GB: các máy đang chạy cũng cần ghi
#[allow(dead_code)] // chỉ bảng dùng
pub fn fits(d: &Path, bytes: u64) -> io::Result<()> {
    let free = text("df", &["-Pk", &d.to_string_lossy()]).lines().nth(1).and_then(|l| l.split_whitespace().nth(3)?.parse::<u64>().ok()).ok_or_else(|| io::Error::other("df không trả lời"))? << 10;
    if free < bytes.saturating_add(1 << 30) { return Err(io::Error::from_raw_os_error(ENOSPC)); }
    Ok(())
}
pub fn why(e: &io::Error) -> String {
    match e.raw_os_error() { Some(ENOSPC) => "ổ đĩa không đủ chỗ, cần bằng dung lượng máy gốc và còn dư 1 GB".into(), _ => e.to_string() }
}
pub fn adb(exe: &str, a: &[&std::ffi::OsStr]) -> io::Result<Output> { Command::new(exe).args(a).output() }
