//! Dòng lệnh để người và AI dùng các máy của DroidDesk Studio. Bật, tắt, tạo, chép, sửa, xóa máy là việc của bảng: lệnh này chỉ nhắn cho nó, và mở nó nếu chưa mở.
#[path = "../sys.rs"]
#[allow(dead_code)]
mod sys;
#[path = "../video.rs"]
mod video;
#[path = "../mcp.rs"]
mod mcp;

use serde_json::{Value, json};
use std::ffi::OsStr;
#[cfg(windows)]
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::{Command, exit};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use std::{fs, thread};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};

const HELP: &str = "droiddesk <lệnh> <máy> ...      máy: số hay tên trong 'list'

  list                          các máy: số, tên, cỡ, adb, đang bật hay tắt
  start <máy>                   bật máy, chờ đến khi dùng được
  stop <máy>                    tắt máy
  create <tên> [RxC@dpi]        tạo máy, in ra số của nó. Không ghi cỡ: 1080x2400@420
  copy <máy> <tên mới>          nhân bản máy đang tắt cùng mọi app và dữ liệu, in ra số của bản sao
  rename <máy> <tên mới>        đổi tên máy đang tắt
  resize <máy> <RxC@dpi>        đổi cỡ màn hình máy đang tắt, dữ liệu giữ nguyên
  delete <số> <tên>             xóa hẳn máy đang tắt cùng mọi dữ liệu trong nó
  screen <máy>                  đọc màn hình: x,y  chữ  #id  [click]
  tap <máy> <chữ | x y>         bấm vào chữ, mô tả hay id; hoặc vào tọa độ
  text <máy> <chữ>              gõ chữ
  key <máy> <phím>              back, home, enter, del, ... hay mã phím
  swipe <máy> x1 y1 x2 y2 [ms]  vuốt
  shot <máy> [tệp.png]          chụp màn hình
  record <máy> [giây] [tệp.mp4] quay video màn hình, không tiếng. Không ghi số giây: 10. Ctrl+C: dừng sớm và vẫn lưu
  install <máy> <tệp.apk>       cài app
  apps <máy>                    các app đã cài
  open <máy> <package>          mở app
  shell <máy> <lệnh...>         adb shell
  mcp                           máy chủ MCP qua stdin/stdout, cho các chương trình AI
  setup                         thêm vào PATH và chỉ cho AI cách dùng (skill)";

type Res<T = ()> = Result<T, String>;
struct Droid { here: PathBuf, conf: Value, adb: String }

