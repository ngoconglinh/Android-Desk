//! logcat và dòng lệnh của máy đang chọn
use crate::sys;
use eframe::egui::Context;
use std::collections::VecDeque;
use std::io::{ErrorKind, Read};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const KEEP: usize = 5000;
/// true: kết quả của dòng lệnh, bộ lọc không giấu nó
pub type Lines = Arc<Mutex<VecDeque<(bool, String)>>>;
pub struct Log { ctx: Context, pub lines: Lines, pub find: String, pub cmd: String, n: u32, stop: Arc<AtomicBool>, began: Instant }

impl Log {
    pub fn new(ctx: Context) -> Self { Log { ctx, lines: Lines::default(), find: String::new(), cmd: String::new(), n: 0, stop: Arc::new(AtomicBool::new(true)), began: Instant::now() } }
    /// Gọi mỗi lượt vẽ. None: không ai xem, hay máy đang tắt
    pub fn follow(&mut self, n: Option<u32>) {
        let Some(n) = n else { self.stop.store(true, Relaxed); return };
        if n != self.n { self.stop.store(true, Relaxed); self.lines = Lines::default(); self.n = n; self.began -= Duration::from_secs(1); }
        if !self.stop.load(Relaxed) { return; }
        if self.began.elapsed() < Duration::from_secs(1) { return self.ctx.request_repaint_after(Duration::from_secs(1)); }
        self.began = Instant::now();
        self.stop = Arc::new(AtomicBool::new(false));
        let (stop, more) = (self.stop.clone(), if self.lines.lock().unwrap().is_empty() { 300 } else { 1 });
        self.run(n, format!("logcat -v time -T {more}"), false, move || stop.load(Relaxed), Some(self.stop.clone()));
    }
    pub fn shell(&mut self, n: u32) {
        let c = std::mem::take(&mut self.cmd);
        push(&self.lines, true, format!("$ {c}"));
        let end = Instant::now() + Duration::from_secs(30);
        self.run(n, format!("{{ {c}\n}} 2>&1"), true, move || Instant::now() > end, None);
    }
    /// Đưa từng dòng của lệnh vào danh sách đến khi nó xong hay `over`
    fn run(&self, n: u32, cmd: String, mine: bool, over: impl Fn() -> bool + Send + 'static, done: Option<Arc<AtomicBool>>) {
        let (lines, ctx) = (self.lines.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let r = sys::open(n, &cmd, Duration::from_secs(5)).and_then(|mut s| {
                s.set_read_timeout(Some(Duration::from_millis(300)))?;
                let (mut rest, mut b) = (vec![], [0; 16384]);
                while !over() {
                    match s.read(&mut b) {
                        Ok(0) => break,
                        Ok(k) => {
                            rest.extend_from_slice(&b[..k]);
                            while let Some(i) = rest.iter().position(|c| *c == b'\n') { push(&lines, mine, String::from_utf8_lossy(&rest[..i]).trim_end().to_owned()); rest.drain(..=i); }
                            ctx.request_repaint_after(Duration::from_millis(100));
                        }
                        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                        Err(e) => return Err(e),
                    }
                }
                if !rest.is_empty() { push(&lines, mine, String::from_utf8_lossy(&rest).trim_end().to_owned()); }
                Ok(())
            });
            if let (Err(e), true) = (r, mine) { push(&lines, true, e.to_string()); }
            if let Some(d) = done { d.store(true, Relaxed); }
            ctx.request_repaint();
        });
    }
}
fn push(l: &Lines, mine: bool, x: String) { let mut l = l.lock().unwrap(); if l.len() == KEEP { l.pop_front(); } l.push_back((mine, x)); }
