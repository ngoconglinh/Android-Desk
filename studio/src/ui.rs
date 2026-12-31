//! Vẽ bảng điều khiển
use crate::*;
use egui::{Align, Align2, Button, CentralPanel, Color32, ComboBox, CornerRadius, CursorIcon, DragValue, FontData, FontDefinitions, FontFamily, FontId, Frame, Image, Key, Layout, Margin, Modal, Panel, Pos2, Rect, ResizeDirection, Response, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextStyle, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2};
use std::sync::Arc;

const fn c(x: u32) -> Color32 { Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8) }
const NONE: Color32 = Color32::TRANSPARENT;
/// Chế độ tối: một cờ chung, màu đọc theo nó mỗi lần vẽ
static DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn pick(light: u32, dark: u32) -> Color32 { c(if DARK.load(std::sync::atomic::Ordering::Relaxed) { dark } else { light }) }
fn green() -> Color32 { pick(0x00522f, 0x3fa56f) }
fn ink() -> Color32 { pick(0x1c211d, 0xe4eae6) }
fn sub() -> Color32 { pick(0x5c665f, 0xa0aba3) }
fn line() -> Color32 { pick(0xc9cfc8, 0x3b443d) }
fn side() -> Color32 { pick(0xf0f3ee, 0x1b201c) }
fn red() -> Color32 { pick(0xb91c1c, 0xd64a4a) }
fn mint() -> Color32 { pick(0xd6e7dc, 0x244634) }
fn paper() -> Color32 { pick(0xffffff, 0x262c27) }
fn hover() -> Color32 { pick(0xe7ece6, 0x313932) }
const EDGE: f32 = 9.0;
/// Phần bề rộng dành cho khung máy, không tính cột bên trái
pub const SHARE_OF: f32 = 0.5;
const SIZES: [(&str, u32, u32, u32); 5] = [("Điện thoại nhỏ", 720, 1280, 320), ("Điện thoại dài", 1080, 2400, 420), ("Điện thoại gập (mở)", 1840, 2208, 420), ("Máy tính bảng dọc", 1600, 2560, 320), ("Máy tính bảng ngang", 2560, 1600, 320)];