/// Một thứ trên màn hình: giữa nó, chữ, id, làm được gì
#[derive(Debug, PartialEq)]
struct Item { x: i32, y: i32, text: String, id: String, can: Vec<&'static str> }

fn plain(s: &str) -> String {
    let mut r = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        r += &rest[..i];
        rest = &rest[i..];
        let end = rest.find(';').unwrap_or(0);
        let c = match rest.get(1..end).unwrap_or("") {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''),
            n => n.strip_prefix("#x").and_then(|h| u32::from_str_radix(h, 16).ok()).or_else(|| n.strip_prefix('#')?.parse().ok()).and_then(char::from_u32),
        };
        match c { Some(c) => { r.push(c); rest = &rest[end + 1..]; } None => { r.push('&'); rest = &rest[1..]; } }
    }
    r + rest
}
// ponytail: chỉ đọc đúng dạng "uiautomator dump" viết ra, không phải XML nói chung
fn items(xml: &str) -> Vec<Item> {
    xml.split("<node ").skip(1).filter_map(|x| {
        let (mut all, mut x) = (vec![], x);
        // giá trị có dấu " thì nằm trong dấu '
        while let Some((k, q, v)) = x.split_once('=').and_then(|(k, r)| { let q = r.chars().next().filter(|q| matches!(q, '"' | '\''))?; Some((k.trim(), q, &r[1..])) }) { let Some((v, r)) = v.split_once(q) else { break }; all.push((k, v)); x = r; }
        let get = |k: &str| all.iter().find(|a| a.0 == k).map(|a| a.1);
        let yes = |k| get(k) == Some("true");
        let b: Vec<i32> = get("bounds")?.split(['[', ']', ',']).filter_map(|n| n.parse().ok()).collect();
        let &[l, t, r, d] = b.as_slice() else { return None };
        let text = plain(get("text").filter(|x| !x.is_empty()).or(get("content-desc")).unwrap_or(""));
        let id = plain(get("resource-id").unwrap_or("")).rsplit('/').next().unwrap_or("").to_owned();
        let edit = get("class").is_some_and(|c| c.ends_with("EditText"));
        let can: Vec<_> = [(yes("clickable"), "click"), (edit, "edit"), (yes("scrollable"), "scroll"), (yes("checked"), "checked"), (yes("selected"), "selected"), (yes("focused") && edit, "focused"), (get("enabled") == Some("false"), "disabled")].into_iter().filter(|c| c.0).map(|c| c.1).collect();
        (r > l && d > t && (!text.is_empty() || !can.is_empty())).then_some(Item { x: (l + r) / 2, y: (t + d) / 2, text, id, can })
    }).collect()
}
fn line(i: &Item) -> String {
    let mut s = format!("{},{}", i.x, i.y);
    if !i.text.is_empty() { s += &format!("  {}", i.text.replace('\n', "\\n")); }
    if !i.id.is_empty() { s += &format!("  #{}", i.id); }
    if !i.can.is_empty() { s += &format!("  [{}]", i.can.join(" ")); }
    s
}
/// Đúng y chữ hay id thì hơn là chỉ có chứa nó. Còn nhiều chỗ thì không đoán
fn find<'a>(all: &'a [Item], what: &str) -> Res<&'a Item> {
    let w = what.to_lowercase();
    let id = w.trim_start_matches('#');
    let mut l: Vec<_> = all.iter().filter(|i| i.text.to_lowercase() == w || i.id.to_lowercase() == id).collect();
    if l.is_empty() { l = all.iter().filter(|i| i.text.to_lowercase().contains(&w)).collect(); }
    match l[..] {
        [] => Err(format!("không thấy \"{what}\" trên màn hình")),
        [i] => Ok(i),
        _ => Err(format!("có {} chỗ \"{what}\", hãy bấm theo tọa độ:\n{}", l.len(), l.into_iter().map(line).collect::<Vec<_>>().join("\n"))),
    }
}
/// "1080x2400@420", trong giới hạn như ô tạo máy của bảng
fn size(s: &str) -> Option<[u32; 3]> {
    let (w, r) = s.split_once('x')?;
    let (h, dpi) = r.split_once('@')?;
    let v = [w.parse().ok()?, h.parse().ok()?, dpi.parse().ok()?];
    ((240..=4096).contains(&v[0]) && (240..=4096).contains(&v[1]) && (120..=640).contains(&v[2])).then_some(v)
}
/// Tên mà các lệnh khác gọi lại được, không lẫn với số máy hay tùy chọn
fn name_ok(s: &str) -> Res<&str> { let s = s.trim(); if good_name(s) { Ok(s) } else { Err(format!("tên \"{s}\" không dùng được: phải có chữ, không bắt đầu bằng - hay emulator-")) } }
fn size_ok(s: &str) -> Res<[u32; 3]> { size(s).ok_or_else(|| format!("cỡ \"{s}\" không đúng. Ví dụ 1080x2400@420; cạnh 240-4096, dpi 120-640")) }
fn row(n: u32, x: &Value) -> String { format!("{n}  {}  {}x{}@{}  {}", x["name"].as_str().unwrap_or(""), x["w"], x["h"], x["dpi"], sys::serial(n)) }
fn good_name(s: &str) -> bool { !s.is_empty() && !s.starts_with('-') && !s.starts_with("emulator-") && s.parse::<u32>().is_err() && !s.chars().any(char::is_control) }
/// Số giây và tệp của "record", ghi thứ nào trước cũng được
fn clip<'a>(a: &[&'a str]) -> Res<(u64, Option<&'a str>)> {
    let (mut secs, mut file) = (None, None);
    for x in a {
        if let (Ok(n), None) = (x.parse::<u64>(), secs) { if !(1..=3600).contains(&n) { return Err("số giây phải từ 1 đến 3600".into()); } secs = Some(n); }
        else if x.to_lowercase().ends_with(".mp4") && file.is_none() { file = Some(*x); }
        else { return Err(format!("\"{x}\" không phải số giây hay tệp .mp4")); }
    }
    Ok((secs.unwrap_or(10), file))
}
fn quoted(s: &str) -> String { format!("'{}'", s.replace('\'', r"'\''")) }

