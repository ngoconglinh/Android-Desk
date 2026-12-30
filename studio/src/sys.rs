//! Windows, adb và ổ đĩa. Không biết gì về giao diện.
use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::os::windows::{io::AsRawHandle, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::GetDiskFreeSpaceExW,
    Graphics::Gdi::{BLACK_BRUSH, GetStockObject},
    System::{DataExchange::COPYDATASTRUCT, JobObjects::*, LibraryLoader::GetModuleHandleW, ProcessStatus::*, SystemInformation::*, Threading::*},
    UI::{Input::KeyboardAndMouse::{GetFocus, SetFocus}, WindowsAndMessaging::*},
};

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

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
/// Ô chứa cửa sổ của máy, và job giữ mọi tiến trình của nó: bảng mất đột ngột thì Windows tắt luôn máy
pub struct Slot { pub holder: isize, job: isize, at: Option<[i32; 4]>, pub seen: Seen, last: Instant }
pub type Slots = Arc<Mutex<BTreeMap<u32, Slot>>>;

impl Slot {
    pub fn new(parent: isize) -> io::Result<Slot> {
        unsafe {
            let name = wide("DroidDeskHolder");
            let inst = GetModuleHandleW(std::ptr::null());
            let class = WNDCLASSW { lpfnWndProc: Some(holder), hInstance: inst, lpszClassName: name.as_ptr(), hbrBackground: GetStockObject(BLACK_BRUSH), ..std::mem::zeroed() };
            RegisterClassW(&class); // lần thứ hai thì lớp đã có
            let w = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, 0, 0, 1, 1, parent as HWND, std::ptr::null_mut(), inst, std::ptr::null());
            if w.is_null() { return Err(io::Error::last_os_error()); }
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut limit: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limit.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limit as *const _ as _, size_of_val(&limit) as u32) == 0 { return Err(io::Error::last_os_error()); }
            Ok(Slot { holder: w as isize, job: job as isize, at: None, seen: Seen::default(), last: Instant::now() })
        }
    }
    pub fn run(&self, c: &mut Command) -> io::Result<()> {
        let mut p = c.env("TINYDROID_INTO", self.holder.to_string()).creation_flags(CREATE_NO_WINDOW).spawn()?;
        if unsafe { AssignProcessToJobObject(self.job as HANDLE, p.as_raw_handle() as HANDLE) } == 0 { let e = io::Error::last_os_error(); let _ = p.kill(); return Err(e); }
        Ok(())
    }
    /// Đặt ô vào chỗ này (điểm ảnh trong cửa sổ chung), hay giấu nó
    pub fn place(&mut self, r: Option<[i32; 4]>) {
        if self.at == r { return; }
        self.at = r;
        unsafe {
            let w = self.holder as HWND;
            match r {
                Some([x, y, cx, cy]) => { SetWindowPos(w, HWND_TOP, x, y, cx, cy, SWP_NOACTIVATE | SWP_SHOWWINDOW); }
                None => { ShowWindow(w, SW_HIDE); }
            }
        }
    }
    fn look(&mut self) {
        unsafe {
            let (w, mut now) = (child(self.holder), Seen::default());
            let mut a: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
            QueryInformationJobObject(self.job as HANDLE, JobObjectBasicAccountingInformation, &mut a as *mut _ as _, size_of_val(&a) as u32, std::ptr::null_mut());
            now.procs = a.ActiveProcesses;
            if !w.is_null() {
                let v = GetPropW(w, wide("TinydroidSize").as_ptr()) as usize as u32;
                (now.wnd, now.w, now.h) = (w as isize, v >> 16, v & 0xffff);
                GetWindowThreadProcessId(w, &mut now.pid);
                let (mut a, mut b) = (RECT::default(), RECT::default());
                GetClientRect(self.holder as HWND, &mut a);
                GetClientRect(w, &mut b);
                if (a.right, a.bottom) != (b.right, b.bottom) { SetWindowPos(w, std::ptr::null_mut(), 0, 0, a.right, a.bottom, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); }
                self.last = Instant::now();
            } else if self.seen.wnd != 0 && now.procs > 0 && self.last.elapsed() < Duration::from_secs(1) {
                now = Seen { procs: now.procs, ..self.seen }; // khi máy đổi app có lúc không có cửa sổ nào
            }
            self.seen = now;
        }
    }
}
impl Drop for Slot { fn drop(&mut self) { unsafe { CloseHandle(self.job as HANDLE); DestroyWindow(self.holder as HWND); } } }