macro_rules! icons { ($($n:ident $s:literal)*) => { $(const $n: Icon = Icon(concat!("bytes://", stringify!($n), ".svg"), concat!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="white" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#, $s, "</svg>"));)* } }
#[derive(Clone, Copy)]
struct Icon(&'static str, &'static str);
icons! {
    DEVICES r#"<rect x="3" y="4" width="13" height="10" rx="2"/><rect x="13" y="9" width="8" height="12" rx="2"/><path d="M7 18h3"/>"#
    GRID r#"<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>"#
    TERM r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 9l3 3-3 3M13 15h4"/>"#
    TUNE r#"<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>"#
    PLUS r#"<path d="M12 5v14M5 12h14"/>"#
    REFRESH r#"<path d="M20 11a8 8 0 1 0-2 6M20 4v7h-7"/>"#
    PLAY r#"<path d="M7 5l12 7-12 7z"/>"#
    STOP r#"<rect x="6" y="6" width="12" height="12" rx="1"/>"#
    PHONE r#"<rect x="6" y="2" width="12" height="20" rx="2"/><path d="M11 18h2"/>"#
    TABLET r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M10 18h4"/>"#
    COPY r#"<rect x="9" y="9" width="12" height="12" rx="2"/><path d="M5 15H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v1"/>"#
    PEN r#"<path d="M4 20h4L19 9l-4-4L4 16zM13 7l4 4"/>"#
    TRASH r#"<path d="M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14M10 11v6M14 11v6"/>"#
    POWER r#"<path d="M12 3v9M6.5 7a8 8 0 1 0 11 0"/>"#
    LOUDER r#"<path d="M4 9v6h4l5 4V5L8 9zM16 9a4 4 0 0 1 0 6M19 6a9 9 0 0 1 0 12"/>"#
    QUIETER r#"<path d="M4 9v6h4l5 4V5L8 9zM16 9a4 4 0 0 1 0 6"/>"#
    TURN r#"<rect x="7" y="7" width="10" height="10" rx="1" transform="rotate(45 12 12)"/><path d="M3 8a9 9 0 0 1 6-5M21 16a9 9 0 0 1-6 5"/>"#
    CAMERA r#"<path d="M4 7h4l2-3h4l2 3h4v13H4z"/><circle cx="12" cy="13" r="3.5"/>"#
    IMAGES r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 16l5-5 5 5 3-3 5 5"/>"#
    NET r#"<path d="M2 9a15 15 0 0 1 20 0M5.5 13a10 10 0 0 1 13 0M9 16.5a5 5 0 0 1 6 0"/><circle cx="12" cy="20" r=".5"/>"#
    BACK r#"<path d="M20 12H4M10 6l-6 6 6 6"/>"#
    HOME r#"<circle cx="12" cy="12" r="8"/>"#
    APK r#"<path d="M6 2h8l5 5v15H6zM12 10v7M9 13l3-3 3 3"/>"#
    SHARE r#"<path d="M3 6h7l2 2h9v11H3z"/>"#
    WIDE r#"<path d="M14 4h6v6M20 4l-8 8M10 20H4v-6M4 20l8-8"/>"#
    SEARCH r#"<circle cx="10" cy="10" r="6"/><path d="M15 15l6 6"/>"#
    USB r#"<path d="M12 21V4M9 7l3-3 3 3M12 16l5-3v-3M12 18l-5-3v-3"/><circle cx="7" cy="11" r="1.3"/><rect x="16" y="8" width="2.4" height="2.4"/>"#
    DROID r#"<path d="M4 17a8 8 0 0 1 16 0zM7.5 10L6 7M16.5 10L18 7M9 14h.01M15 14h.01"/>"#
}

// ---- đồ dùng ----
fn semi() -> FontFamily { FontFamily::Name("semi".into()) }
fn text(x: impl Into<String>) -> RichText { RichText::new(x) }
fn bold(x: impl Into<String>, px: f32) -> RichText { RichText::new(x).family(semi()).size(px) }
fn soft(x: impl Into<String>) -> RichText { RichText::new(x).color(sub()) }
fn mono(x: impl Into<String>) -> RichText { RichText::new(x).monospace().color(sub()) }
fn img(i: Icon, color: Color32, px: f32) -> Image<'static> { Image::from_bytes(i.0, i.1.as_bytes()).tint(color).fit_to_exact_size(Vec2::splat(px)) }
fn mid(r: Rect, px: f32) -> Rect { Rect::from_center_size(r.center(), Vec2::splat(px)) }
fn human(b: u64) -> String { if b >= 1_000_000_000 { format!("{:.1} GB", b as f64 / 1e9) } else { format!("{:.0} MB", b as f64 / 1e6) } }
/// Khung w×h lớn nhất nằm giữa vùng này
fn fit(area: Rect, w: u32, h: u32) -> Rect { let s = vec2(w.max(1) as f32, h.max(1) as f32); Rect::from_center_size(area.center(), s * (area.width() / s.x).min(area.height() / s.y).max(0.0)) }
fn matches(find: &str, n: u32, d: &Dev) -> bool { format!("{} {1}x{2} {1}×{2} {3} {4}", d.name, d.w, d.h, sys::serial(n), sys::port(n)).to_lowercase().contains(&find.trim().to_lowercase()) }
fn card(fill: Color32) -> Frame { Frame::new().fill(fill).stroke(Stroke::new(1.0, line())).corner_radius(8) }
fn named(r: Response, on: bool, name: &str) -> Response { r.widget_info(|| WidgetInfo::labeled(Role::Button, on, name)); r }
fn chip(ui: &mut Ui, x: &str, on: bool) { Frame::new().fill(if on { mint() } else { pick(0xe6e8e4, 0x2e352f) }).corner_radius(9).inner_margin(Margin::symmetric(8, 1)).show(ui, |ui| ui.label(bold(x, 11.0).color(if on { green() } else { sub() }))); }
fn pill(ui: &mut Ui, x: &str, dot: Option<Color32>) {
    let g = ui.painter().layout_no_wrap(x.into(), FontId::monospace(11.0), ink());
    let left = if dot.is_some() { 22.0 } else { 10.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + left + 10.0, 22.0), Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, x));
    ui.painter().rect(r, 9, paper(), Stroke::new(1.0, line()), StrokeKind::Inside);
    if let Some(d) = dot { ui.painter().circle_filled(pos2(r.left() + 13.0, r.center().y), 3.5, d); }
    ui.painter().galley(pos2(r.left() + left, r.center().y - g.size().y / 2.0), g, ink());
}
fn ring(ui: &Ui, r: &Response, round: u8) { if r.has_focus() { ui.painter().rect_stroke(r.rect, round, Stroke::new(1.0, green()), StrokeKind::Inside); } }

#[derive(Clone, Copy, PartialEq)]
enum Kind { Normal, Go, Kill, Plain, StopAll }
fn button(ui: &mut Ui, i: Option<Icon>, x: &str, k: Kind, on: bool) -> bool {
    let (ink, fill, hover, line) = match k { Kind::Normal => (ink(), paper(), hover(), line()), Kind::Go => (Color32::WHITE, green(), pick(0x006b3e, 0x4cbd80), green()), Kind::Kill => (Color32::WHITE, red(), pick(0x991616, 0xb83a3a), red()), Kind::Plain => (green(), NONE, pick(0xe0e7e0, 0x2c342e), NONE), Kind::StopAll => (red(), NONE, pick(0xf5dfdc, 0x3b2725), NONE) };
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        for (v, f) in [(&mut w.inactive, fill), (&mut w.hovered, hover), (&mut w.active, hover)] { v.weak_bg_fill = f; v.bg_stroke = Stroke::new(1.0, line); }
        let x = if k == Kind::Normal { text(x) } else { bold(x, 12.0) }.color(ink);
        let r = ui.add_enabled(on, Button::opt_image_and_text(i.map(|i| img(i, ink, 13.0)), Some(x.into())).min_size(vec2(0.0, 28.0)));
        ring(ui, &r, 5);
        r.clicked()
    }).inner
}
fn icon_button(ui: &mut Ui, i: Icon, name: &str, on: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), if on { Sense::click() } else { Sense::hover() });
    ui.painter().rect(r, 5, if on && resp.hovered() { hover() } else { paper() }, Stroke::new(1.0, if resp.has_focus() { green() } else { line() }), StrokeKind::Inside);
    img(i, if on { ink() } else { pick(0xa3aaa4, 0x5f6961) }, 16.0).paint_at(ui, mid(r, 16.0));
    named(resp, on, name)
}
#[derive(Clone, Copy, PartialEq)]
enum Look { Nav, Seg, Tab }
/// Một lựa chọn trong nhóm: mục bên trái, nút chia đoạn, hay thẻ có gạch dưới
fn option(ui: &mut Ui, look: Look, i: Option<Icon>, x: &str, on: bool, live: bool) -> Response {
    let font = FontId::new(12.0, if on { semi() } else { FontFamily::Proportional });
    let ink = if !live { pick(0xa3aaa4, 0x5f6961) } else if on && look != Look::Seg { green() } else { ink() };
    let g = ui.painter().layout_no_wrap(x.into(), font, ink);
    let (pad, left) = (if look == Look::Tab { 4.0 } else { 9.0 }, if i.is_some() { 22.0 } else { 0.0 });
    let size = if look == Look::Nav { vec2(ui.available_width(), 34.0) } else { vec2(g.size().x + left + 2.0 * pad, 26.0) };
    let (r, resp) = ui.allocate_exact_size(size, if live { Sense::click() } else { Sense::hover() });
    let fill = match look { Look::Nav if on => pick(0xd6e2d9, 0x2a4533), Look::Seg if on => paper(), Look::Tab => NONE, _ if live && resp.hovered() => c(0xe3e9e2), _ => NONE };
    let p = ui.painter();
    p.rect_filled(r, 5, fill);
    if look == Look::Tab && on { p.hline(r.x_range(), r.bottom() - 1.0, Stroke::new(2.0, green())); }
    if let Some(i) = i { img(i, ink, 16.0).paint_at(ui, Rect::from_center_size(pos2(r.left() + pad + 8.0, r.center().y), Vec2::splat(16.0))); }
    p.galley(pos2(r.left() + pad + left, r.center().y - g.size().y / 2.0), g, ink);
    ring(ui, &resp, 5);
    resp.widget_info(|| WidgetInfo::selected(Role::Button, live, on, x));
    resp
}
fn bar(ui: &mut Ui, part: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
    ui.painter().rect_filled(r, 2, pick(0xdfe4de, 0x353d36));
    ui.painter().rect_filled(r.with_max_x(r.left() + r.width() * part.clamp(0.0, 1.0)), 2, green());
}
fn pair(ui: &mut Ui, a: impl Into<egui::WidgetText>, b: impl Into<egui::WidgetText>) { ui.horizontal(|ui| { ui.label(a); ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(b)); }); }
fn child(ui: &mut Ui, r: Rect, salt: impl std::hash::Hash + std::fmt::Debug, l: Layout) -> Ui { ui.new_child(UiBuilder::new().id_salt(salt).max_rect(r).layout(l)) }

