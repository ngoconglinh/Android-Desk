//! Tệp exe phát hành mang sẵn mọi thứ (Tinydroid, droiddesk.exe, adb) ở đuôi, do pack.py nối vào: [zip][độ dài zip, u64 LE][sha256 dạng hex]["DROIDDESK"].
use std::io::{self, Read, Seek, SeekFrom};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use crate::sys;

const END: &[u8] = b"DROIDDESK";
const TAIL: usize = 8 + 64 + END.len();

/// tar của hệ điều hành (Windows: có từ 10 1803, là bản thấp nhất Tinydroid cần; macOS: bsdtar) đều đọc được zip
fn tar() -> PathBuf {
    if cfg!(windows) { Path::new(&env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\tar.exe") } else { "tar".into() }
}
/// Nơi chứa máy và dữ liệu: cạnh exe nếu ở đó đã có sẵn, không thì %LOCALAPPDATA%\DroidDesk (macOS: ~/Library/Application Support/DroidDesk)
pub fn home() -> PathBuf {
    let by = env::current_exe().ok().and_then(|p| p.parent().map(Path::to_owned)).unwrap_or_default();
    if by.join("devices.json").exists() || by.join(sys::exe("tinydroid-multi")).exists() { return by; }
    let (var, sub) = if cfg!(windows) { ("LOCALAPPDATA", "DroidDesk") } else { ("HOME", "Library/Application Support/DroidDesk") };
    env::var_os(var).map_or(by, |d| Path::new(&d).join(sub))
}
/// Bung gói trong exe ra home nếu ở đó chưa có đúng gói này. Máy, app và cài đặt của người dùng không nằm trong gói nên giữ nguyên.
pub fn unpack(exe: &Path, home: &Path) -> io::Result<()> {
    fs::create_dir_all(home)?;
    // macOS: .app mang gói ở Contents/Resources (pack.zip + pack.id), vì nối đuôi vào exe sẽ làm hỏng chữ ký
    let res = exe.parent().and_then(Path::parent).map(|p| p.join("Resources")).filter(|r| r.join("pack.zip").is_file());
    let (new, old) = (home.join("unpack.new"), home.join("unpack.old"));
    let id: Vec<u8> = if let Some(r) = &res { fs::read(r.join("pack.id"))? } else {
        let mut f = fs::File::open(exe)?;
        let size = f.metadata()?.len();
        if size < TAIL as u64 { return Ok(()); }
        let mut tail = [0; TAIL];
        f.seek(SeekFrom::End(-(TAIL as i64)))?;
        f.read_exact(&mut tail)?;
        if !tail.ends_with(END) { return Ok(()); } // bản build thường, không mang gói
        tail[8..72].to_vec()
    };
    let stamp = home.join("pack.id");
    if fs::read(&stamp).is_ok_and(|x| x == id) { return Ok(()); }
    for d in [&new, &old] { if d.exists() { fs::remove_dir_all(d)?; } fs::create_dir(d)?; }
    if let Some(r) = &res { fs::copy(r.join("pack.zip"), new.join("pack.zip"))?; } else {
        let mut f = fs::File::open(exe)?;
        let size = f.metadata()?.len();
        let mut tail = [0; TAIL];
        f.seek(SeekFrom::End(-(TAIL as i64)))?;
        f.read_exact(&mut tail)?;
        let len = u64::from_le_bytes(tail[..8].try_into().unwrap());
        let start = size.checked_sub(TAIL as u64 + len).ok_or(io::ErrorKind::InvalidData)?;
        f.seek(SeekFrom::Start(start))?;
        io::copy(&mut f.take(len), &mut fs::File::create(new.join("pack.zip"))?)?;
    }
    let mut c = Command::new(tar());
    c.args(["-xf", "pack.zip"]).current_dir(&new);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let r = c.output()?;
    if !r.status.success() { return Err(io::Error::other(String::from_utf8_lossy(&r.stderr).trim().to_owned())); }
    fs::remove_file(new.join("pack.zip"))?;
    for e in fs::read_dir(&new)? {
        let name = e?.file_name();
        let to = home.join(&name);
        if to.exists() {
            if name == "adb" { continue; } // adb chạy ngầm nên khóa tệp của nó, và bản cũ vẫn dùng được
            fs::rename(&to, old.join(&name))?; // đổi tên được cả exe đang chạy
        }
        fs::rename(new.join(&name), to)?;
    }
    fs::write(stamp, id)?; // sau cùng: hỏng giữa chừng thì lần sau làm lại
    for d in [new, old] { let _ = fs::remove_dir_all(d); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unpacks() {
        let d = env::temp_dir().join(format!("droiddesk-pack-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let (src, home, exe) = (d.join("src"), d.join("Máy của tôi"), d.join("a.exe"));
        let pack = |v: &str, id: u8| {
            for x in ["image", "adb"] { fs::create_dir_all(src.join(x)).unwrap(); fs::write(src.join(x).join(v), v).unwrap(); }
            assert!(Command::new(tar()).args(["-a", "-cf", "../p.zip", "image", "adb"]).current_dir(&src).status().unwrap().success());
            fs::remove_dir_all(&src).unwrap();
            let z = fs::read(d.join("p.zip")).unwrap();
            fs::write(&exe, [&b"MZ..."[..], &z, &(z.len() as u64).to_le_bytes(), &[id; 64], END].concat()).unwrap();
        };
        pack("1", b'a');
        unpack(&exe, &home).unwrap();
        fs::create_dir(home.join("storage")).unwrap();
        fs::write(home.join("image/1"), "x").unwrap();
        unpack(&exe, &home).unwrap();
        assert_eq!(fs::read(home.join("image/1")).unwrap(), b"x"); // cùng gói: không làm lại
        pack("2", b'b');
        unpack(&exe, &home).unwrap();
        assert!(home.join("image/2").exists() && !home.join("image/1").exists()); // thay hẳn, không trộn
        assert!(home.join("adb/1").exists() && home.join("storage").exists() && !home.join("unpack.new").exists() && !home.join("unpack.old").exists());
        fs::write(&exe, [b'x'; 200]).unwrap();
        unpack(&exe, &home).unwrap(); // không mang gói
        fs::remove_dir_all(d).unwrap();
    }
}