impl Droid {
    fn new() -> Res<Self> {
        let here = std::env::current_exe().map_err(|e| e.to_string())?.parent().unwrap_or(Path::new("")).to_owned();
        let f = here.join("devices.json");
        let conf: Value = fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|x| serde_json::from_str(&x).map_err(|e| e.to_string())).map_err(|e| format!("không đọc được {}: {e}", f.display()))?;
        let adb = conf["adb"].as_str().unwrap_or("adb").to_owned();
        Ok(Droid { here, conf, adb })
    }
    fn devices(&self) -> Vec<(u32, &Value)> {
        let mut l: Vec<_> = self.conf["devices"].as_object().into_iter().flatten().filter_map(|(n, d)| Some((n.parse().ok()?, d))).collect();
        l.sort_by_key(|x| x.0);
        l
    }
    fn which(&self, x: Option<&String>) -> Res<u32> {
        let x = x.ok_or("thiếu số hay tên máy")?;
        let l = self.devices();
        let hit: Vec<u32> = l.iter().filter(|(n, _)| n.to_string() == *x || sys::serial(*n) == *x).map(|d| d.0).collect();
        let hit = if hit.is_empty() { l.iter().filter(|(_, d)| d["name"].as_str().is_some_and(|n| n.to_lowercase() == x.to_lowercase())).map(|d| d.0).collect() } else { hit };
        match hit[..] { [n] => Ok(n), [] => Err(format!("không có máy \"{x}\". Xem: droiddesk list")), _ => Err(format!("có nhiều máy tên \"{x}\", hãy dùng số")) }
    }
    /// Kết quả của adb, hay lời báo lỗi của nó
    fn adb(&self, a: &[&OsStr]) -> Res<Vec<u8>> {
        let r = sys::adb(&self.adb, a).map_err(|e| format!("không chạy được {}: {e}", self.adb))?;
        if r.status.success() { return Ok(r.stdout); }
        let e = String::from_utf8_lossy(&[r.stderr, r.stdout].concat()).trim().to_owned();
        Err(if e.is_empty() { format!("adb báo lỗi {}", r.status.code().unwrap_or(-1)) } else { e })
    }
    fn to(&self, n: u32, a: &[&str]) -> Res<Vec<u8>> { let s = sys::serial(n); self.adb(&[&["-s", &s], a].concat().iter().map(OsStr::new).collect::<Vec<_>>()) }
    fn shell(&self, n: u32, cmd: &str) -> Res<String> { self.to(n, &["shell", cmd]).map(|r| String::from_utf8_lossy(&r).into_owned()) }
    fn on(&self) -> Res<Vec<u32>> {
        let r = String::from_utf8_lossy(&self.adb(&["devices".as_ref()])?).into_owned();
        Ok(self.devices().into_iter().map(|d| d.0).filter(|n| r.lines().any(|l| l.split_whitespace().eq([sys::serial(*n).as_str(), "device"]))).collect())
    }
    /// Như on, và nối lại các máy đang chạy mà adb không biết: adb khởi động lại thì không tự tìm ra chúng
    fn on_all(&self, of: &[u32]) -> Res<Vec<u32>> {
        let on = self.on()?;
        let lost = thread::scope(|s| of.iter().filter(|n| !on.contains(n)).map(|n| s.spawn(|| sys::announce(*n))).collect::<Vec<_>>().into_iter().filter_map(|t| t.join().ok()).filter(|x| *x).count());
        if lost == 0 { return Ok(on); }
        thread::sleep(Duration::from_millis(800));
        self.on()
    }
    /// Nơi ghi ảnh hay video: tệp người gọi muốn, hay thư mục ảnh chụp của bảng
    fn file(&self, n: u32, f: Option<&str>, ext: &str) -> Res<PathBuf> {
        let f = match f { Some(f) => PathBuf::from(f), None => PathBuf::from(self.conf["shots"].as_str().unwrap_or("screenshots")).join(format!("{}-{}.{ext}", sys::serial(n), sys::stamp())) };
        let f = std::path::absolute(&f).map_err(|e| e.to_string())?;
        if let Some(d) = f.parent() { fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?; }
        Ok(f)
    }
    fn need(&self, n: u32) -> Res { if self.on_all(&[n])?.contains(&n) { Ok(()) } else { Err(format!("máy {n} đang tắt. Bật: droiddesk start {n}")) } }
    fn xml(&self, n: u32) -> Res<String> { self.shell(n, "uiautomator dump /dev/tty") }

    fn called(&self, name: &str) -> Option<u32> { self.devices().into_iter().find(|(_, d)| d["name"].as_str().is_some_and(|x| x.to_lowercase() == name.to_lowercase())).map(|d| d.0) }
    fn open_panel(&self) -> Res {
        // qua explorer: bảng không nằm trong job của terminal, nên terminal đóng thì các máy vẫn chạy
        let exe = self.conf["panel"].as_str().map(PathBuf::from).filter(|p| p.exists()).unwrap_or_else(|| self.here.join(if cfg!(windows) { "DroidDesk Studio.exe" } else { "DroidDesk Studio.app" }));
        #[cfg(windows)]
        let r = Command::new("explorer").arg(exe).spawn();
        #[cfg(not(windows))]
        let r = Command::new("open").arg(exe).spawn();
        r.map(|_| ()).map_err(|e| e.to_string())
    }
    /// Nhắc bảng, mở nó nếu cần, đến khi devices.json đúng như mong đợi
    fn until<T>(&self, secs: u64, what: Value, done: impl Fn(&Droid) -> Res<Option<T>>) -> Res<T> {
        let (end, mut opened, mut told) = (Instant::now() + Duration::from_secs(secs), false, false);
        loop {
            // đọc hỏng: bảng đang ghi tệp, lần sau đọc lại
            if let Ok(d) = Droid::new() { if let Some(r) = done(&d)? { return Ok(r); } }
            if Instant::now() > end { return Err(format!("DroidDesk Studio chưa làm xong sau {secs} giây, hãy xem cửa sổ của nó")); }
            match sys::ask_panel(&self.here, &what.to_string()) {
                Some(0) => told = true,
                Some(e) => return Err(format!("không làm được: {}", sys::why(&std::io::Error::from_raw_os_error(e)))),
                // người dùng đóng bảng: đừng mở lại. Có thể nó vừa làm xong trước khi đóng
                None if told => return Droid::new().and_then(|d| done(&d))?.ok_or_else(|| "DroidDesk Studio bị đóng khi đang làm, việc này chưa xong".into()),
                None => if !opened { self.open_panel()?; opened = true; }
            }
            thread::sleep(Duration::from_millis(300));
        }
    }
    /// Tên này cho một máy mới, và còn chỗ cho máy đó
    fn room(&self, name: &str) -> Res {
        sys::alone();
        let now = Droid::new()?;
        if let Some(n) = now.called(name) { return Err(format!("đã có máy {n} tên \"{name}\"")); }
        let used: Vec<u32> = now.devices().iter().map(|d| d.0).collect();
        if sys::free(&self.here, |n| used.contains(&n)).is_none() { return Err(format!("hết chỗ: tối đa {} máy, tính cả thư mục storage-N còn sót", sys::MOST)); }
        Ok(())
    }
    fn must_be_off(&self, n: u32) -> Res { if self.on_all(&[n])?.contains(&n) { Err(format!("máy {n} đang bật, chưa làm gì. Tắt: droiddesk stop {n}")) } else { Ok(()) } }
    fn dev(&self, n: u32) -> Res<&Value> { self.devices().into_iter().find(|d| d.0 == n).map(|d| d.1).ok_or_else(|| format!("không có máy {n}. Xem: droiddesk list")) }
    fn copy(&self, n: u32, name: &str) -> Res<u32> {
        self.room(name)?;
        // máy có thể nặng nhiều GB
        self.until(1800, json!({"Copy": [n, name]}), |d| { let r = d.called(name); if r.is_none() { d.dev(n)?; self.must_be_off(n)?; } Ok(r) })
    }
    fn edit(&self, n: u32, new: Value) -> Res {
        sys::alone();
        let old = self.dev(n)?;
        let mut to = old.clone();
        for (k, v) in new.as_object().into_iter().flatten() { to[k] = v.clone(); }
        if let Some(m) = Droid::new()?.devices().into_iter().find(|(m, d)| *m != n && to["name"].as_str().map(str::to_lowercase) == d["name"].as_str().map(str::to_lowercase) && new.get("name").is_some()).map(|d| d.0) { return Err(format!("đã có máy {m} tên {}", to["name"])); }
        self.until(60, json!({"Edit": [n, old["name"], to]}), |d| { if *d.dev(n)? == to { return Ok(Some(())); } self.must_be_off(n)?; Ok(None) })
    }
    fn create(&self, name: &str, [w, h, dpi]: [u32; 3]) -> Res<u32> {
        self.room(name)?;
        self.until(60, json!({"Create": {"name": name, "w": w, "h": h, "dpi": dpi}}), |d| Ok(d.called(name)))
    }
    /// Cần cả số lẫn tên: số được dùng lại cho máy mới, nên chỉ một thứ thì dễ xóa nhầm
    fn delete(&self, n: u32, name: &str) -> Res {
        let has = |d: &Droid| d.devices().into_iter().find(|x| x.0 == n).map(|x| x.1["name"].as_str().unwrap_or("").to_owned());
        match has(self) { None => return Err(format!("không có máy {n}. Xem: droiddesk list")), Some(x) if x != name => return Err(format!("máy {n} tên \"{x}\", không phải \"{name}\"; chưa xóa gì")), _ => {} }
        self.until(60, json!({"Delete": [n, name]}), |d| {
            if has(d).as_deref() != Some(name) { return Ok(Some(())); }
            self.must_be_off(n)?;
            Ok(None)
        })
    }
    fn start(&self, n: u32) -> Res {
        let end = Instant::now() + Duration::from_secs(90);
        if !self.on_all(&[n])?.contains(&n) {
            let ask = json!({"Start": n}).to_string();
            if sys::ask_panel(&self.here, &ask).is_none() { self.open_panel()?; }
            while !self.on()?.contains(&n) {
                if Instant::now() > end { return Err(format!("máy {n} không lên sau 90 giây. Xem cửa sổ DroidDesk Studio, hoặc {}\\tinydroid.log", sys::folder(&self.here, n).display())); }
                thread::sleep(Duration::from_millis(500));
                sys::ask_panel(&self.here, &ask); // máy chưa tắt hẳn hay đang mở thì bảng bỏ qua, nên cứ nhắc
            }
        }
        // đọc được màn hình, hay bị từ chối vì app đang mở: đều là đã sẵn sàng
        loop {
            match self.xml(n) { Ok(x) if x.contains("<node ") => return Ok(()), Err(e) if e.contains("not debuggable") => return Ok(()), r if Instant::now() > end => return Err(format!("máy {n} đã bật nhưng chưa sẵn sàng: {}", r.err().unwrap_or_default())), _ => thread::sleep(Duration::from_millis(500)) }
        }
    }
    fn stop(&self, n: u32) -> Res {
        if sys::ask_panel(&self.here, &json!({"Stop": n}).to_string()).is_none() { return if self.on_all(&[n])?.contains(&n) { Err(format!("máy {n} không do DroidDesk Studio mở, hãy đóng cửa sổ của nó")) } else { Ok(()) }; }
        let end = Instant::now() + Duration::from_secs(20);
        while self.on_all(&[n])?.contains(&n) {
            if Instant::now() > end { return Err(format!("máy {n} chưa tắt sau 20 giây; nếu nó không do DroidDesk Studio mở, hãy đóng cửa sổ của nó")); }
            thread::sleep(Duration::from_millis(300));
        }
        Ok(())
    }
    fn setup(&self) -> Res {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        #[cfg(windows)]
        self.add_to_path()?;
        #[cfg(not(windows))]
        self.add_to_path_unix()?;
        println!("PATH: {}", self.here.display());
        let home = PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok_or("không biết thư mục người dùng")?);
        for d in [".agents", ".claude"] {
            if d == ".claude" && !home.join(d).is_dir() { continue; }
            let f = home.join(d).join("skills").join("droiddesk").join("SKILL.md");
            fs::create_dir_all(f.parent().unwrap()).and_then(|_| fs::write(&f, include_str!("skill.md").replace("{EXE}", &exe.display().to_string()))).map_err(|e| format!("{}: {e}", f.display()))?;
            println!("Skill: {}", f.display());
        }
        println!("Xong. Mở terminal hay phiên AI mới để dùng.");
        Ok(())
    }
    #[cfg(not(windows))]
    fn add_to_path_unix(&self) -> Res {
        let f = PathBuf::from(std::env::var_os("HOME").ok_or("không biết thư mục người dùng")?).join(".zprofile");
        let dir = self.here.display().to_string();
        let line = format!("export PATH=\"$PATH:{dir}\"");
        let old = fs::read_to_string(&f).unwrap_or_default();
        if old.lines().any(|l| l.trim() == line) { return Ok(()); }
        let sep = if old.is_empty() || old.ends_with('\n') { "" } else { "\n" };
        fs::write(&f, format!("{old}{sep}{line}\n")).map_err(|e| format!("không sửa được {}: {e}", f.display()))
    }
    #[cfg(windows)]
    fn add_to_path(&self) -> Res {
        // giữ nguyên các %BIẾN% trong PATH; dòng cuối để Windows báo cho các chương trình là môi trường đã đổi
        let ps = r"$ErrorActionPreference='Stop'; $k=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment',$true)
$p=[string]$k.GetValue('Path','','DoNotExpandEnvironmentNames'); $d=$env:DROIDDESK_DIR
if(($p -split ';' | % { $_.TrimEnd('\') }) -notcontains $d){ $k.SetValue('Path',(@($p.TrimEnd(';'),$d) | ? { $_ }) -join ';',$(if($p){$k.GetValueKind('Path')}else{'ExpandString'})); [Environment]::SetEnvironmentVariable('DROIDDESK_DIR',$null,'User') }";
        let r = Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", ps]).env("DROIDDESK_DIR", &self.here).output().map_err(|e| e.to_string())?;
        if !r.status.success() { return Err(format!("không sửa được PATH: {}", String::from_utf8_lossy(&r.stderr).trim())); }
        Ok(())
    }
}

fn run(a: &[String]) -> Res {
    let cmd = a.first().map_or("help", |x| x);
    if matches!(cmd, "help" | "-h" | "--help") { println!("{HELP}"); return Ok(()); }
    if cmd == "mcp" { mcp::serve(); return Ok(()); }
    const ALL: [&str; 20] = ["list", "setup", "create", "copy", "rename", "resize", "delete", "start", "stop", "screen", "tap", "text", "key", "swipe", "shot", "record", "install", "apps", "open", "shell"];
    if !ALL.contains(&cmd) { return Err(format!("không có lệnh \"{cmd}\"\n\n{HELP}")); }
    let d = Droid::new()?;
    match cmd {
        "setup" => return d.setup(),
        "list" => {
            let on = d.on_all(&d.devices().iter().map(|x| x.0).collect::<Vec<_>>())?;
            for (n, x) in d.devices() { println!("{}  {}", row(n, x), if on.contains(&n) { "on" } else { "off" }); }
            return Ok(());
        }
        "create" => {
            let (name, s) = match &a[1..] { [n] => (n, "1080x2400@420"), [n, s] => (n, s.as_str()), _ => return Err(format!("sai tham số cho 'create'\n\n{HELP}")) };
            let n = d.create(name_ok(name)?, size_ok(s)?)?;
            println!("{}", row(n, Droid::new()?.dev(n)?));
            return Ok(());
        }
        "delete" => {
            let [n, name] = &a[1..] else { return Err(format!("cần cả số và tên: droiddesk delete <số> <tên>\n\n{HELP}")) };
            return d.delete(n.parse().map_err(|_| format!("\"{n}\" không phải số máy. Dùng: droiddesk delete <số> <tên>"))?, name);
        }
        _ => {}
    }
    let n = d.which(a.get(1))?;
    let rest = &a[2..];
    let args: Vec<&str> = rest.iter().map(|x| x.as_str()).collect();
    if matches!(cmd, "copy" | "rename" | "resize") {
        let [x] = args[..] else { return Err(format!("sai tham số cho '{cmd}'\n\n{HELP}")) };
        let n = match cmd {
            "copy" => d.copy(n, name_ok(x)?)?,
            "rename" => { d.edit(n, json!({"name": name_ok(x)?}))?; n }
            _ => { let [w, h, dpi] = size_ok(x)?; d.edit(n, json!({"w": w, "h": h, "dpi": dpi}))?; n }
        };
        println!("{}", row(n, Droid::new()?.dev(n)?));
        return Ok(());
    }
    match cmd { "start" => { d.start(n)?; println!("{} on", sys::serial(n)); return Ok(()); } "stop" => return d.stop(n), _ => d.need(n)? }
    let ints = || args.iter().map(|x| x.parse::<i32>().map(|x| x.to_string())).collect::<Result<Vec<_>, _>>();
    match (cmd, args.as_slice()) {
        ("screen", []) => for i in items(&d.xml(n)?) { println!("{}", line(&i)); },
        ("tap", [_, _]) if ints().is_ok() => { d.shell(n, &format!("input tap {}", args.join(" ")))?; }
        ("tap", [what]) => { let l = items(&d.xml(n)?); let i = find(&l, what)?; d.shell(n, &format!("input tap {} {}", i.x, i.y))?; println!("{}", line(i)); }
        ("text", [t]) => { d.shell(n, &format!("input text {}", quoted(t)))?; }
        ("key", [k]) => { d.shell(n, &format!("input keyevent {}", quoted(&k.to_uppercase())))?; }
        ("swipe", [_, _, _, _] | [_, _, _, _, _]) if ints().is_ok() => { d.shell(n, &format!("input swipe {}", args.join(" ")))?; }
        ("shot", [] | [_]) => {
            let f = d.file(n, args.first().copied(), "png")?;
            let p = d.to(n, &["exec-out", "screencap -p"])?;
            if !p.starts_with(b"\x89PNG") { return Err("máy không trả ảnh".into()); }
            fs::write(&f, p).map_err(|e| format!("{}: {e}", f.display()))?;
            println!("{}", f.display());
        }
        ("record", a) => {
            let (secs, f) = clip(a)?;
            let f = d.file(n, f, "mp4")?;
            // chỉ mang tên thật khi đã xong: mp4 dở dang không mở được
            let part = f.with_extension("part.mp4");
            let r = video::record(n, secs, &part).and_then(|r| fs::rename(&part, &f).map(|_| r).map_err(|e| format!("{}: {e}", f.display())));
            let (s, count) = r.inspect_err(|_| { let _ = fs::remove_file(&part); })?;
            println!("{}  {s:.1}s  {count} hình", f.display());
            if s < secs as f32 && !video::ENOUGH.load(Relaxed) { return Err(format!("máy {n} ngừng gửi hình khi chưa đủ {secs} giây; phần đã quay vẫn được lưu")); }
        }
        ("install", [f]) => { if !Path::new(f).is_file() { return Err(format!("không có tệp {f}")); } print!("{}", String::from_utf8_lossy(&d.to(n, &["install", "-r", f])?)); }
        ("apps", []) => for l in d.shell(n, "pm list packages -3")?.lines() { println!("{}", l.trim_start_matches("package:")); },
        ("open", [p]) => { let r = d.shell(n, &format!("monkey -p {} -c android.intent.category.LAUNCHER 1", quoted(p)))?; if !r.contains("Events injected: 1") { return Err(r.trim().to_owned()); } }
        ("shell", [_, ..]) => {
            let s = Command::new(&d.adb).args(["-s", &sys::serial(n), "shell", &args.join(" ")]).status().map_err(|e| e.to_string())?;
            exit(s.code().unwrap_or(1));
        }
        _ => return Err(format!("sai tham số cho '{cmd}'\n\n{HELP}")),
    }
    Ok(())
}
fn main() {
    // adb chạy ngầm mãi: nó mà thừa hưởng ống ra của lệnh này thì ai đọc ống sẽ chờ không bao giờ xong
    #[cfg(windows)]
    for h in [std::io::stdin().as_raw_handle(), std::io::stdout().as_raw_handle(), std::io::stderr().as_raw_handle()] { unsafe { SetHandleInformation(h, HANDLE_FLAG_INHERIT, 0); } }
    let a: Vec<String> = std::env::args_os().skip(1).map(|x| x.to_string_lossy().into_owned()).collect();
    if let Err(e) = run(&a) { eprintln!("{e}"); exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_and_finds() {
        let l = items(r#"<hierarchy><node index="0" text="" resource-id="" class="android.widget.FrameLayout" content-desc="" clickable="false" bounds="[0,0][100,200]"><node text="A &amp; &#10;B &quot;x&quot;" resource-id="a.b:id/ok" class="android.widget.Button" content-desc="no" clickable="true" enabled="true" bounds="[10,20][30,40]" /><node text="" content-desc="Đóng" resource-id="" class="x" clickable="false" bounds="[0,0][10,10]" /><node text="Đóng lại" class="x" bounds="[0,20][10,30]" /><node text="Đóng tất" class="x" bounds="[0,40][10,50]" /><node text='a "b" text=c' class="x" bounds="[0,60][10,70]" /><node text="off" class="x" bounds="[5,5][5,9]" /></node></hierarchy>"#);
        assert_eq!(l.iter().map(line).collect::<Vec<_>>(), ["20,30  A & \\nB \"x\"  #ok  [click]", "5,5  Đóng", "5,25  Đóng lại", "5,45  Đóng tất", "5,65  a \"b\" text=c"]);
        assert_eq!(find(&l, "đóng").unwrap().y, 5); // đúng y chữ thắng
        assert_eq!(find(&l, "#ok").unwrap().x, 20);
        assert!(find(&l, "đóng ").unwrap_err().contains("2 chỗ"));
        assert!(find(&l, "gì đó").is_err());
    }
    #[test]
    fn new_devices() {
        assert_eq!(size("1080x2400@420"), Some([1080, 2400, 420]));
        for s in ["", "1080x2400", "1080@420", "100x2400@420", "1080x5000@420", "1080x2400@50", "-1x2400@420", "axb@c"] { assert_eq!(size(s), None, "{s}"); }
        for s in ["Máy thử 2", "a"] { assert!(good_name(s), "{s}"); }
        for s in ["", "5", "--help", "emulator-5554", "a\nb"] { assert!(!good_name(s), "{s}"); }
    }
    #[test]
    fn clips() {
        assert_eq!(clip(&[]), Ok((10, None)));
        assert_eq!(clip(&["5", "a b.MP4"]), Ok((5, Some("a b.MP4"))));
        assert_eq!(clip(&["a.mp4"]), Ok((10, Some("a.mp4"))));
        for a in [&["0"][..], &["3601"], &["-1"], &["a.avi"], &["1", "2"], &["a.mp4", "b.mp4"]] { assert!(clip(a).is_err(), "{a:?}"); }
    }
    #[test]
    fn odd_text() { assert_eq!(plain("a & b &x; &#xe9;&"), "a & b &x; é&"); assert_eq!(quoted("it's"), r"'it'\''s'"); }
}