pub fn style(ctx: &Context, dark: bool) {
    egui_extras::install_image_loaders(ctx);
    let mut f = FontDefinitions::default();
    #[cfg(windows)]
    let (dir, fonts) = (PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("Fonts"), [("segoeui.ttf", FontFamily::Proportional), ("seguisb.ttf", semi()), ("consola.ttf", FontFamily::Monospace)]);
    // macOS: Verdana has Vietnamese; Andale Mono for code
    #[cfg(not(windows))]
    let (dir, fonts) = (PathBuf::from("/System/Library/Fonts/Supplemental"), [("Verdana.ttf", FontFamily::Proportional), ("Verdana Bold.ttf", semi()), ("Andale Mono.ttf", FontFamily::Monospace)]);
    let rest = f.families[&FontFamily::Proportional].clone();
    f.families.insert(semi(), rest);
    for (file, to) in fonts {
        if let Ok(b) = fs::read(dir.join(file)) { f.font_data.insert(file.into(), Arc::new(FontData::from_owned(b))); f.families.get_mut(&to).unwrap().insert(0, file.into()); }
    }
    ctx.set_fonts(f);
    theme(ctx, dark);
}
/// Màu và kiểu theo chế độ sáng hay tối
pub fn theme(ctx: &Context, dark: bool) {
    DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.all_styles_mut(|s| {
        for (k, px, fam) in [(TextStyle::Body, 12.0, FontFamily::Proportional), (TextStyle::Button, 12.0, FontFamily::Proportional), (TextStyle::Small, 11.0, FontFamily::Proportional), (TextStyle::Monospace, 11.0, FontFamily::Monospace)] { s.text_styles.insert(k, FontId::new(px, fam)); }
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(11.0, 5.0);
        s.spacing.interact_size.y = 20.0;
        s.interaction.selectable_labels = false;
        let v = &mut s.visuals;
        (v.panel_fill, v.window_fill, v.extreme_bg_color, v.window_stroke) = (paper(), paper(), paper(), Stroke::new(1.0, line()));
        (v.selection.bg_fill, v.selection.stroke) = (pick(0xb9d8c6, 0x2e5240), Stroke::new(1.0, green()));
        let w = &mut v.widgets;
        for (x, fill, line) in [(&mut w.noninteractive, paper(), line()), (&mut w.inactive, paper(), line()), (&mut w.hovered, hover(), line()), (&mut w.active, hover(), green()), (&mut w.open, paper(), green())] {
            (x.bg_fill, x.weak_bg_fill, x.bg_stroke, x.expansion, x.corner_radius) = (fill, fill, Stroke::new(1.0, line), 0.0, CornerRadius::same(5));
            x.fg_stroke.color = ink();
        }
    });
}
pub fn app_icon() -> egui::IconData {
    let svg = DROID.1.replace("\"white\"", "\"#00522f\"").replace("width=\"24\" height=\"24\"", "width=\"64\" height=\"64\"");
    let i = egui_extras::image::load_svg_bytes(svg.as_bytes(), &Default::default()).expect("biểu tượng có sẵn trong chương trình");
    egui::IconData { width: i.resolution()[0] as u32, height: i.resolution()[1] as u32, rgba: i.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect() }
}

