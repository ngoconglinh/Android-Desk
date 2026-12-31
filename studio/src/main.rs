//! DroidDesk Studio: bảng điều khiển nhiều máy Tinydroid. Máy nằm trong devices.json; mỗi máy có thư mục dữ liệu riêng (storage, storage-2, ...).
#![cfg_attr(windows, windows_subsystem = "windows")]
mod log;
mod pack;
mod sys;
mod ui;

use eframe::egui::{self, Context, ViewportCommand};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::{Arc, Mutex, mpsc::{Receiver, Sender, channel}};
use std::time::{Duration, Instant};
use std::{fs, io, thread};
use sys::{MOST, Seen};

const TITLE: &str = "DroidDesk Studio";
/// Bản Tinydroid này nhận lệnh từ bảng qua tin này: 0 đổi mạng, còn lại là mã phím Android
#[cfg(windows)]
const TOLD: u32 = 0x8010;
#[cfg(windows)]
const CLOSE: u32 = 0x10;
const ERROR_GEN_FAILURE: i32 = 31;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
struct Dev { name: String, w: u32, h: u32, dpi: u32, #[serde(default)] web: bool }
/// Lệnh từ droiddesk.exe. Nó nhắc lại đến khi thấy kết quả trong devices.json, nên làm lần thứ hai phải vô hại
#[derive(Deserialize)]
enum Told {
    Start(u32), Stop(u32), Create(Dev), Delete(u32, String),
    /// tên bây giờ, và máy sau khi sửa
    Edit(u32, String, Dev),
    /// tên của bản sao
    Copy(u32, String),
}
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Conf { devices: BTreeMap<u32, Dev>, adb: String, shots: PathBuf, autostart: bool, share: f32, hide: bool, dark: bool,
    /// exe của bảng, để droiddesk.exe mở được nó: nó có thể nằm ở thư mục khác
    panel: PathBuf }
impl Default for Conf {
    fn default() -> Self {
        let dev = |name: &str, w, h, dpi| Dev { name: name.into(), w, h, dpi, web: false };
        Conf { devices: [(1, dev("Phone_720", 720, 1280, 320)), (2, dev("Phone_1080", 1080, 2400, 420)), (3, dev("Tablet_1600", 1600, 2560, 320))].into(), adb: "adb".into(), shots: pack::home().join("screenshots"), autostart: false, share: ui::SHARE_OF, hide: false, dark: false, panel: PathBuf::new() }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State { Off, Opening, On, Closing }
#[derive(Clone, Copy, PartialEq)]
enum Page { Devices, Wall, Adb, Settings }
#[derive(Clone, Copy, PartialEq)]
enum Filter { All, On, Off }
/// Ô tạo hay sửa máy. n = None: máy mới
struct Form { n: Option<u32>, d: Dev, fresh: bool }
enum Ask { Form(Form), Delete(u32) }
/// Hộp chọn tệp cần cửa sổ chính, nên mở ở cuối mỗi lượt vẽ
#[derive(Clone, Copy)]
enum Choose { Apk, Adb, Shots }
/// Đo mỗi 2 giây
#[derive(Default)]
struct Vitals { cpu: f32, ram: (u64, u64), each: BTreeMap<u32, u64>, adb: Option<String> }

type Job = Box<dyn FnOnce(&mut Studio) + Send>;

/// Màn hình ngoài khi gập, nếu là máy gập.
// ponytail: chỉ có một mẫu máy gập; thêm mẫu khác thì đưa kích thước này vào Dev
fn cover(d: &Dev) -> Option<(u32, u32)> { ((d.w, d.h) == (1840, 2208)).then_some((1080, 2092)) }

struct Studio {
    here: PathBuf, conf: Conf, ctx: Context, main: isize,
    post: Sender<Job>, jobs: Receiver<Job>,
    slots: sys::Slots, seen: BTreeMap<u32, Seen>,
    /// máy đang mở, máy sẽ mở lại khi tắt xong, máy đang chép hay xóa
    opened: BTreeMap<u32, Instant>, after: BTreeSet<u32>, busy: BTreeSet<u32>,
    /// các bản sao droiddesk.exe xin mà chép hỏng: tên và lỗi Windows
    failed: Arc<Mutex<BTreeMap<String, i32>>>,
    disk: BTreeMap<u32, u64>, vitals: Vitals, log: log::Log,
    chosen: u32, page: Page, logs: bool, filter: Filter, find: String,
    ask: Option<Ask>, choose: Option<Choose>, adb_e: String, shots_e: String,
    fps: String,
    /// Góc mở của máy gập đang chọn (chưa hỏi được: None), và đang có lệnh gập chưa xong
    hinge: Option<u32>, folding: bool,
    toast: (String, Instant), hint: &'static str, closing: Option<Instant>,
    /// bản mới trên GitHub (tên bản, địa chỉ tải) và đang tải bản đó
    news: Option<(String, String)>, updating: bool,
    /// Tường máy: hình màn hình mới nhất của từng máy đang chạy (lấy qua adb) và máy nào đang có lệnh lấy chưa xong
    /// (hình, lúc lấy, cỡ thật của màn hình); trên Windows tường dùng thẳng cửa sổ của máy nên chỉ cần chỗ đặt cửa sổ
    wall: BTreeMap<u32, (Option<egui::TextureHandle>, Instant, [usize; 2])>, walling: BTreeSet<u32>, wall_at: BTreeMap<u32, egui::Rect>,
    /// macOS: hình màn hình lấy qua adb (máy nào), và đang có lệnh lấy chưa xong
    #[cfg(not(windows))]
    view: Option<(u32, egui::TextureHandle)>,
    /// nối vào trang web của máy để gửi chạm và phím, và đang giữ chuột
    #[cfg(not(windows))]
    pad: Option<(u32, std::net::TcpStream)>,
    #[cfg(not(windows))]
    pressed: Option<u32>,
    #[cfg(not(windows))]
    grabbing: bool,
}

impl Studio {
    fn new(ctx: Context, main: isize, here: PathBuf, conf: Conf) -> Self {
        let (post, jobs) = channel::<Job>();
        let slots = sys::Slots::default();
        let c = ctx.clone();
        sys::watch(slots.clone(), move || c.request_repaint());
        let (c, p, all) = (ctx.clone(), post.clone(), slots.clone());
        thread::spawn(move || {
            let mut was = sys::ticks();
            loop {
                thread::sleep(Duration::from_secs(2));
                let now = sys::ticks();
                let (idle, total) = (now.0 - was.0, now.1 - was.1);
                was = now;
                let pids: Vec<_> = all.lock().unwrap().iter().filter(|s| s.1.seen.pid != 0).map(|(n, s)| (*n, s.seen.pid)).collect();
                let v = Vitals { cpu: 1.0 - idle as f32 / total.max(1) as f32, ram: sys::ram(), each: pids.into_iter().map(|(n, p)| (n, sys::ram_of(p))).collect(), adb: sys::devices().ok() };
                if p.send(Box::new(move |s| s.vitals = v)).is_err() { return; }
                c.request_repaint();
            }
        });
        let mut s = Studio {
            chosen: conf.devices.keys().next().copied().unwrap_or(0), adb_e: conf.adb.clone(), shots_e: conf.shots.display().to_string(),
            log: log::Log::new(ctx.clone()), here, conf, ctx, main, post, jobs, slots, seen: BTreeMap::new(), opened: BTreeMap::new(), after: BTreeSet::new(), busy: BTreeSet::new(), failed: Default::default(), disk: BTreeMap::new(), vitals: Vitals::default(),
            wall: BTreeMap::new(), walling: BTreeSet::new(), wall_at: BTreeMap::new(), page: Page::Devices, logs: false, filter: Filter::All, find: String::new(), ask: None, choose: None, fps: String::new(), hinge: None, folding: false, toast: (String::new(), Instant::now()), hint: "", closing: None, news: None, updating: false,
            #[cfg(not(windows))] view: None, #[cfg(not(windows))] pad: None, #[cfg(not(windows))] pressed: None, #[cfg(not(windows))] grabbing: false,
        };
        s.weigh(s.conf.devices.keys().copied().collect());
        // lần trước bảng đóng khi đang nhân bản. Máy đã có trong danh sách thì chép xong rồi, chỉ còn sót dấu
        let (left, done): (Vec<u32>, Vec<u32>) = (1..=MOST).filter(|n| sys::mark(&s.here, *n).exists()).partition(|n| !s.conf.devices.contains_key(n));
        for n in done { let _ = fs::remove_file(sys::mark(&s.here, n)); }
        let h = s.here.clone();
        if !left.is_empty() { s.bg(move || left.into_iter().filter_map(|n| sys::undo_copy(&h, n).err()).next(), |s, e| if let Some(e) = e { s.tell(format!("Không dọn được bản chép dở: {e}")) }); }
        let (c, p, failed) = (s.ctx.clone(), s.post.clone(), s.failed.clone());
        sys::listen(&s.here, move |x| {
            let Ok(t) = serde_json::from_slice(x) else { return 0 };
            if let Told::Copy(_, name) = &t { if let Some(e) = failed.lock().unwrap().remove(name) { return e; } }
            let _ = p.send(Box::new(move |s| s.told(t)));
            c.request_repaint();
            0
        });
        s.save(); // droiddesk.exe đọc tệp này
        s.adb_again();
        if s.conf.autostart { s.start_all(); }
        s.check_update(false);
        s
    }
    /// Làm ở luồng khác, rồi đưa kết quả về giao diện
    fn bg<T: Send + 'static>(&self, work: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(&mut Studio, T) + Send + 'static) {
        let (p, c) = (self.post.clone(), self.ctx.clone());
        thread::spawn(move || { let r = work(); let _ = p.send(Box::new(move |s| then(s, r))); c.request_repaint(); });
    }
    fn tell(&mut self, x: impl Into<String>) { self.toast = (x.into(), Instant::now()); self.ctx.request_repaint_after(Duration::from_secs(7)); }
    fn save(&mut self) { if let Err(e) = self.try_save() { self.tell(format!("Không ghi được devices.json: {e}")); } }
    fn try_save(&self) -> io::Result<()> {
        let f = self.here.join("devices.json");
        serde_json::to_string_pretty(&self.conf).map_err(io::Error::from).and_then(|x| fs::write(f.with_extension("json.new"), x)).and_then(|_| fs::rename(f.with_extension("json.new"), f))
    }
    fn folder(&self, n: u32) -> PathBuf { sys::folder(&self.here, n) }
    fn name(&self, n: u32) -> &str { self.conf.devices.get(&n).map_or("", |d| &d.name) }
    fn seen(&self, n: u32) -> Seen { self.seen.get(&n).copied().unwrap_or_default() }
    fn state(&self, n: u32) -> State {
        let s = self.seen(n);
        if self.opened.contains_key(&n) { State::Opening } else if s.wnd != 0 { State::On } else if s.procs > 0 { State::Closing } else { State::Off }
    }
    fn free(&self) -> Option<u32> { sys::free(&self.here, |n| self.conf.devices.contains_key(&n)) }
    fn weigh(&self, ns: Vec<u32>) {
        let l: Vec<_> = ns.into_iter().map(|n| (n, self.folder(n))).collect();
        self.bg(move || l.into_iter().map(|(n, f)| (n, sys::weigh(&f))).collect::<Vec<_>>(), |s, r| s.disk.extend(r));
    }

    // ---- máy ----
    fn told(&mut self, t: Told) {
        match t {
            Told::Start(n) => self.start(n),
            Told::Stop(n) => self.stop(n),
            Told::Create(d) => if let (Some(n), false) = (self.free(), self.taken(&d.name, 0)) {
                self.conf.devices.insert(n, d);
                if self.conf.devices.len() == 1 { self.pick(n); } // còn lại thì để yên máy người dùng đang xem
                self.save();
            }
            Told::Delete(n, name) => if self.conf.devices.get(&n).is_some_and(|d| d.name == name) { self.delete(n); }
            Told::Edit(n, name, d) => if self.idle(n) && !self.taken(&d.name, n) && self.conf.devices.get(&n).is_some_and(|x| x.name == name && *x != d) { self.conf.devices.insert(n, d); self.save(); }
            Told::Copy(n, name) => if self.idle(n) && !self.taken(&name, 0) && self.conf.devices.contains_key(&n) { self.duplicate(n, Some(name)); }
        }
    }
    fn idle(&self, n: u32) -> bool { self.state(n) == State::Off && !self.busy.contains(&n) }
    /// Có máy nào khác máy này đã mang tên đó
    fn taken(&self, name: &str, but: u32) -> bool { self.conf.devices.iter().any(|(n, d)| *n != but && d.name.to_lowercase() == name.to_lowercase()) }
    fn start(&mut self, n: u32) {
        if self.state(n) != State::Off || self.busy.contains(&n) || self.closing.is_some() { return; }
        let Some(d) = self.conf.devices.get(&n).cloned() else { return };
        if let Err(e) = sys::web_pref(&self.folder(n), d.web) { self.tell(format!("Không ghi được web=always: {e}")); }
        let mut c = Command::new(&self.conf.panel);
        c.env(ENGINE, "1");
        let shared = self.here.join("shared");
        c.current_dir(&self.here).arg("--data").arg(self.folder(n)).args(["--adb", &sys::port(n).to_string(), "--size", &format!("{}x{}", d.w, d.h), "--dpi", &d.dpi.to_string(), "--no-stats", "--name", &d.name, "--share"]).arg(&shared);
        if let Some((w, h)) = cover(&d) { c.args(["--fold", &format!("{w}x{h}")]); }
        #[cfg(not(windows))]
        c.args(["--serve", &sys::web(n).to_string(), "--net"]);
        let r = fs::create_dir_all(&shared).and_then(|()| -> io::Result<()> {
            let mut slots = self.slots.lock().unwrap();
            // macOS: Slot::new nhận cổng trang web của máy thay cho cửa sổ chính
            if let std::collections::btree_map::Entry::Vacant(e) = slots.entry(n) { e.insert(sys::Slot::new(if cfg!(windows) { self.main } else { sys::web(n) as isize })?); }
            slots.get_mut(&n).unwrap().run(&mut c)
        });
        match r { Ok(()) => { self.opened.insert(n, Instant::now()); } Err(e) => self.tell(format!("{} không mở được: {e}", self.name(n))) }
    }
    fn stop(&mut self, n: u32) {
        match self.state(n) {
            #[cfg(windows)]
            State::On => sys::tell(self.seen(n).wnd, CLOSE, 0),
            #[cfg(not(windows))]
            State::On => if let Some(s) = self.slots.lock().unwrap().get(&n) { s.stop() },
            State::Opening => { self.opened.remove(&n); self.seen.remove(&n); self.slots.lock().unwrap().remove(&n); } // chưa có cửa sổ để bảo tắt
            _ => {}
        }
    }
    fn start_all(&mut self) { for n in self.all() { self.start(n); } }
    fn stop_all(&mut self) { for n in self.running() { self.stop(n); } }
    fn restart(&mut self, n: u32) { self.after.insert(n); self.stop(n); }
    fn all(&self) -> Vec<u32> { self.conf.devices.keys().copied().collect() }
    fn running(&self) -> Vec<u32> { self.conf.devices.keys().copied().filter(|n| self.state(*n) == State::On).collect() }
    fn pick(&mut self, n: u32) { if self.chosen != n { self.chosen = n; self.fps.clear(); self.hinge = None; self.ask_fps(n); self.ask_hinge(n); } }
    fn put(&mut self, f: Form) {
        let d = Dev { name: f.d.name.trim().into(), ..f.d };
        let Some(n) = f.n.or_else(|| self.free()) else { return self.tell(format!("Tối đa {MOST} máy")) };
        self.conf.devices.insert(n, d);
        if f.n.is_none() { self.pick(n); }
        self.save();
    }
    /// name: tên droiddesk.exe xin cho bản sao
    fn duplicate(&mut self, n: u32, name: Option<String>) {
        let Some(m) = self.free() else { return self.tell(format!("Tối đa {MOST} máy")) };
        let mut d = self.conf.devices[&n].clone();
        d.name = name.clone().unwrap_or(d.name + "_copy");
        self.busy.insert(n);
        self.tell("Đang chép dữ liệu…");
        let (a, b, here) = (self.folder(n), self.folder(m), self.here.clone());
        let marked = fs::write(sys::mark(&here, m), ""); // ngay bây giờ: giữ chỗ cho số m
        self.bg(move || { let r = marked.and_then(|()| if a.exists() { sys::fits(&here, sys::weigh(&a)).and_then(|()| sys::copy(&a, &b)) } else { Ok(()) }); if r.is_err() { let _ = sys::undo_copy(&here, m); } r }, move |s, r| {
            s.busy.remove(&n);
            let r = r.and_then(|()| {
                s.conf.devices.insert(m, d);
                // không ghi được danh sách thì lần mở sau sẽ không thấy bản sao: coi như chép hỏng
                s.try_save().inspect_err(|_| { s.conf.devices.remove(&m); let h = s.here.clone(); s.bg(move || sys::undo_copy(&h, m), |_, _| ()); })
            });
            match r { Ok(()) => { let _ = fs::remove_file(sys::mark(&s.here, m)); s.weigh(vec![m]); s.tell("Đã nhân bản"); } Err(e) => { if let Some(x) = name { s.failed.lock().unwrap().insert(x, e.raw_os_error().unwrap_or(ERROR_GEN_FAILURE)); } s.tell(format!("Không nhân bản được: {}", sys::why(&e))) } }
        });
    }
    fn delete(&mut self, n: u32) {
        if self.state(n) != State::Off || !self.busy.insert(n) { return; }
        let f = self.folder(n);
        self.bg(move || if f.exists() { fs::remove_dir_all(f) } else { Ok(()) }, move |s, r| {
            s.busy.remove(&n);
            if let Err(e) = r { return s.tell(format!("Không xóa được: {e}")); }
            if matches!(&s.ask, Some(Ask::Delete(m) | Ask::Form(Form { n: Some(m), .. })) if *m == n) { s.ask = None; } // số này có thể sang máy khác
            s.conf.devices.remove(&n); s.disk.remove(&n); s.slots.lock().unwrap().remove(&n); s.seen.remove(&n);
            if s.chosen == n { s.pick(s.conf.devices.keys().next().copied().unwrap_or(0)); }
            s.save();
        });
    }

    // ---- lệnh cho máy đang chọn ----
    #[cfg(windows)]
    fn press(&self, code: usize) { sys::tell(self.seen(self.chosen).wnd, TOLD, code); }
    /// macOS: không có cửa sổ để nhắn, nên gửi phím Android qua adb; 0 (đổi mạng) chưa làm được
    #[cfg(not(windows))]
    fn press(&self, code: usize) {
        let n = self.chosen;
        if code == 0 { return; }
        self.bg(move || sys::shell(n, &format!("input keyevent {code}"), 5), |s, r| if let Err(e) = r { s.tell(format!("Không gửi được phím: {e}")) });
    }
    fn network(&mut self) {
        if cfg!(not(windows)) { return self.tell("Chưa bật/tắt được mạng trên macOS"); }
        let off = fs::read_to_string(self.folder(self.chosen).join("network")).is_ok_and(|x| x.trim() == "0");
        self.press(0);
        self.tell(format!("{}: {} mạng", self.name(self.chosen), if off { "bật" } else { "tắt" }));
    }
    fn turn(&self) { let n = self.chosen; self.bg(move || sys::shell(n, "rotate", 5), |s, r| if let Err(e) = r { s.tell(format!("Không xoay được: {e}")) }); }
    fn ask_fps(&self, n: u32) {
        if self.state(n) == State::On { self.bg(move || sys::shell(n, "fps", 5), move |s, r| if let (Ok(r), true) = (r, n == s.chosen) { s.fps = String::from_utf8_lossy(&r).split_whitespace().next().unwrap_or("").trim_end_matches(':').into() }); }
    }
    fn set_fps(&self, f: &'static str) { let n = self.chosen; self.bg(move || sys::shell(n, &format!("fps {f}"), 5), move |s, _| s.ask_fps(n)); }
    fn ask_hinge(&self, n: u32) {
        if self.state(n) == State::On && self.conf.devices.get(&n).and_then(cover).is_some() { self.bg(move || sys::shell(n, "hinge", 5), move |s, r| if let (Ok(r), true) = (r, n == s.chosen) { s.hinge = String::from_utf8_lossy(&r).trim().parse().ok(); }); }
    }
    /// Đang kéo: mỗi lúc một lệnh, xong thì gửi góc mới nhất
    fn fold(&mut self, deg: u32) {
        self.hinge = Some(deg);
        if std::mem::replace(&mut self.folding, true) { return; }
        let n = self.chosen;
        self.bg(move || sys::shell(n, &format!("hinge {deg}"), 5), move |s, r| {
            s.folding = false;
            match r { Err(e) => { s.tell(format!("Không gập được: {e}")); s.ask_hinge(n); } Ok(_) => if let (Some(d), true) = (s.hinge.filter(|d| *d != deg), n == s.chosen) { s.fold(d) } }
        });
    }
    fn shoot(&self) {
        let name: String = self.name(self.chosen).chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
        let (n, dir) = (self.chosen, self.conf.shots.clone());
        self.bg(move || {
            let p = sys::shell(n, "screencap -p", 20)?;
            if !p.starts_with(b"\x89PNG") { return Err(io::Error::other("máy không trả ảnh")); }
            fs::create_dir_all(&dir)?;
            let f = format!("{name}-{}.png", sys::stamp());
            fs::write(dir.join(&f), p).map(|_| f)
        }, |s, r| s.tell(match r { Ok(f) => format!("Đã lưu {f}"), Err(e) => format!("Không chụp được: {e}") }));
    }
    fn show(&mut self, dir: PathBuf) { if let Err(e) = fs::create_dir_all(&dir).and_then(|_| Command::new(if cfg!(windows) { "explorer" } else { "open" }).arg(&dir).spawn()) { self.tell(format!("Không mở được thư mục: {e}")); } }
    /// macOS: lấy hình màn hình qua adb, xong thì vẽ lại và lấy tiếp
    #[cfg(not(windows))]
    fn grab(&mut self, n: u32) {
        if std::mem::replace(&mut self.grabbing, true) { return; }
        self.bg(move || -> Result<egui::ColorImage, String> {
            let p = sys::shell(n, "screencap -p", 5).map_err(|e| e.to_string())?;
            let i = image::load_from_memory(&p).map_err(|e| e.to_string())?.into_rgba8();
            Ok(egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()))
        }, move |s, r| {
            s.grabbing = false;
            if let Ok(i) = r { match &mut s.view { Some((m, t)) if *m == n => t.set(i, Default::default()), v => *v = Some((n, s.ctx.load_texture("screen", i, Default::default()))) } }
        });
    }
    /// Tường máy: lấy hình của máy n, tối đa hai lần một giây, thu nhỏ cho nhẹ
    #[cfg(not(windows))]
    fn grab_wall(&mut self, n: u32) {
        if self.walling.contains(&n) || self.wall.get(&n).is_some_and(|(_, t, _)| t.elapsed() < Duration::from_millis(500)) { return; }
        self.walling.insert(n);
        self.bg(move || -> Result<(egui::ColorImage, [usize; 2]), String> {
            let p = sys::shell(n, "screencap -p", 5).map_err(|e| e.to_string())?;
            let mut i = image::load_from_memory(&p).map_err(|e| e.to_string())?.into_rgba8();
            let px = [i.width() as usize, i.height() as usize];
            if i.height() > 960 { i = image::imageops::thumbnail(&i, (i.width() as f32 * 960.0 / i.height() as f32) as u32, 960); }
            Ok((egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()), px))
        }, move |s, r| {
            s.walling.remove(&n);
            let (old, was) = s.wall.remove(&n).map_or((None, [0, 0]), |(t, _, px)| (t, px));
            let (t, px) = match (r, old) {
                (Ok((i, px)), Some(mut t)) => { t.set(i, Default::default()); (Some(t), px) }
                (Ok((i, px)), None) => (Some(s.ctx.load_texture(format!("wall{n}"), i, Default::default())), px),
                (Err(_), old) => (old, was),
            };
            s.wall.insert(n, (t, Instant::now(), px));
        });
    }
    fn install(&mut self, n: u32, files: Vec<PathBuf>) {
        let (exe, name) = (self.conf.adb.clone(), self.name(n).to_owned());
        self.tell(format!("{name}: đang cài…"));
        self.bg(move || {
            for f in &files {
                let r = sys::adb(&exe, &["-s".as_ref(), sys::serial(n).as_ref(), "install".as_ref(), "-r".as_ref(), f.as_os_str()]).map_err(|e| e.to_string())?;
                let x = String::from_utf8_lossy(&[r.stdout, r.stderr].concat()).trim().to_owned();
                if !x.contains("Success") { return Err(x.lines().last().unwrap_or("lỗi").to_owned()); }
            }
            Ok(files.len())
        }, move |s, r| s.tell(match r { Ok(k) => format!("{name}: đã cài {k} app"), Err(e) => format!("{name}: {e}") }));
    }
    fn adb_again(&mut self) {
        let exe = self.conf.adb.clone();
        self.tell("Đang nối ADB…");
        self.bg(move || sys::adb(&exe, &["start-server".as_ref()]), |s, r| s.tell(match r { Ok(o) if o.status.success() => "ADB đã sẵn sàng".into(), Ok(_) => "ADB không khởi động được".into(), Err(e) => format!("ADB lỗi: {e}") }));
    }
    /// Hỏi GitHub bản mới nhất (curl có sẵn trên Windows 10+ và macOS)
    fn check_update(&mut self, say: bool) {
        let want = if cfg!(windows) { "DroidDesk-Studio.exe" } else { "DroidDesk-Studio.dmg" };
        self.bg(move || {
            let o = curl(&["-fsS", "-m", "20", "-H", "User-Agent: DroidDesk", "https://api.github.com/repos/ngoconglinh/Android-Desk/releases/latest"]).ok().filter(|o| o.status.success())?;
            let j: serde_json::Value = serde_json::from_slice(&o.stdout).ok()?;
            let tag = j["tag_name"].as_str()?.to_string();
            let url = j["assets"].as_array()?.iter().find(|a| a["name"] == want)?["browser_download_url"].as_str()?.to_string();
            Some((tag, url))
        }, move |s, r| {
            let ver = |t: &str| t.trim_start_matches('v').split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
            s.news = r.clone().filter(|(t, _)| ver(t) > ver(env!("CARGO_PKG_VERSION")));
            if say { s.tell(match (&r, &s.news) { (None, _) => "Không hỏi được GitHub".into(), (_, Some((t, _))) => format!("Có bản mới {t}"), _ => "Đang dùng bản mới nhất".into() }); }
        });
    }
    /// Tải bản mới, rồi một tiến trình riêng chờ bảng này đóng, thay bản cũ và mở lại
    fn update(&mut self) {
        let Some((_, url)) = self.news.clone() else { return };
        self.updating = true;
        self.tell("Đang tải bản mới…");
        let me = std::env::current_exe().unwrap_or_default();
        let dest = self.here.join(if cfg!(windows) { "update.exe" } else { "update.dmg" });
        self.bg(move || -> Result<(), String> {
            let d = dest.display().to_string();
            let o = curl(&["-fL", "-sS", "-m", "900", "-o", &d, &url]).map_err(|e| e.to_string())?;
            if !o.status.success() { return Err(String::from_utf8_lossy(&o.stderr).trim().to_string()); }
            let pid = std::process::id();
            #[cfg(windows)]
            let mut c = { let q = |p: &Path| p.display().to_string().replace('\'', "''"); let mut c = Command::new("powershell"); c.args(["-NoProfile", "-Command", &format!("Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Move-Item -Force '{}' '{}'; Start-Process '{}'", q(&dest), q(&me), q(&me))]).creation_flags(0x0800_0000); c };
            #[cfg(not(windows))]
            let mut c = {
                let app = me.ancestors().nth(3).filter(|a| a.extension().is_some_and(|e| e == "app")).ok_or("không phải bản cài .app")?;
                let mut c = Command::new("sh");
                c.args(["-c", "while kill -0 $1 2>/dev/null; do sleep 0.3; done; m=/tmp/droiddesk_update; rm -rf \"$m\"; mkdir -p \"$m\"; hdiutil attach -nobrowse -quiet -mountpoint \"$m\" \"$2\" && rm -rf \"$3\" && cp -R \"$m/DroidDesk Studio.app\" \"$3\"; hdiutil detach -quiet \"$m\"; xattr -dr com.apple.quarantine \"$3\"; rm -f \"$2\"; open \"$3\"", "sh", &pid.to_string()]).arg(&dest).arg(app);
                c
            };
            c.spawn().map(|_| ()).map_err(|e| e.to_string())
        }, |s, r| match r {
            Ok(()) => { s.tell("Đang cập nhật, DroidDesk sẽ tự mở lại…"); s.ctx.send_viewport_cmd(ViewportCommand::Close); }
            Err(e) => { s.updating = false; s.tell(format!("Không cập nhật được: {e}")); }
        });
    }
    fn setup_cli(&self) {
        let mut c = Command::new(self.here.join(sys::exe("droiddesk")));
        c.arg("setup");
        #[cfg(windows)]
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        self.bg(move || c.output(), |s, r| s.tell(match r { Ok(o) if o.status.success() => "Đã cài CLI. Mở terminal hay phiên AI mới để dùng".into(), Ok(o) => String::from_utf8_lossy(&o.stderr).trim().to_owned(), Err(e) => format!("Không chạy được droiddesk.exe: {e}") }));
    }
    fn dialog(&mut self, what: Choose, frame: &eframe::Frame) {
        let d = rfd::FileDialog::new().set_parent(frame);
        let n = self.chosen;
        match what {
            Choose::Apk => { let d = d.set_title(format!("Cài lên {}", self.name(n))).add_filter("APK", &["apk"]); self.bg(move || d.pick_files(), move |s, r| if let Some(f) = r { s.install(n, f) }) }
            Choose::Adb => { let d = if cfg!(windows) { d.add_filter("adb.exe", &["exe"]) } else { d }; self.bg(move || d.pick_file(), |s, r| if let Some(f) = r { s.adb_e = f.display().to_string(); s.set_adb() }) }
            Choose::Shots => { let d = d.set_directory(&self.conf.shots); self.bg(move || d.pick_folder(), |s, r| if let Some(f) = r { s.shots_e = f.display().to_string(); s.set_shots() }) }
        }
    }
    fn set_adb(&mut self) { if self.adb_e != self.conf.adb { if Path::new(&self.adb_e).is_file() { self.conf.adb = self.adb_e.clone(); self.save(); } else { self.adb_e = self.conf.adb.clone(); self.tell("Đường dẫn không đúng, giữ giá trị cũ"); } } }
    fn set_shots(&mut self) { let p = PathBuf::from(&self.shots_e); if p != self.conf.shots { if p.is_absolute() { self.conf.shots = p; self.save(); } else { self.shots_e = self.conf.shots.display().to_string(); self.tell("Đường dẫn không đúng, giữ giá trị cũ"); } } }
}

impl eframe::App for Studio {
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        while let Ok(f) = self.jobs.try_recv() { f(self); }
        let now: BTreeMap<u32, Seen> = self.slots.lock().unwrap().iter().map(|(n, s)| (*n, s.seen)).collect();
        let was = std::mem::replace(&mut self.seen, now);
        for (n, s) in self.seen.clone() {
            let had = was.get(&n).is_some_and(|x| x.wnd != 0);
            if s.wnd != 0 && !had {
                self.opened.remove(&n);
                self.bg(|| thread::sleep(Duration::from_millis(2500)), move |s, _| { s.ask_fps(n); s.ask_hinge(n); }); // Android trả lời sau cửa sổ một lúc
            }
            if s.wnd == 0 && had { self.weigh(vec![n]); if n == self.chosen { self.fps.clear(); self.hinge = None; } }
            if s.procs == 0 && self.opened.get(&n).is_some_and(|t| t.elapsed() > Duration::from_secs(1)) {
                self.opened.remove(&n);
                let f = self.folder(n);
                self.tell(format!("{} không mở được. Xem {}\\tinydroid.log", self.name(n), f.file_name().unwrap_or_default().display()));
            }
            if self.state(n) == State::Off && self.after.remove(&n) { self.start(n); }
        }
        // Đóng bảng: bảo các máy tắt đàng hoàng trước, tối đa 8 giây
        let busy = self.seen.values().any(|s| s.wnd != 0 || s.procs > 0);
        if ctx.input(|i| i.viewport().close_requested()) && busy && self.closing.is_none_or(|t| t.elapsed() < Duration::from_secs(8)) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if self.closing.is_none() { self.closing = Some(Instant::now()); self.after.clear(); self.tell("Đang tắt các máy…"); self.stop_all(); }
        }
        if let Some(t) = self.closing { if !busy || t.elapsed() > Duration::from_secs(8) { ctx.send_viewport_cmd(ViewportCommand::Close); } }
        if self.closing.is_some() || !self.opened.is_empty() { ctx.request_repaint_after(Duration::from_millis(200)); }
    }
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.draw(ui);
        if let Some(c) = self.choose.take() { self.dialog(c, frame); }
    }
}