/// Cửa sổ của máy trong ô này. Khi đổi app có một lúc hai cái: cái mới hiện ra ở trên cùng
fn child(holder: isize) -> HWND {
    unsafe {
        let (name, mut w) = (wide("Tinydroid"), std::ptr::null_mut());
        loop {
            w = FindWindowExW(holder as HWND, w, name.as_ptr(), std::ptr::null());
            if w.is_null() || GetWindowLongW(w, GWL_STYLE) as u32 & WS_VISIBLE != 0 { return w; }
        }
    }
}
/// Ai bấm vào máy thì máy đó nhận bàn phím; máy không tự lấy được từ cửa sổ của chương trình khác
unsafe extern "system" fn holder(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    if m == WM_PARENTNOTIFY && matches!(a as u32 & 0xffff, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        let c = child(w as isize);
        if !c.is_null() { unsafe { SetFocus(c); } }
    }
    unsafe { DefWindowProcW(w, m, a, b) }
}
/// Theo dõi các máy ở luồng riêng: giao diện chỉ vẽ lại khi có gì thay đổi
pub fn watch(slots: Slots, changed: impl Fn() + Send + 'static) {
    std::thread::spawn(move || loop {
        let mut new = false;
        for s in slots.lock().unwrap().values_mut() { let was = s.seen; s.look(); new |= was != s.seen; }
        if new { changed(); }
        std::thread::sleep(Duration::from_millis(40));
    });
}
pub fn focus(w: isize) { unsafe { if GetFocus() != w as HWND { SetFocus(w as HWND); } } }
pub fn tell(w: isize, m: u32, a: usize) { if w != 0 { unsafe { PostMessageW(w as HWND, m, a, 0); } } }

/// false: bảng đang mở rồi, và nó vừa được đưa lên trước
pub fn only_one(title: &str) -> bool {
    unsafe {
        CreateMutexW(std::ptr::null(), 0, wide("DroidDeskStudio").as_ptr()); // giữ đến hết chương trình
        if GetLastError() != ERROR_ALREADY_EXISTS { return true; }
        let w = FindWindowW(wide("Window Class").as_ptr(), wide(title).as_ptr());
        if !w.is_null() { if IsIconic(w) != 0 { ShowWindow(w, SW_RESTORE); } SetForegroundWindow(w); }
        false
    }
}

// ---- droiddesk.exe ----
const CLI: &str = "DroidDeskCli";
static ASKED: std::sync::OnceLock<Box<dyn Fn(&[u8]) -> i32 + Send + Sync>> = std::sync::OnceLock::new();
unsafe extern "system" fn asked(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    if m == WM_COPYDATA {
        let d = unsafe { &*(b as *const COPYDATASTRUCT) };
        if let (Some(f), false) = (ASKED.get(), d.lpData.is_null()) { return f(unsafe { std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize) }) as LRESULT; }
        return 0;
    }
    unsafe { DefWindowProcW(w, m, a, b) }
}
/// Nghe lệnh từ droiddesk.exe, qua một cửa sổ ẩn mang tên thư mục này. Trả lời 0: đã nhận; khác 0: lần trước hỏng vì lỗi Windows này
pub fn listen(here: &Path, f: impl Fn(&[u8]) -> i32 + Send + Sync + 'static) {
    let _ = ASKED.set(Box::new(f));
    unsafe {
        let name = wide(CLI);
        let inst = GetModuleHandleW(std::ptr::null());
        let class = WNDCLASSW { lpfnWndProc: Some(asked), hInstance: inst, lpszClassName: name.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&class);
        CreateWindowExW(0, name.as_ptr(), wide(&here.to_string_lossy().to_lowercase()).as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), inst, std::ptr::null());
    }
}
#[allow(dead_code)] // chỉ droiddesk.exe dùng
/// Nhắn cho bảng của thư mục này (xem Told trong main.rs), nhận về lời đáp. None: bảng chưa mở
pub fn ask_panel(here: &Path, what: &str) -> Option<i32> {
    unsafe {
        let w = FindWindowExW(HWND_MESSAGE, std::ptr::null_mut(), wide(CLI).as_ptr(), wide(&here.to_string_lossy().to_lowercase()).as_ptr());
        let d = COPYDATASTRUCT { dwData: 0, cbData: what.len() as u32, lpData: what.as_ptr() as _ };
        if w.is_null() { return None; }
        let mut r = 0;
        SendMessageTimeoutW(w, WM_COPYDATA, 0, &d as *const _ as LPARAM, SMTO_ABORTIFHUNG, 3000, &mut r);
        Some(r as i32)
    }
}