impl Studio {
    pub fn draw(&mut self, ui: &mut Ui) {
        let (ctx, all) = (ui.ctx().clone(), ui.max_rect());
        if ctx.input(|i| i.pointer.any_pressed()) { sys::focus(self.main); } // bấm vào bảng thì bàn phím rời máy
        let full = ctx.input(|i| i.viewport().maximized).unwrap_or(false);
        let mut screen = None; // chỗ của màn hình máy trong cửa sổ
        let (mut logs, plain) = (false, Frame::new());
        Panel::top("head").exact_size(38.0).show_separator_line(false).frame(plain.fill(side())).show(ui, |ui| self.head(ui, full));
        let right = plain.fill(paper()).inner_margin(Margin { left: 14, right: 12, top: 12, bottom: 12 });
        if self.conf.hide {
            CentralPanel::default().frame(right.inner_margin(8)).show(ui, |ui| self.right(ui, &mut screen, &mut logs));
        } else {
            Panel::left("side").exact_size(172.0).resizable(false).frame(plain.fill(side()).inner_margin(10)).show(ui, |ui| self.side(ui));
            if self.page == Page::Wall {
                CentralPanel::default().frame(plain.fill(paper()).inner_margin(16)).show(ui, |ui| self.wall(ui));
            } else {
            let room = all.width() - 172.0;
            let w = (room * self.conf.share).clamp(390.0, room - 480.0);
            Panel::right("right").exact_size(w).resizable(false).frame(right).show(ui, |ui| self.right(ui, &mut screen, &mut logs));
            CentralPanel::default().frame(plain.fill(paper()).inner_margin(16)).show(ui, |ui| match self.page {
                Page::Devices => self.devices(ui),
                Page::Adb => {
                    ui.horizontal(|ui| {
                        ui.label(bold("ADB & Logcat", 20.0));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.picker(ui));
                    });
                    logs = true;
                    self.logcat(ui);
                }
                Page::Settings => self.settings(ui),
                Page::Wall => {}
            });
            // Kéo mép trái của khung máy để đổi bề rộng, bấm đúp để về mặc định
            let x = all.right() - w;
            let r = ui.interact(Rect::from_x_y_ranges(x - 5.0..=x + 5.0, all.top() + 38.0..=all.bottom() - 5.0), egui::Id::unique("split"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
            if r.hovered() || r.dragged() { ui.painter().vline(x, r.rect.y_range(), Stroke::new(3.0, green())); }
            if let Some(p) = r.interact_pointer_pos().filter(|_| r.dragged()) { self.conf.share = (all.right() - p.x).clamp(390.0, room - 480.0) / room; ctx.request_repaint(); }
            if r.double_clicked() { self.conf.share = SHARE_OF; }
            if r.drag_stopped() || r.double_clicked() { self.save(); }
            }
        }
        self.log.follow((logs && self.state(self.chosen) == State::On).then_some(self.chosen));
        self.modal(&ctx);
        // Cửa sổ của máy là cửa sổ con của Windows, luôn nằm trên những gì egui vẽ
        let k = ctx.pixels_per_point();
        let menu = self.conf.hide && egui::Popup::is_any_open(&ctx); // danh sách chọn máy xổ xuống đúng chỗ màn hình
        let wall = self.page == Page::Wall && !self.conf.hide;
        for (n, s) in self.slots.lock().unwrap().iter_mut() {
            let r = if wall { self.wall_at.get(n).copied() } else { screen.filter(|_| *n == self.chosen) };
            s.place(r.filter(|_| self.ask.is_none() && !menu && self.seen(*n).wnd != 0).map(|r: Rect| [r.left(), r.top(), r.width(), r.height()].map(|x| (x * k).round() as i32)));
        }
        if !full && cfg!(windows) { self.edges(ui, all); }
    }
    /// Cửa sổ không có khung của Windows, nên mép của nó do ở đây lo
    fn edges(&self, ui: &Ui, r: Rect) {
        ui.painter().rect_stroke(r, 0, Stroke::new(1.0, line()), StrokeKind::Inside);
        let ctx = ui.ctx();
        let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let (n, s, w, e) = (p.y < r.top() + 5.0, p.y > r.bottom() - 5.0, p.x < r.left() + 5.0, p.x > r.right() - 5.0);
        use ResizeDirection as D;
        let (d, look) = match (n, s, w, e) {
            (true, _, true, _) => (D::NorthWest, CursorIcon::ResizeNwSe), (true, _, _, true) => (D::NorthEast, CursorIcon::ResizeNeSw), (_, true, true, _) => (D::SouthWest, CursorIcon::ResizeNeSw), (_, true, _, true) => (D::SouthEast, CursorIcon::ResizeNwSe),
            (true, ..) => (D::North, CursorIcon::ResizeVertical), (_, true, ..) => (D::South, CursorIcon::ResizeVertical), (_, _, true, _) => (D::West, CursorIcon::ResizeHorizontal), (.., true) => (D::East, CursorIcon::ResizeHorizontal), _ => return,
        };
        ctx.set_cursor_icon(look);
        if ctx.input(|i| i.pointer.primary_pressed()) { ctx.send_viewport_cmd(ViewportCommand::BeginResize(d)); }
    }
    fn head(&mut self, ui: &mut Ui, full: bool) {
        let ctx = ui.ctx().clone();
        let (r, drag) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if drag.double_clicked() { ctx.send_viewport_cmd(ViewportCommand::Maximized(!full)); } else if drag.drag_started() { ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, line()));
        let mut u = child(ui, r.with_min_x(12.0), "l", Layout::left_to_right(Align::Center));
        if cfg!(target_os = "macos") { u.add_space(70.0); } // chỗ cho ba nút đỏ vàng xanh của macOS
        let (l, _) = u.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
        u.painter().rect_filled(l, 4, green());
        img(DROID, paper(), 14.0).paint_at(&u, mid(l, 14.0));
        u.label(bold(TITLE, 12.0));
        if button(&mut u, Some(DEVICES), if self.conf.hide { "Hiện danh sách máy" } else { "Ẩn danh sách máy" }, Kind::Normal, true) { self.hide(); }
        pill(&mut u, &format!("{} v0.11.5 · {}", sys::ENGINE, if cfg!(windows) { "Windows x64" } else { "macOS" }), None);
        if let Some((tag, _)) = self.news.clone() { if !self.updating && button(&mut u, None, &format!("Cập nhật {tag}"), Kind::Go, true) { self.update(); } }
        if self.toast.1.elapsed() < Duration::from_secs(7) { u.add_space(12.0); u.label(bold(&self.toast.0, 12.0)); }
        let mut u = child(ui, r, "r", Layout::right_to_left(Align::Center));
        u.spacing_mut().item_spacing.x = 0.0;
        for (i, name) in ["Đóng", if full { "Thu lại" } else { "Phóng to" }, "Thu nhỏ"].into_iter().enumerate().take(if cfg!(windows) { 3 } else { 0 }) {
            let (b, resp) = u.allocate_exact_size(vec2(44.0, 37.0), Sense::click());
            let resp = named(resp, true, name);
            if resp.hovered() { u.painter().rect_filled(b, 0, if i == 0 { red() } else { hover() }); }
            let (o, s) = (mid(b, 10.0), Stroke::new(1.0, if i == 0 && resp.hovered() { Color32::WHITE } else { ink() }));
            match i { 0 => { u.painter().line_segment([o.left_top(), o.right_bottom()], s); u.painter().line_segment([o.right_top(), o.left_bottom()], s); } 1 => { u.painter().rect_stroke(o, 0, s, StrokeKind::Inside); } _ => { u.painter().hline(o.x_range(), o.center().y, s); } }
            if resp.clicked() { ctx.send_viewport_cmd(match i { 0 => ViewportCommand::Close, 1 => ViewportCommand::Maximized(!full), _ => ViewportCommand::Minimized(true) }); }
        }
        u.add_space(8.0);
        let ok = self.vitals.adb.is_some();
        pill(&mut u, if ok { "ADB Server: 127.0.0.1:5037" } else { "ADB Server: chưa chạy" }, Some(if ok { pick(0x15803d, 0x4ade80) } else { red() }));
    }
    fn side(&mut self, ui: &mut Ui) {
        Panel::bottom("res").resizable(false).show_separator_line(false).frame(card(paper()).inner_margin(10)).show(ui, |ui| {
            let (v, gb) = (&self.vitals, |b: u64| b as f64 / (1u64 << 30) as f64);
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.label("Tài nguyên máy tính");
            pair(ui, "CPU", mono(format!("{:.0}%", v.cpu * 100.0)));
            bar(ui, v.cpu);
            pair(ui, "RAM", mono(format!("{:.1} / {:.0} GB", gb(v.ram.0), gb(v.ram.1))));
            bar(ui, v.ram.0 as f32 / v.ram.1.max(1) as f32);
        });
        ui.spacing_mut().item_spacing.y = 3.0;
        for (p, i, x) in [(Page::Devices, DEVICES, "Máy ảo"), (Page::Wall, GRID, "Tường máy"), (Page::Adb, TERM, "ADB & Logcat"), (Page::Settings, TUNE, "Cài đặt")] {
            let r = option(ui, Look::Nav, Some(i), x, self.page == p, true);
            if p == Page::Devices { chip(&mut child(ui, r.rect.shrink2(vec2(8.0, 8.0)), "count", Layout::right_to_left(Align::Center)), &self.conf.devices.len().to_string(), true); }
            if r.clicked() { self.page = p; }
        }
    }
    /// Tường máy: mọi máy đang chạy trong một khung, cùng tỉ lệ; bấm vào một máy để mở nó ở mục Máy ảo
    fn wall(&mut self, ui: &mut Ui) {
        let on = self.running();
        self.wall.retain(|n, _| on.contains(n));
        self.wall_at.clear();
        ui.horizontal(|ui| {
            ui.label(bold("Tường máy", 20.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| chip(ui, &format!("{} máy đang chạy", on.len()), true));
        });
        ui.add_space(8.0);
        if on.is_empty() { ui.label(soft("Chưa có máy nào đang chạy. Khởi chạy máy ở mục Máy ảo.")); return; }
        #[cfg(not(windows))]
        {
            for &n in &on { self.grab_wall(n); }
            self.ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        let area = ui.available_rect_before_wrap();
        // tỉ lệ theo hình thật (máy có thể đang xoay ngang), chưa có hình thì theo cấu hình
        let dims: Vec<(f32, f32)> = on.iter().map(|n| {
            let s = self.seen(*n);
            match self.wall.get(n) {
                Some((Some(_), _, px)) => (px[0] as f32, px[1] as f32),
                _ if s.w > 0 && s.h > 0 => (s.w as f32, s.h as f32),
                _ => self.conf.devices.get(n).map_or((9.0, 16.0), |d| (d.w as f32, d.h as f32)),
            }
        }).collect();
        let (gap, label, k) = (16.0, 42.0, on.len());
        // ô đều nhau, mỗi máy vừa khít ô của nó; chọn số cột cho tổng diện tích màn hình lớn nhất
        let cell_of = |c: usize| {
            let rows = k.div_ceil(c);
            ((area.width() - gap * (c - 1) as f32) / c as f32, (area.height() - gap * (rows - 1) as f32) / rows as f32 - label)
        };
        let fit = |c: usize| { let (cw, ch) = cell_of(c); dims.iter().map(|(w, h)| (((cw - 10.0) / w).min((ch - 10.0) / h)).powi(2) * w * h).sum::<f32>() };
        let cols = (1..=k).max_by(|a, b| fit(*a).total_cmp(&fit(*b))).unwrap();
        let (mw, mh) = cell_of(cols);
        let rows = k.div_ceil(cols);
        let origin = pos2(area.center().x - (mw * cols as f32 + gap * (cols - 1) as f32) / 2.0, area.top() + ((area.height() - (mh + label) * rows as f32 - gap * (rows - 1) as f32) / 2.0).max(0.0));
        for (i, &n) in on.iter().enumerate() {
            let scale = ((mw - 10.0) / dims[i].0).min((mh - 10.0) / dims[i].1);
            let (w, h) = (dims[i].0 * scale, dims[i].1 * scale);
            let cell = Rect::from_min_size(origin + vec2((i % cols) as f32 * (mw + gap), (i / cols) as f32 * (mh + label + gap)), vec2(mw, mh + label));
            let scr = Rect::from_center_size(pos2(cell.center().x, cell.top() + mh / 2.0), vec2(w, h));
            // bấm vào tên để mở máy ở mục Máy ảo; bấm vào màn hình là điều khiển máy
            let name = ui.interact(Rect::from_min_max(pos2(cell.left(), cell.bottom() - label), cell.right_bottom()), egui::Id::new(("wall", n)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let live = ui.input(|i| i.pointer.hover_pos()).is_some_and(|q| scr.contains(q));
            let p = ui.painter();
            p.rect_filled(scr.expand(5.0), 14, if live || name.hovered() { green() } else { Color32::from_rgb(0x16, 0x1b, 0x17) });
            self.wall_at.insert(n, scr);
            #[cfg(not(windows))]
            match self.wall.get(&n) {
                Some((Some(t), _, px)) => { p.image(t.id(), scr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); let px = (px[0] as f32, px[1] as f32); self.touch(ui, n, scr, px); }
                _ => { p.rect_filled(scr, 8, Color32::from_rgb(0x22, 0x28, 0x23)); p.text(scr.center(), Align2::CENTER_CENTER, "Đang lấy hình…", FontId::proportional(12.0), Color32::GRAY); }
            }
            let p = ui.painter();
            p.text(pos2(cell.center().x, cell.bottom() - label + 10.0), Align2::CENTER_TOP, self.name(n), FontId::proportional(14.0), ink());
            p.text(pos2(cell.center().x, cell.bottom() - label + 30.0), Align2::CENTER_TOP, format!("{} · {}", sys::serial(n), self.conf.devices.get(&n).map_or(String::new(), |d| format!("{}×{}", d.w, d.h))), FontId::monospace(11.0), sub());
            if name.clicked() { self.chosen = n; self.page = Page::Devices; }
        }
    }
    fn devices(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let on = self.running();
            ui.label(bold("Quản lý máy ảo Android", 20.0));
            ui.label(soft(format!("Khởi chạy, theo dõi tài nguyên và điều khiển các máy {}.", sys::ENGINE)));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if button(ui, Some(REFRESH), "Làm mới ADB", Kind::Normal, true) { self.adb_again(); }
                if button(ui, Some(PLUS), "Tạo máy mới", Kind::Go, true) { self.ask = Some(Ask::Form(Form { n: None, d: Dev { name: String::new(), w: 1080, h: 2400, dpi: 420, web: false }, fresh: true })); }
            });
            ui.add_space(4.0);
            let ports: Vec<_> = on.iter().filter(|n| self.vitals.adb.as_ref().is_some_and(|a| a.contains(&format!("{}\tdevice", sys::serial(**n))))).map(|n| sys::port(*n)).collect();
            let cards = [
                ("Đang chạy", PLAY, green(), format!("{} / {}", on.len(), self.conf.devices.len()), format!("RAM {}", human(on.iter().filter_map(|n| self.vitals.each.get(n)).sum()))),
                ("Kết nối ADB", USB, c(0x1d6fd1), format!("{} thiết bị", ports.len()), match ports[..] { [] => "Chưa có máy nào".into(), [p] => format!("Cổng {p}"), [a, .., b] => format!("Cổng {a} – {b}") }),
            ];
            ui.columns(2, |cs| for (ui, (name, i, ink, big, small)) in cs.iter_mut().zip(cards) { card(paper()).inner_margin(12).show(ui, |ui| {
                ui.horizontal(|ui| { ui.label(name); ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.add(img(i, ink, 18.0))); });
                ui.label(bold(big, 19.0));
                ui.label(soft(small));
            }); });
            ui.add_space(6.0);
            card(side()).inner_margin(3).show(ui, |ui| ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let all = self.conf.devices.len();
                for (f, x) in [(Filter::All, format!("Tất cả ({all})")), (Filter::On, format!("Đang chạy ({})", on.len())), (Filter::Off, format!("Đã dừng ({})", all - on.len()))] { if option(ui, Look::Seg, None, &x, self.filter == f, true).clicked() { self.filter = f; } }
            }));
            ui.add_space(2.0);
            ui.add(TextEdit::singleline(&mut self.find).hint_text("Tìm theo tên, kích thước, cổng ADB…").prefix(img(SEARCH, sub(), 14.0)).margin(Margin::symmetric(8, 6)).desired_width(270.0));
            ui.add_space(6.0);
            card(paper()).inner_margin(1).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                Frame::new().fill(side()).corner_radius(CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 }).inner_margin(Margin { left: 12, right: 4, top: 4, bottom: 4 }).show(ui, |ui| ui.horizontal(|ui| {
                    ui.set_min_height(28.0);
                    ui.label(bold(format!("THIẾT BỊ ĐÃ TẠO ({})", self.conf.devices.len()), 12.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if button(ui, Some(STOP), "Dừng tất cả", Kind::StopAll, true) { self.stop_all(); }
                        if button(ui, Some(PLAY), "Chạy tất cả", Kind::Plain, true) { self.start_all(); }
                    });
                }));
                let shown: Vec<_> = self.conf.devices.iter().filter(|(n, d)| (self.filter == Filter::All || (self.filter == Filter::On) == on.contains(n)) && matches(&self.find, **n, d)).map(|(n, d)| (*n, d.clone())).collect();
                for (n, d) in &shown { self.row(ui, *n, d); }
                if shown.is_empty() { ui.allocate_ui_with_layout(vec2(ui.available_width(), 60.0), Layout::centered_and_justified(egui::Direction::TopDown), |ui| ui.label(soft("Không có máy nào khớp"))); }
            });
        });
    }
    fn row(&mut self, ui: &mut Ui, n: u32, d: &Dev) {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 70.0), Sense::click());
        let resp = named(resp, true, &d.name).on_hover_cursor(CursorIcon::PointingHand);
        if resp.clicked() { self.pick(n); }
        let (p, st, free) = (ui.painter(), self.state(n), !self.busy.contains(&n));
        p.hline(r.x_range(), r.top(), Stroke::new(1.0, line()));
        if n == self.chosen { p.rect_filled(r.with_min_y(r.top() + 1.0), 0, side()); p.rect_filled(r.with_max_x(r.left() + 3.0), 0, green()); }
        ring(ui, &resp, 0);
        let pic = Rect::from_center_size(pos2(r.left() + 29.0, r.center().y), Vec2::splat(34.0));
        p.rect_filled(pic, 6, mint());
        img(if d.w.min(d.h) * 160 / d.dpi >= 600 { TABLET } else { PHONE }, green(), 20.0).paint_at(ui, mid(pic, 20.0));
        let mut u = child(ui, r.shrink2(vec2(12.0, 0.0)), (n, "do"), Layout::right_to_left(Align::Center));
        u.spacing_mut().item_spacing.x = 5.0;
        if st == State::On || st == State::Opening {
            if button(&mut u, Some(STOP), "Tắt", Kind::Kill, true) { self.stop(n); }
            if st == State::On {
                if icon_button(&mut u, REFRESH, "Khởi động lại", true).on_hover_text("Khởi động lại").clicked() { self.restart(n); }
                if icon_button(&mut u, TERM, "ADB & Logcat", true).on_hover_text("ADB & Logcat").clicked() { self.pick(n); self.logs = true; }
            }
        } else {
            let ok = st == State::Off && free;
            if button(&mut u, Some(PLAY), "Khởi chạy", Kind::Go, ok) { self.start(n); }
            if icon_button(&mut u, TRASH, "Xóa máy", ok).on_hover_text("Xóa máy").clicked() { self.ask = Some(Ask::Delete(n)); }
            if icon_button(&mut u, PEN, "Sửa", ok).on_hover_text("Sửa").clicked() { self.ask = Some(Ask::Form(Form { n: Some(n), d: d.clone(), fresh: true })); }
            if icon_button(&mut u, COPY, "Nhân bản", ok).on_hover_text("Nhân bản").clicked() { self.duplicate(n, None); }
        }
        let end = u.min_rect().left() - 8.0;
        let mut u = child(ui, Rect::from_min_max(pos2(pic.right() + 10.0, r.top() + 9.0), pos2(end, r.bottom())), (n, "is"), Layout::top_down(Align::Min));
        u.spacing_mut().item_spacing.y = 3.0;
        u.horizontal(|ui| {
            let (x, on) = match st { State::On => ("● Đang chạy", true), State::Opening => ("● Đang mở", false), State::Closing => ("● Đang tắt", false), State::Off => ("● Đã dừng", false) };
            ui.add(egui::Label::new(bold(&d.name, 12.0)).truncate());
            chip(ui, x, on);
        });
        u.add(egui::Label::new(mono(format!("Android 11 · {}×{} · {} dpi", d.w, d.h, d.dpi))).truncate());
        let mut l = vec![];
        if st == State::On { l.push(sys::serial(n)); l.push(format!("RAM {}", human(self.vitals.each.get(&n).copied().unwrap_or(0)))); }
        if let Some(b) = self.disk.get(&n) { l.push(format!("Ổ đĩa {}", human(*b))); }
        u.add(egui::Label::new(mono(l.join(" · "))).truncate());
    }
    fn settings(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 10.0;
        ui.label(bold("Cài đặt", 20.0));
        if ui.checkbox(&mut self.conf.autostart, "Chạy tất cả máy khi mở DroidDesk").changed() { self.save(); }
        for (x, what) in [("Đường dẫn adb.exe", Choose::Adb), ("Thư mục ảnh chụp", Choose::Shots)] {
            ui.label(bold(x, 12.0));
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 28.0), Layout::right_to_left(Align::Center), |ui| {
                let adb = matches!(what, Choose::Adb);
                if button(ui, None, "Chọn…", Kind::Normal, true) { self.choose = Some(what); }
                let r = ui.add(TextEdit::singleline(if adb { &mut self.adb_e } else { &mut self.shots_e }).margin(Margin::symmetric(8, 6)).desired_width(ui.available_width()));
                if r.lost_focus() { if adb { self.set_adb() } else { self.set_shots() } }
            });
        }
        if ui.checkbox(&mut self.conf.dark, "Chế độ tối").changed() { theme(ui.ctx(), self.conf.dark); self.save(); }
        ui.label(bold(&format!("Phiên bản {}", env!("CARGO_PKG_VERSION")), 12.0));
        ui.horizontal(|ui| {
            if let (Some((tag, _)), false) = (self.news.clone(), self.updating) { if button(ui, None, &format!("Cập nhật lên {tag}"), Kind::Go, true) { self.update(); } }
            else if button(ui, None, "Kiểm tra bản mới", Kind::Normal, !self.updating) { self.check_update(true); }
        });
        ui.label(bold("Cho AI điều khiển máy", 12.0));
        ui.label("Thêm lệnh droiddesk vào PATH và cài hướng dẫn cho Claude Code, Codex và các AI khác.");
        if button(ui, None, "Cài CLI", Kind::Normal, true) { self.setup_cli(); }
    }
    fn logcat(&mut self, ui: &mut Ui) {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 28.0), Layout::right_to_left(Align::Center), |ui| {
            if button(ui, Some(TRASH), "Xóa", Kind::Normal, true) { self.log.lines.lock().unwrap().clear(); }
            ui.add(TextEdit::singleline(&mut self.log.find).id_salt("filter").hint_text("Lọc logcat…").margin(Margin::symmetric(8, 6)).desired_width(ui.available_width()));
        });
        let h = ui.available_height() - 38.0;
        Frame::new().fill(c(0x111713)).corner_radius(6).inner_margin(8).show(ui, |ui| {
            ui.set_min_size(vec2(ui.available_width(), h - 16.0));
            ui.set_max_height(h - 16.0);
            ui.style_mut().interaction.selectable_labels = true;
            ui.spacing_mut().item_spacing.y = 1.0;
            let lines = self.log.lines.lock().unwrap();
            let f = self.log.find.to_lowercase();
            // ponytail: có bộ lọc thì quét lại cả 5000 dòng mỗi lượt vẽ; nhớ kết quả nếu giữ nhiều dòng hơn
            let l: Vec<&String> = lines.iter().filter(|(mine, x)| f.is_empty() || *mine || x.to_lowercase().contains(&f)).map(|x| &x.1).collect();
            let high = ui.text_style_height(&TextStyle::Monospace);
            ScrollArea::both().id_salt(self.chosen).auto_shrink(false).stick_to_bottom(true).show_rows(ui, high, l.len(), |ui, r| for x in &l[r] { ui.add(egui::Label::new(mono(x.as_str()).color(c(0xd7e2da))).extend()); });
        });
        let on = self.state(self.chosen) == State::On;
        let r = ui.add(TextEdit::singleline(&mut self.log.cmd).id_salt("cmd").hint_text("adb shell …  (Enter để chạy)").margin(Margin::symmetric(8, 6)).desired_width(f32::INFINITY));
        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { if on && !self.log.cmd.trim().is_empty() { self.log.shell(self.chosen); } r.request_focus(); }
    }
    fn hide(&mut self) { self.conf.hide = !self.conf.hide; self.save(); }
    fn picker(&mut self, ui: &mut Ui) {
        let mut n = self.chosen;
        ComboBox::from_id_salt("pick").selected_text(self.name(n)).width(150.0).show_ui(ui, |ui| for (k, d) in &self.conf.devices { ui.selectable_value(&mut n, *k, &d.name); });
        self.pick(n);
    }
    fn tabs(&mut self, ui: &mut Ui) { for (l, i, x) in [(false, PHONE, "Màn hình"), (true, TERM, "ADB & Log")] { if option(ui, Look::Tab, Some(i), x, self.logs == l, true).clicked() { self.logs = l; } } }
    fn rates(&mut self, ui: &mut Ui, on: bool) {
        ui.label("FPS");
        ui.spacing_mut().item_spacing.x = 1.0;
        for (f, x) in [("dynamic", "Tự động"), ("30", "30"), ("60", "60"), ("90", "90"), ("120", "120")] { if option(ui, Look::Seg, None, x, on && self.fps == f, on).clicked() { self.set_fps(f); } }
    }
    /// Góc gập, chỉ có ở máy gập. Hai mốc 45 và 150 là của tinydroid/Fold.java
    fn hinge(&mut self, ui: &mut Ui) {
        if self.conf.devices.get(&self.chosen).and_then(crate::cover).is_none() { return; }
        ui.add_space(12.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label("Gập");
        let mut v = self.hinge.unwrap_or(180);
        ui.spacing_mut().slider_width = 120.0;
        ui.visuals_mut().widgets.inactive.bg_fill = pick(0xc9d0c8, 0x46504a); // rãnh phải thấy được trên nền sáng
        if ui.add_enabled(self.hinge.is_some(), egui::Slider::new(&mut v, 0..=180).show_value(false).trailing_fill(true)).changed() { self.fold(v); }
        if self.hinge.is_some() { ui.label(format!("{v}° {}", match v { 0..45 => "Đóng", 45..150 => "Gập nửa", _ => "Mở" })); }
    }
    fn wide(&mut self, ui: &mut Ui) {
        let tip = if self.conf.hide { "Hiện danh sách máy" } else { "Ẩn danh sách máy" };
        let r = icon_button(ui, WIDE, tip, true);
        if r.hovered() { self.hint = tip; }
        if r.clicked() { self.hide(); }
    }
    fn right(&mut self, ui: &mut Ui, screen: &mut Option<Rect>, logs: &mut bool) {
        let (n, d, on) = (self.chosen, self.conf.devices.get(&self.chosen).cloned(), self.state(self.chosen) == State::On);
        let hint = std::mem::take(&mut self.hint); // chú thích của nút dưới con trỏ: cửa sổ của máy sẽ che chú thích nổi
        let mut res = None; // chỗ ghi kích thước màn hình
        // Đã ẩn danh sách: dồn mọi thứ vào một hàng, phần cao còn lại dành cho màn hình
        if self.conf.hide { ui.horizontal(|ui| {
            ui.set_min_height(28.0);
            self.picker(ui);
            self.tabs(ui);
            if !self.logs { ui.add_space(8.0); self.rates(ui, on); self.hinge(ui); }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                self.wide(ui);
                chip(ui, if on { "● Live" } else { "● Tắt" }, on);
                ui.label(if !hint.is_empty() { text(hint).color(green()) } else if d.as_ref().and_then(crate::cover).is_some() && !self.logs { text("") } else { mono(sys::serial(n)) }); // thanh gập cần chỗ này
                res = Some(ui.available_rect_before_wrap());
            });
        }); } else {
        ui.horizontal(|ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            chip(ui, if on { "● Live" } else { "● Tắt" }, on);
            ui.label(if !hint.is_empty() { text(hint).color(green()) } else { mono(d.as_ref().map_or(String::new(), |d| format!("{} · {} dpi", sys::serial(n), d.dpi))) });
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(bold(d.as_ref().map_or("Chưa có máy", |d| &d.name), 15.0)).truncate()));
        }));
        ui.horizontal(|ui| { self.tabs(ui); res = Some(ui.available_rect_before_wrap()); });
        }
        if self.logs { *logs = true; return self.logcat(ui); }
        if !self.conf.hide { card(side()).inner_margin(Margin { left: 10, right: 5, top: 4, bottom: 4 }).show(ui, |ui| { let mut low = false; ui.horizontal(|ui| {
            ui.set_min_height(28.0);
            self.rates(ui, on);
            low = ui.available_width() < 290.0; // không đủ chỗ: thanh gập xuống hàng dưới
            if !low { self.hinge(ui); }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.wide(ui));
        }); if low { ui.horizontal(|ui| self.hinge(ui)); } }); }
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), ui.available_height()), Sense::hover());
        ui.painter().rect(all, 8, side(), Stroke::new(1.0, line()), StrokeKind::Inside);
        const RAIL: [(Icon, &str); 11] = [(POWER, "Bật hoặc tắt máy đang chọn"), (BACK, "Back"), (HOME, "Home"), (LOUDER, "Tăng âm lượng"), (QUIETER, "Giảm âm lượng"), (TURN, "Xoay màn hình"), (NET, "Bật hoặc tắt mạng của máy"), (CAMERA, "Chụp màn hình"), (IMAGES, "Mở thư mục ảnh chụp"), (APK, "Cài APK"), (SHARE, "Thư mục chia sẻ")];
        let high = RAIL.len() as f32 * 34.0 - 6.0;
        let mut u = child(ui, Rect::from_min_size(pos2(all.right() - 35.0, all.center().y - high / 2.0), vec2(28.0, high)), "rail", Layout::top_down(Align::Min));
        for (i, (icon, tip)) in RAIL.into_iter().enumerate() {
            let r = icon_button(&mut u, icon, tip, match i { 0 => d.is_some() && !self.busy.contains(&n), 8 | 10 => true, _ => on });
            if r.hovered() { self.hint = tip; }
            if r.clicked() { match i { 0 if self.state(n) == State::Off => self.start(n), 0 => self.stop(n), 1 => self.press(4), 2 => self.press(3), 3 => self.press(24), 4 => self.press(25), 5 => self.turn(), 6 => self.network(), 7 => self.shoot(), 8 => self.show(self.conf.shots.clone()), 9 => self.choose = Some(Choose::Apk), _ => { self.tell("Trong máy: /sdcard/Computer"); self.show(self.here.join("shared")); } } }
        }
        if let Some(d) = &d {
            let s = self.seen(n);
            let (w, h) = if s.w > 0 && s.h > 0 { (s.w, s.h) } else { (d.w, d.h) };
            let r = fit(Rect::from_min_max(all.min + Vec2::splat(5.0 + EDGE), pos2(all.right() - 43.0 - EDGE, all.bottom() - 5.0 - EDGE)), w, h);
            ui.painter().rect_filled(r.expand(EDGE), 14, c(0x2a302c));
            if self.state(n) != State::On { ui.painter().rect_filled(r, 0, pick(0xe9ede8, 0x1b1f1c)); }
            match self.state(n) {
                State::On => { *screen = Some(r); #[cfg(not(windows))] self.mirror(ui, n, r); if let Some(q) = res { ui.painter().text(q.right_center(), Align2::RIGHT_CENTER, format!("{w}×{h}  ·  {:.0}%", 100.0 * r.width() * ui.ctx().pixels_per_point() / w as f32), FontId::monospace(11.0), sub()); } }
                st => {
                    let at: Pos2 = r.center() - vec2(0.0, if st == State::Off { 28.0 } else { 0.0 });
                    ui.painter().text(at, Align2::CENTER_CENTER, match st { State::Opening => "Đang khởi động…", State::Closing => "Đang tắt…", _ => "Máy đang tắt" }, FontId::proportional(12.0), sub());
                    let mut u = child(ui, Rect::from_center_size(r.center() + vec2(0.0, 6.0), vec2(r.width(), 28.0)), "go", Layout::top_down(Align::Center));
                    if st == State::Off && button(&mut u, None, "Khởi chạy", Kind::Go, !self.busy.contains(&n)) { self.start(n); }
                }
            }
        }
    }
    /// macOS: máy không có cửa sổ riêng, nên vẽ hình lấy qua adb và cho nút mở trang web của nó
    #[cfg(not(windows))]
    fn mirror(&mut self, ui: &mut Ui, n: u32, r: Rect) {
        self.grab(n);
        match &self.view {
            Some((m, t)) if *m == n => { ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
            _ => { ui.painter().text(r.center(), Align2::CENTER_CENTER, "Đang lấy hình…", FontId::proportional(12.0), sub()); }
        }
        if let Some((_, t)) = self.view.as_ref().filter(|(m, _)| *m == n) { let px = (t.size()[0] as f32, t.size()[1] as f32); self.touch(ui, n, r, px); }
    }
    /// macOS: chuột, cuộn và bàn phím trên hình máy đi thẳng vào máy, như cửa sổ máy của Windows
    #[cfg(not(windows))]
    fn touch(&mut self, ui: &mut Ui, n: u32, r: Rect, (tw, th): (f32, f32)) {
        let resp = ui.interact(r, egui::Id::new(("pad", n)), Sense::click_and_drag());
        if resp.has_focus() { ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true })); }
        if resp.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
        let at = |p: Pos2| format!("{} {}", ((p.x - r.left()) / r.width() * tw).clamp(0.0, tw - 1.0).round(), ((p.y - r.top()) / r.height() * th).clamp(0.0, th - 1.0).round());
        let (mut out, mut down, focus) = (Vec::<String>::new(), self.pressed == Some(n), resp.has_focus());
        let hover = ui.input(|i| i.pointer.hover_pos()).filter(|p| r.contains(*p));
        ui.input(|i| for e in &i.events { match e {
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } if r.contains(*pos) && resp.hovered() => { down = true; out.push(format!("t 0 {}", at(*pos))); }
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, .. } if down => { down = false; out.push(format!("t 1 {}", at(*pos))); }
            egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed: true, .. } if r.contains(*pos) => { out.push("k 0 4 0".into()); out.push("k 1 4 0".into()); }
            egui::Event::PointerMoved(p) if down => out.push(format!("t 2 {}", at(*p))),
            egui::Event::MouseWheel { unit, delta, .. } => if let Some(p) = hover {
                let k = match unit { egui::MouseWheelUnit::Point => 1.0, egui::MouseWheelUnit::Line => 33.0, egui::MouseWheelUnit::Page => 400.0 };
                let far = |d: f32| (d * k * 1.4).clamp(-120.0, 120.0);
                out.push(format!("w {} {} {} {}", at(p), far(delta.x), far(delta.y), ((delta.x.abs() + delta.y.abs()) * k >= 50.0) as u8));
            }
            egui::Event::Text(t) if focus => out.push(format!("x {t}")),
            egui::Event::Paste(t) if focus => out.push(format!("x {t}")),
            egui::Event::Key { key, pressed, repeat: false, modifiers, .. } if focus && !modifiers.command => {
                let code = match key { Key::Backspace => 67, Key::Enter => 66, Key::Tab => 61, Key::Escape => 4, Key::ArrowUp => 19, Key::ArrowDown => 20, Key::ArrowLeft => 21, Key::ArrowRight => 22, Key::Delete => 112, Key::Home => 122, Key::End => 123, _ => 0 };
                if code != 0 { out.push(format!("k {} {code} 0", if *pressed { 0 } else { 1 })); }
            }
            _ => {}
        } });
        if down { self.pressed = Some(n); } else if self.pressed == Some(n) { self.pressed = None; }
        if resp.is_pointer_button_down_on() { resp.request_focus(); }
        if out.is_empty() { return; }
        if self.pad.as_ref().is_none_or(|(m, _)| *m != n) { self.pad = sys::pad(sys::web(n)).ok().map(|s| (n, s)); }
        if let Some((_, s)) = &mut self.pad { if out.iter().any(|m| sys::pad_send(s, m).is_err()) { self.pad = None; } }
    }
    fn modal(&mut self, ctx: &Context) {
        let Some(mut ask) = self.ask.take() else { return };
        let mut done = None; // Some(true): làm, Some(false): thôi
        let r = Modal::new(egui::Id::unique("ask")).frame(card(paper()).inner_margin(18)).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            let (yes, kind, ok) = match &mut ask {
                Ask::Form(f) => {
                    ui.label(bold(if f.n.is_some() { "Sửa máy" } else { "Tạo máy mới" }, 15.0));
                    egui::Grid::new("form").num_columns(2).min_col_width(90.0).spacing([10.0, 8.0]).show(ui, |ui| {
                        ui.label("Tên");
                        let r = ui.add(TextEdit::singleline(&mut f.d.name).hint_text("Tên máy").margin(Margin::symmetric(8, 6)).desired_width(218.0));
                        if std::mem::take(&mut f.fresh) { r.request_focus(); }
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !f.d.name.trim().is_empty() { done = Some(true); }
                        ui.end_row();
                        ui.label("Mẫu");
                        let d = &mut f.d;
                        ComboBox::from_id_salt("size").width(212.0).selected_text(SIZES.iter().find(|s| (s.1, s.2, s.3) == (d.w, d.h, d.dpi)).map_or("Tùy chỉnh", |s| s.0)).show_ui(ui, |ui| for s in SIZES { if ui.selectable_label((s.1, s.2, s.3) == (d.w, d.h, d.dpi), s.0).clicked() { (d.w, d.h, d.dpi) = (s.1, s.2, s.3); } });
                        ui.end_row();
                        for (x, v, range) in [("Rộng (px)", &mut d.w, 240..=4096), ("Cao (px)", &mut d.h, 240..=4096), ("Mật độ (dpi)", &mut d.dpi, 120..=640)] { ui.label(x); ui.add(DragValue::new(v).range(range)); ui.end_row(); }
                        ui.label("Trang web");
                        ui.checkbox(&mut d.web, "Chạy cả trang ẩn (cần cho quảng cáo, +~700 MB)").on_hover_text("Tương đương lệnh 'web always'. Áp dụng ở lần mở máy kế tiếp.");
                        ui.end_row();
                    });
                    (if f.n.is_some() { "Lưu" } else { "Tạo máy" }, Kind::Go, !f.d.name.trim().is_empty())
                }
                Ask::Delete(n) => {
                    ui.label(bold("Xóa máy", 15.0));
                    ui.label(format!("Xóa {} cùng mọi app và dữ liệu trong\n{}?\n\nKhông khôi phục được.", self.name(*n), self.folder(*n).display()));
                    ("Xóa", Kind::Kill, true)
                }
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, None, yes, kind, ok) { done = Some(true); }
                if button(ui, None, "Hủy", Kind::Normal, true) { done = Some(false); }
            });
        });
        if r.should_close() && done.is_none() { done = Some(false); }
        match (done, ask) { (None, a) => self.ask = Some(a), (Some(true), Ask::Form(f)) => self.put(f), (Some(true), Ask::Delete(n)) => self.delete(n), _ => {} }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fits_and_finds() {
        let r = fit(Rect::from_min_size(pos2(10.0, 20.0), vec2(100.0, 400.0)), 1000, 2000);
        assert_eq!((r.size(), r.center()), (vec2(100.0, 200.0), pos2(60.0, 220.0)));
        let d = Dev { name: "Máy_Ảo".into(), w: 720, h: 1280, dpi: 320, web: false };
        for x in ["", " máy_ảo ", "720x1280", "720×1280", "5557", "emulator-5556"] { assert!(matches(x, 2, &d), "{x}"); }
        assert!(!matches("1080", 2, &d));
    }
}