fn curl(a: &[&str]) -> io::Result<std::process::Output> {
    let mut c = Command::new("curl");
    c.args(a);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c.output()
}

/// Máy ảo là chính exe này chạy lại với biến này: engine Tinydroid nằm trong exe, không còn tệp riêng.
const ENGINE: &str = "DROIDDESK_ENGINE";

fn main() -> eframe::Result {
    if std::env::var_os(ENGINE).is_some() { tinydroid::start(); return Ok(()); }
    let here = pack::home();
    let say = |x: String| { rfd::MessageDialog::new().set_title(TITLE).set_description(x).show(); };
    if !sys::only_one(TITLE) { return Ok(()); }
    let exe = std::env::current_exe().unwrap_or_default();
    if let Err(e) = pack::unpack(&exe, &here) { say(format!("Không bung được {} ra {}: {e}", sys::ENGINE, here.display())); return Ok(()); }
    let mut conf = match fs::read_to_string(here.join("devices.json")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Conf::default(),
        r => match r.map_err(|e| e.to_string()).and_then(|x| serde_json::from_str(&x).map_err(|e| e.to_string())) { Ok(c) => c, Err(e) => { say(format!("Không đọc được devices.json: {e}")); return Ok(()); } } // không ghi đè danh sách máy của người dùng
    };
    conf.panel = exe;
    let adb = here.join("adb").join(sys::exe("adb"));
    if !Path::new(&conf.adb).is_file() && adb.is_file() { conf.adb = adb.display().to_string(); }
    let view = egui::ViewportBuilder::default().with_title(TITLE).with_icon(ui::app_icon()).with_decorations(cfg!(not(windows))).with_drag_and_drop(false).with_inner_size([1500.0, 1010.0]).with_min_inner_size([1100.0, 640.0]);
    // macOS: khung của hệ điều hành, thanh tiêu đề trong suốt để ba nút đỏ vàng xanh nằm trên thanh đầu của bảng
    #[cfg(target_os = "macos")]
    let view = view.with_fullsize_content_view(true).with_title_shown(false);
    let r = eframe::run_native(TITLE, eframe::NativeOptions { viewport: view, centered: true, ..Default::default() }, Box::new(|c| {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        // Windows: cửa sổ máy là cửa sổ con của cửa sổ này. macOS: không cần
        let main = match c.window_handle()?.as_raw() { RawWindowHandle::Win32(w) => w.hwnd.get(), _ if cfg!(windows) => return Err("cần Windows".into()), _ => 0 };
        ui::style(&c.egui_ctx, conf.dark);
        Ok(Box::new(Studio::new(c.egui_ctx.clone(), main, here, conf)))
    }));
    if let Err(e) = &r { say(format!("Không mở được cửa sổ: {e}")); }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Tệp của bản Python (còn "sync") phải đọc được, và ghi lại thì không còn nó
    #[test]
    fn old_conf() {
        let c: Conf = serde_json::from_str(r#"{"devices":{"12":{"name":"Máy","w":720,"h":1280,"dpi":320,"sync":true}},"adb":"a","shots":"C:\\s","autostart":true,"sync":true}"#).unwrap();
        assert_eq!(c.devices[&12], Dev { name: "Máy".into(), w: 720, h: 1280, dpi: 320, web: false });
        let x = serde_json::to_string(&c).unwrap();
        assert!(!x.contains("sync"));
        assert_eq!(serde_json::from_str::<Conf>(&x).unwrap().devices, c.devices);
    }
}