/// Mỗi lúc chỉ một droiddesk.exe đặt tên máy: hai AI đặt cùng tên thì một bên được báo là trùng. Giữ đến hết chương trình
#[allow(dead_code)] // chỉ droiddesk.exe dùng
pub fn alone() { unsafe { WaitForSingleObject(CreateMutexW(std::ptr::null(), 0, wide("DroidDeskCreate").as_ptr()), INFINITE); } }

// ---- tài nguyên ----
pub fn ram_of(pid: u32) -> u64 {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() { return 0; }
        let mut m: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        let ok = K32GetProcessMemoryInfo(h, &mut m as *mut _ as _, size_of_val(&m) as u32);
        CloseHandle(h);
        if ok != 0 { m.PrivateUsage as u64 } else { 0 }
    }
}
/// (đang dùng, tất cả)
pub fn ram() -> (u64, u64) { unsafe { let mut m: MEMORYSTATUSEX = std::mem::zeroed(); m.dwLength = size_of_val(&m) as u32; GlobalMemoryStatusEx(&mut m); (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys) } }
/// (rảnh, tất cả)
pub fn ticks() -> (u64, u64) {
    unsafe {
        let mut t: [FILETIME; 3] = std::mem::zeroed();
        let [a, b, c] = &mut t;
        GetSystemTimes(a, b, c);
        let [idle, kernel, user] = t.map(|f| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64);
        (idle, kernel + user) // kernel đã gồm lúc rảnh
    }
}
pub fn stamp() -> String { unsafe { let mut t = SYSTEMTIME::default(); GetLocalTime(&mut t); format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond) } }

// ---- ổ đĩa ----
pub fn weigh(d: &Path) -> u64 {
    std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| match e.file_type() { Ok(t) if t.is_dir() => weigh(&e.path()), Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()), _ => 0 }).sum()
}
/// Ổ đĩa của thư mục này chứa thêm được chừng đó byte mà vẫn dư 1 GB: các máy đang chạy cũng cần ghi
#[allow(dead_code)] // chỉ bảng dùng
pub fn fits(d: &Path, bytes: u64) -> io::Result<()> {
    let mut free = 0;
    if unsafe { GetDiskFreeSpaceExW(wide(&d.to_string_lossy()).as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) } == 0 { return Err(io::Error::last_os_error()); }
    if free < bytes.saturating_add(1 << 30) { return Err(io::Error::from_raw_os_error(ERROR_DISK_FULL as i32)); }
    Ok(())
}
pub fn why(e: &io::Error) -> String {
    match e.raw_os_error().map(|c| c as u32) { Some(ERROR_DISK_FULL | ERROR_HANDLE_DISK_FULL) => "ổ đĩa không đủ chỗ, cần bằng dung lượng máy gốc và còn dư 1 GB".into(), _ => e.to_string() }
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
pub fn adb(exe: &str, a: &[&std::ffi::OsStr]) -> io::Result<Output> { Command::new(exe).args(a).creation_flags(CREATE_NO_WINDOW).output() }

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
