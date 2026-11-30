use std::ffi::c_void;
use std::sync::OnceLock;

use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Graphics::GdiPlus::*;

pub struct Row {
    pub label: String,
    pub value: String,
    pub enabled: bool,
    pub section: bool,
    pub swatch: Option<u32>,
}

impl Row {
    pub fn item(label: impl Into<String>, value: impl Into<String>) -> Self {
        Row { label: label.into(), value: value.into(), enabled: true, section: false, swatch: None }
    }
    pub fn off(label: impl Into<String>, value: impl Into<String>) -> Self {
        Row { label: label.into(), value: value.into(), enabled: false, section: false, swatch: None }
    }
    pub fn section(label: impl Into<String>) -> Self {
        Row { label: label.into(), value: String::new(), enabled: false, section: true, swatch: None }
    }
    pub fn colour(label: impl Into<String>, value: impl Into<String>, rgb: u32) -> Self {
        Row { label: label.into(), value: value.into(), enabled: true, section: false, swatch: Some(0xFF00_0000 | rgb) }
    }
}

#[derive(Default)]
pub struct Panel {
    pub title: String,
    pub lines: Vec<(String, String)>,
    pub image: Option<String>,
    pub swatches: Vec<u32>,
    pub mark: Option<usize>,
    pub active: Vec<String>,
    pub show_active: bool,
}

const SWATCH_COLUMNS: usize = 14;

const SWATCH_CELL: f32 = 24.0;

fn swatch_height(p: &Panel) -> f32 {
    if p.swatches.is_empty() {
        0.0
    } else {
        p.swatches.len().div_ceil(SWATCH_COLUMNS) as f32 * SWATCH_CELL + 12.0
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Input {
    #[default]
    Keyboard,
    XInput,
    DualSense,
}

pub struct View {
    pub tabs: Vec<&'static str>,
    pub tab: usize,
    pub corner: usize,
    pub input: Input,
    pub crumb: String,
    pub rows: Vec<Row>,
    pub cursor: usize,
    pub first: usize,
    pub message: String,
    pub search: Option<String>,
    pub panel: Option<Panel>,
}

struct Art(*mut GpImage);
unsafe impl Send for Art {}
unsafe impl Sync for Art {}

fn load_art(file: &str) -> Art {
    let mut img: *mut GpImage = std::ptr::null_mut();
    let dirs = [
        FONT_DIR.get().and_then(|d| d.parent().map(|p| p.to_path_buf())),
        std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())),
    ];
    for d in dirs.into_iter().flatten() {
        let p = d.join("art").join(file);
        if p.exists() {
            let copy = std::env::temp_dir().join(format!("mangrove-{}-{file}", std::process::id()));
            let p = if std::fs::copy(&p, &copy).is_ok() { copy } else { p };
            let w = wide(&p.to_string_lossy());
            unsafe { GdipLoadImageFromFile(w.as_ptr(), &mut img) };
            if !img.is_null() {
                break;
            }
        }
    }
    Art(img)
}

fn header_art() -> *mut GpImage {
    static ART: OnceLock<Art> = OnceLock::new();
    ART.get_or_init(|| load_art("header-sunset-logo@2x.png")).0
}

fn draw_cover(g: *mut GpGraphics, img: *mut GpImage, x: f32, y: f32, w: f32, h: f32, fx: f32, fy: f32) {
    let (mut iw, mut ih) = (0.0f32, 0.0f32);
    unsafe {
        GdipGetImageDimension(img, &mut iw, &mut ih);
    }
    if iw <= 0.0 || ih <= 0.0 {
        return;
    }
    let scale = (w / iw).max(h / ih);
    let (sw, sh) = (w / scale, h / scale);
    let sx = ((iw - sw) * fx).clamp(0.0, iw - sw);
    let sy = ((ih - sh) * fy).clamp(0.0, ih - sh);
    unsafe {
        GdipDrawImageRectRect(
            g,
            img,
            x,
            y,
            w,
            h,
            sx,
            sy,
            sw,
            sh,
            UnitPixel,
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
        );
    }
}

enum Stroke {
    Circle(f32, f32, f32),
    Poly(&'static [(f32, f32)]),
    Curve([(f32, f32); 4]),
    Arc(f32, f32, f32, f32, f32, f32),
}

fn icon_of(tab: &str) -> &'static [Stroke] {
    use Stroke::*;
    match tab {
        "PLAYER" => &[
            Circle(12.0, 8.0, 4.0),
            Poly(&[(4.0, 21.0), (4.0, 20.0)]),
            Arc(4.0, 14.0, 12.0, 12.0, 180.0, 90.0),
            Poly(&[(10.0, 14.0), (14.0, 14.0)]),
            Arc(8.0, 14.0, 12.0, 12.0, 270.0, 90.0),
            Poly(&[(20.0, 20.0), (20.0, 21.0)]),
        ],
        "VEHICLES" => &[
            Poly(&[
                (5.0, 17.0),
                (3.0, 17.0),
                (3.0, 13.0),
                (5.5, 8.0),
                (18.5, 8.0),
                (21.0, 13.0),
                (21.0, 17.0),
                (19.0, 17.0),
            ]),
            Poly(&[(3.0, 13.0), (21.0, 13.0)]),
            Circle(7.5, 17.0, 2.0),
            Circle(16.5, 17.0, 2.0),
            Poly(&[(9.5, 17.0), (14.5, 17.0)]),
        ],
        "WEAPONS" => &[
            Circle(12.0, 12.0, 8.0),
            Poly(&[(12.0, 2.0), (12.0, 7.0)]),
            Poly(&[(12.0, 17.0), (12.0, 22.0)]),
            Poly(&[(2.0, 12.0), (7.0, 12.0)]),
            Poly(&[(17.0, 12.0), (22.0, 12.0)]),
        ],
        "PEDS" => &[
            Circle(9.0, 8.0, 3.5),
            Poly(&[(2.5, 20.0), (2.5, 19.0)]),
            Arc(2.5, 14.0, 10.0, 10.0, 180.0, 90.0),
            Poly(&[(7.5, 14.0), (10.5, 14.0)]),
            Arc(5.5, 14.0, 10.0, 10.0, 270.0, 90.0),
            Poly(&[(15.5, 19.0), (15.5, 20.0)]),
            Arc(11.67, 4.5, 7.0, 7.0, -76.3, 152.6),
            Arc(11.5, 13.63, 10.0, 10.0, -60.0, 59.7),
            Poly(&[(21.5, 18.6), (21.5, 20.0)]),
        ],
        "WORLD" => &[
            Circle(12.0, 12.0, 9.0),
            Poly(&[(3.0, 12.0), (21.0, 12.0)]),
            Curve([(12.0, 3.0), (14.5, 5.6), (15.8, 8.6), (15.8, 12.0)]),
            Curve([(15.8, 12.0), (15.8, 15.4), (14.5, 18.4), (12.0, 21.0)]),
            Curve([(12.0, 21.0), (9.5, 18.4), (8.2, 15.4), (8.2, 12.0)]),
            Curve([(8.2, 12.0), (8.2, 8.6), (9.5, 5.6), (12.0, 3.0)]),
        ],
        "TELEPORT" => &[
            Curve([(12.0, 21.0), (12.0, 21.0), (5.0, 14.8), (5.0, 10.0)]),
            Arc(5.0, 3.0, 14.0, 14.0, 180.0, 180.0),
            Curve([(19.0, 10.0), (19.0, 14.8), (12.0, 21.0), (12.0, 21.0)]),
            Circle(12.0, 10.0, 2.5),
        ],
        "SETTINGS" => &[
            Poly(&[(4.0, 6.0), (13.0, 6.0)]),
            Poly(&[(17.0, 6.0), (20.0, 6.0)]),
            Poly(&[(4.0, 12.0), (7.0, 12.0)]),
            Poly(&[(11.0, 12.0), (20.0, 12.0)]),
            Poly(&[(4.0, 18.0), (15.0, 18.0)]),
            Poly(&[(19.0, 18.0), (20.0, 18.0)]),
            Circle(15.0, 6.0, 2.0),
            Circle(9.0, 12.0, 2.0),
            Circle(17.0, 18.0, 2.0),
        ],
        _ => &[Circle(12.0, 12.0, 7.0)],
    }
}

fn icon(g: *mut GpGraphics, tab: &str, argb: u32, x: f32, y: f32, size: f32) {
    let s = size / 24.0;
    let p = |px: f32, py: f32| (x + px * s, y + py * s);
    unsafe {
        let mut pen: *mut GpPen = std::ptr::null_mut();
        GdipCreatePen1(argb, 1.8 * s, UnitPixel, &mut pen);
        GdipSetPenStartCap(pen, LineCapRound);
        GdipSetPenEndCap(pen, LineCapRound);
        GdipSetPenLineJoin(pen, LineJoinRound);
        for st in icon_of(tab) {
            match st {
                Stroke::Circle(cx, cy, r) => {
                    let (px, py) = p(cx - r, cy - r);
                    GdipDrawEllipse(g, pen, px, py, r * 2.0 * s, r * 2.0 * s);
                }
                Stroke::Poly(pts) => {
                    for w in pts.windows(2) {
                        let (a, b) = (p(w[0].0, w[0].1), p(w[1].0, w[1].1));
                        GdipDrawLine(g, pen, a.0, a.1, b.0, b.1);
                    }
                }
                Stroke::Curve(c) => {
                    let q: Vec<(f32, f32)> = c.iter().map(|&(a, b)| p(a, b)).collect();
                    GdipDrawBezier(g, pen, q[0].0, q[0].1, q[1].0, q[1].1, q[2].0, q[2].1, q[3].0, q[3].1);
                }
                Stroke::Arc(ax, ay, aw, ah, start, sweep) => {
                    let (px, py) = p(*ax, *ay);
                    GdipDrawArc(g, pen, px, py, aw * s, ah * s, *start, *sweep);
                }
            }
        }
        GdipDeletePen(pen);
    }
}

const CARD: u32 = 0xF0100D1A;
const BORDER: u32 = 0x14FFFFFF;
const INACTIVE: u32 = 0xFF8E88A8;
const TAB_BG: u32 = 0xFF13101F;
const FOOT_BG: u32 = 0xFF0E0B18;
const HAIRLINE: u32 = 0x0FFFFFFF;
const MUTED: u32 = 0xFFA59EC0;
const SOON_INK: u32 = 0xFF8E88A8;
const STAR: u32 = 0xFFFFB25E;
const KNOB_ON: u32 = 0xFF0B0A12;
const KNOB_OFF: u32 = 0xFFE4DEF5;
pub const THEMES: [(&str, [u32; 6]); 4] = [
    ("SUNSET", [0xFFFF8A4C, 0xFFFF3D8B, 0xFFB83DD8, 0xFF9A3DFF, 0xFF2DD4EE, 0xFF8A3DF6]),
    ("OCEAN", [0xFF5EEAD4, 0xFF22A6F2, 0xFF2563EB, 0xFF3730A3, 0xFF67E8F9, 0xFF3730A3]),
    ("EMBER", [0xFFFFD166, 0xFFFF6B35, 0xFFE63946, 0xFF9D0208, 0xFFFFB703, 0xFF9D0208]),
    ("JUNGLE", [0xFFD9ED92, 0xFF52B788, 0xFF2D6A4F, 0xFF1B4332, 0xFFB7E4C7, 0xFF1B4332]),
];

static THEME: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn set_theme(i: usize) {
    THEME.store(i % THEMES.len(), std::sync::atomic::Ordering::Relaxed);
}

fn tone(k: usize) -> u32 {
    THEMES[THEME.load(std::sync::atomic::Ordering::Relaxed) % THEMES.len()].1[k]
}

fn orange() -> u32 {
    tone(0)
}

fn pink() -> u32 {
    tone(1)
}

fn mid() -> u32 {
    tone(2)
}

fn violet() -> u32 {
    tone(3)
}

fn teal() -> u32 {
    tone(4)
}

fn deep() -> u32 {
    tone(5)
}
const WHITE: u32 = 0xFFFFFFFF;
const FAINT: u32 = 0x70D9CCF5;

static mut TOKEN: usize = 0;

pub fn start() {
    unsafe {
        if TOKEN != 0 {
            return;
        }
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: 0,
            SuppressExternalCodecs: 0,
        };
        let mut token = 0usize;
        GdiplusStartup(&mut token, &input, std::ptr::null_mut());
        TOKEN = token;
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct Private(*mut GpFontCollection);
unsafe impl Send for Private {}
unsafe impl Sync for Private {}

static FONT_DIR: OnceLock<std::path::PathBuf> = OnceLock::new();

pub fn use_fonts_from(dir: std::path::PathBuf) {
    let _ = FONT_DIR.set(dir);
}

fn private_fonts() -> *mut GpFontCollection {
    static FONTS: OnceLock<Private> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut c: *mut GpFontCollection = std::ptr::null_mut();
            unsafe { GdipNewPrivateFontCollection(&mut c) };
            let dirs = [
                FONT_DIR.get().cloned(),
                std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("fonts"))),
            ];
            for d in dirs.into_iter().flatten() {
                if let std::result::Result::Ok(rd) = std::fs::read_dir(&d) {
                    for e in rd.flatten() {
                        let p = e.path();
                        if p.extension().is_some_and(|x| x == "ttf" || x == "otf") {
                            let w = wide(&p.to_string_lossy());
                            unsafe { GdipPrivateAddFontFile(c, w.as_ptr()) };
                        }
                    }
                    break;
                }
            }
            Private(c)
        })
        .0
}

pub struct Surface {
    pub w: i32,
    pub h: i32,
    pub dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    bits: *mut c_void,
    bitmap: *mut GpBitmap,
}

impl Surface {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        unsafe {
            let screen = GetDC(std::ptr::null_mut());
            let dc = CreateCompatibleDC(screen);
            ReleaseDC(std::ptr::null_mut(), screen);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if dib.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, dib as _);
            let mut bitmap: *mut GpBitmap = std::ptr::null_mut();
            GdipCreateBitmapFromScan0(w, h, w * 4, 0x000E_200B, bits as *const u8, &mut bitmap);
            if bitmap.is_null() {
                SelectObject(dc, old);
                DeleteObject(dib as _);
                DeleteDC(dc);
                return None;
            }
            Some(Surface { w, h, dc, dib, old, bits, bitmap })
        }
    }

    pub fn draw(&mut self, view: &View) {
        unsafe {
            let mut g: *mut GpGraphics = std::ptr::null_mut();
            GdipGetImageGraphicsContext(self.bitmap as *mut GpImage, &mut g);
            if g.is_null() {
                return;
            }
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
            GdipGraphicsClear(g, 0);
            paint(g, view, self.w as f32, self.h as f32);
            GdipDeleteGraphics(g);
        }
    }

    pub fn save_png(&self, path: &str) -> bool {
        let png = windows_sys::core::GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
        let p = wide(path);
        unsafe { GdipSaveImageToFile(self.bitmap as *mut GpImage, p.as_ptr(), &png, std::ptr::null()) == 0 }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.bitmap as *mut GpImage);
            SelectObject(self.dc, self.old);
            DeleteObject(self.dib as _);
            DeleteDC(self.dc);
        }
        let _ = self.bits;
    }
}

struct Fonts {
    families: Vec<*mut GpFontFamily>,
}

impl Fonts {
    fn new() -> Self {
        Fonts { families: Vec::new() }
    }
    fn family(&mut self, names: &[&str]) -> *mut GpFontFamily {
        let private = private_fonts();
        for n in names {
            let w = wide(n);
            for coll in [private, std::ptr::null_mut()] {
                let mut f: *mut GpFontFamily = std::ptr::null_mut();
                unsafe { GdipCreateFontFamilyFromName(w.as_ptr(), coll, &mut f) };
                if !f.is_null() {
                    self.families.push(f);
                    return f;
                }
            }
        }
        std::ptr::null_mut()
    }

    fn font(&mut self, choices: &[(&str, i32)], px: f32) -> *mut GpFont {
        for (name, style) in choices {
            let fam = self.family(&[name]);
            if fam.is_null() {
                continue;
            }
            let f = font(fam, px, *style);
            if !f.is_null() {
                return f;
            }
        }
        std::ptr::null_mut()
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for f in &self.families {
            unsafe { GdipDeleteFontFamily(*f) };
        }
    }
}

fn font(family: *mut GpFontFamily, px: f32, style: i32) -> *mut GpFont {
    let mut f: *mut GpFont = std::ptr::null_mut();
    unsafe { GdipCreateFont(family, px, style, UnitPixel, &mut f) };
    f
}

const REGULAR: i32 = 0;
const BOLD: i32 = 1;

fn solid(argb: u32) -> *mut GpBrush {
    let mut b: *mut GpSolidFill = std::ptr::null_mut();
    unsafe { GdipCreateSolidFill(argb, &mut b) };
    b as *mut GpBrush
}

fn gradient(x0: f32, y0: f32, x1: f32, y1: f32, a: u32, b: u32) -> *mut GpBrush {
    let p0 = PointF { X: x0, Y: y0 };
    let p1 = PointF { X: x1, Y: y1 };
    let mut br: *mut GpLineGradient = std::ptr::null_mut();
    unsafe { GdipCreateLineBrush(&p0, &p1, a, b, WrapModeTileFlipXY, &mut br) };
    br as *mut GpBrush
}

fn sunset(x0: f32, y0: f32, x1: f32, y1: f32, stops: &[(u32, f32)]) -> *mut GpBrush {
    let br = gradient(x0, y0, x1, y1, stops[0].0, stops[stops.len() - 1].0);
    let colors: Vec<u32> = stops.iter().map(|s| s.0).collect();
    let at: Vec<f32> = stops.iter().map(|s| s.1).collect();
    unsafe { GdipSetLinePresetBlend(br as *mut GpLineGradient, colors.as_ptr(), at.as_ptr(), stops.len() as i32) };
    br
}

fn fill(g: *mut GpGraphics, brush: *mut GpBrush, x: f32, y: f32, w: f32, h: f32) {
    unsafe {
        GdipFillRectangle(g, brush, x, y, w, h);
        GdipDeleteBrush(brush);
    }
}

fn rect(g: *mut GpGraphics, argb: u32, x: f32, y: f32, w: f32, h: f32) {
    let b = solid(argb);
    unsafe {
        GdipFillRectangle(g, b, x, y, w, h);
        GdipDeleteBrush(b);
    }
}

fn line(g: *mut GpGraphics, argb: u32, width: f32, pts: &[(f32, f32)]) {
    let mut pen: *mut GpPen = std::ptr::null_mut();
    unsafe {
        GdipCreatePen1(argb, width, UnitPixel, &mut pen);
        GdipSetPenStartCap(pen, LineCapRound);
        GdipSetPenEndCap(pen, LineCapRound);
        GdipSetPenLineJoin(pen, LineJoinRound);
        for w in pts.windows(2) {
            GdipDrawLine(g, pen, w[0].0, w[0].1, w[1].0, w[1].1);
        }
        GdipDeletePen(pen);
    }
}

fn text(g: *mut GpGraphics, s: &str, f: *mut GpFont, argb: u32, x: f32, y: f32, w: f32, h: f32, align: i32) {
    if s.is_empty() {
        return;
    }
    let ws: Vec<u16> = s.encode_utf16().collect();
    let fmt = string_format(align);
    let brush = solid(argb);
    unsafe {
        let r = RectF { X: x, Y: y, Width: w, Height: h };
        GdipDrawString(g, ws.as_ptr(), ws.len() as i32, f, &r, fmt, brush);
        GdipDeleteStringFormat(fmt);
        GdipDeleteBrush(brush);
    }
}

fn string_format(align: i32) -> *mut GpStringFormat {
    let mut generic: *mut GpStringFormat = std::ptr::null_mut();
    let mut fmt: *mut GpStringFormat = std::ptr::null_mut();
    unsafe {
        GdipStringFormatGetGenericTypographic(&mut generic);
        GdipCloneStringFormat(generic, &mut fmt);
        GdipSetStringFormatFlags(fmt, StringFormatFlagsNoWrap);
        GdipSetStringFormatAlign(fmt, align);
        GdipSetStringFormatLineAlign(fmt, StringAlignmentCenter);
        GdipSetStringFormatTrimming(fmt, StringTrimmingEllipsisCharacter);
    }
    fmt
}

fn measure(g: *mut GpGraphics, s: &str, f: *mut GpFont) -> f32 {
    let ws: Vec<u16> = s.encode_utf16().collect();
    let r = RectF { X: 0.0, Y: 0.0, Width: 4000.0, Height: 400.0 };
    let mut out = RectF::default();
    let fmt = string_format(0);
    unsafe {
        GdipMeasureString(
            g,
            ws.as_ptr(),
            ws.len() as i32,
            f,
            &r,
            fmt,
            &mut out,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        GdipDeleteStringFormat(fmt);
    }
    out.Width
}

fn paint(g: *mut GpGraphics, v: &View, sw: f32, sh: f32) {
    let s = scale_of(sh) * UI_SCALE;
    unsafe { GdipScaleWorldTransform(g, s, s, MatrixOrderPrepend) };
    let dw = sw / s;
    let dh = sh / s;
    let mut fonts = Fonts::new();
    let f = FontSet::new(&mut fonts);
    let menu_h = menu_height(v);
    let panel_h = v.panel.as_ref().map_or(0.0, panel_height);
    let toast = (!v.message.is_empty()).then(|| toast_size(g, &f, &v.message));
    let at = layout(dw, dh, EDGE / UI_SCALE, v.corner, menu_h, panel_h, toast.unwrap_or((0.0, 0.0)));
    draw_menu(g, v, &f, at.menu.0, at.menu.1);
    if let Some(p) = &v.panel {
        draw_panel(g, p, &f, at.panel.0, at.panel.1);
    }
    if let Some((tw, th)) = toast {
        let title = v.rows.get(v.cursor).filter(|r| r.enabled && !r.section).map_or("MANGROVE", |r| r.label.as_str());
        draw_toast(g, title, &v.message, &f, at.toast.0, at.toast.1, tw, th);
    }
    f.free();
}

pub const DESIGN_HEIGHT: f32 = 1080.0;
pub const EDGE: f32 = 72.0;
pub const MENU_W: f32 = 520.0;
pub const PANEL_W: f32 = 360.0;
pub const VISIBLE_ROWS: usize = 12;
pub const UI_SCALE: f32 = 1.0;
const HEADER: f32 = 168.0;
const TABS: f32 = 56.0;
const SUB: f32 = 56.0;
const ROW: f32 = 46.0;
const FOOT: f32 = 48.0;
const RADIUS: f32 = 6.0;
const LINE: f32 = 34.0;
const PANEL_TITLE: f32 = 60.0;
const PICTURE_H: f32 = 196.0;
const TOAST_H: f32 = 66.0;
const TOAST_MIN_W: f32 = 420.0;
const TOAST_MAX_W: f32 = 760.0;

pub fn scale_of(screen_h: f32) -> f32 {
    if screen_h > 0.0 {
        screen_h / DESIGN_HEIGHT
    } else {
        1.0
    }
}

#[derive(Debug, PartialEq)]
pub struct Layout {
    pub menu: (f32, f32),
    pub panel: (f32, f32),
    pub toast: (f32, f32),
}

pub fn layout(w: f32, h: f32, edge: f32, corner: usize, menu_h: f32, panel_h: f32, toast: (f32, f32)) -> Layout {
    let right = corner % 2 == 1;
    let bottom = corner % 4 >= 2;
    let top_of = |height: f32| if bottom { (h - edge - height).max(0.0) } else { edge };
    let menu_x = if right { (w - edge - MENU_W).max(0.0) } else { edge };
    let panel_x = if right { edge } else { (w - edge - PANEL_W).max(0.0) };
    Layout {
        menu: (menu_x, top_of(menu_h)),
        panel: (panel_x, top_of(panel_h)),
        toast: (((w - toast.0) / 2.0).max(0.0), (h - edge - toast.1).max(0.0)),
    }
}

pub fn hints(input: Input) -> [(Glyph, &'static str); 4] {
    match input {
        Input::Keyboard => [
            (Glyph::Key("↑↓"), "Navigate"),
            (Glyph::Key("ENTER"), "Select"),
            (Glyph::Key("←→"), "Tabs"),
            (Glyph::Key("BKSP"), "Back"),
        ],
        Input::XInput => [
            (Glyph::Dpad, "Navigate"),
            (Glyph::Face('A'), "Select"),
            (Glyph::Shoulders("LB", "RB"), "Tabs"),
            (Glyph::Face('B'), "Back"),
        ],
        Input::DualSense => [
            (Glyph::Dpad, "Navigate"),
            (Glyph::Face('x'), "Select"),
            (Glyph::Shoulders("L1", "R1"), "Tabs"),
            (Glyph::Face('o'), "Back"),
        ],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Key(&'static str),
    Dpad,
    Face(char),
    Shoulders(&'static str, &'static str),
}

fn face_colour(c: char) -> u32 {
    match c {
        'A' => 0xFF3DCC5C,
        'B' => 0xFFE5484D,
        'x' => 0xFF8DB0F0,
        'o' => 0xFFFF6B7A,
        _ => WHITE,
    }
}

fn glyph(g: *mut GpGraphics, f: &FontSet, gl: Glyph, x: f32, cy: f32) -> f32 {
    match gl {
        Glyph::Key(k) => chip(g, f.chip, k, WHITE, 0, 0x4DFFFFFF, x, cy - 10.0, 20.0, 6.0, 4.0),
        Glyph::Dpad => {
            let (a, b) = (6.0, 18.0);
            let ink = solid(0xD9FFFFFF);
            unsafe {
                GdipFillRectangle(g, ink, x + a, cy - b / 2.0, a, b);
                GdipFillRectangle(g, ink, x, cy - a / 2.0, b, a);
                GdipDeleteBrush(ink);
            }
            let dark = solid(FOOT_BG);
            unsafe {
                GdipFillEllipse(g, dark, x + b / 2.0 - 1.5, cy - 1.5, 3.0, 3.0);
                GdipDeleteBrush(dark);
            }
            b
        }
        Glyph::Face(c) => {
            let d = 20.0;
            let colour = face_colour(c);
            unsafe {
                let ring = solid(0x26FFFFFF);
                GdipFillEllipse(g, ring, x, cy - d / 2.0, d, d);
                GdipDeleteBrush(ring);
            }
            match c {
                'x' => line(g, colour, 2.2, &[(x + 6.0, cy - 4.0), (x + 14.0, cy + 4.0)]),
                'o' => unsafe {
                    let mut pen: *mut GpPen = std::ptr::null_mut();
                    GdipCreatePen1(colour, 2.0, UnitPixel, &mut pen);
                    GdipDrawEllipse(g, pen, x + 5.0, cy - 5.0, 10.0, 10.0);
                    GdipDeletePen(pen);
                },
                _ => text(g, &c.to_string(), f.face, colour, x, cy - d / 2.0, d, d, 1),
            }
            if c == 'x' {
                line(g, colour, 2.2, &[(x + 14.0, cy - 4.0), (x + 6.0, cy + 4.0)]);
            }
            d
        }
        Glyph::Shoulders(l, r) => {
            let a = chip(g, f.chip, l, WHITE, 0x14FFFFFF, 0x4DFFFFFF, x, cy - 10.0, 20.0, 5.0, 6.0);
            a + 4.0 + chip(g, f.chip, r, WHITE, 0x14FFFFFF, 0x4DFFFFFF, x + a + 4.0, cy - 10.0, 20.0, 5.0, 6.0)
        }
    }
}

pub fn visible_rows(v: &View) -> usize {
    v.rows.len().clamp(4, VISIBLE_ROWS)
}

pub fn menu_height(v: &View) -> f32 {
    HEADER + TABS + SUB + ROW * visible_rows(v) as f32 + FOOT
}

fn panel_height(p: &Panel) -> f32 {
    let picture = if p.image.is_some() { PICTURE_H + 12.0 } else { 0.0 };
    let active = if p.active.is_empty() && !p.show_active { 0.0 } else { 40.0 + LINE * p.active.len().max(1) as f32 };
    PANEL_TITLE + picture + swatch_height(p) + LINE * p.lines.len() as f32 + active + 12.0
}

pub fn is_number(s: &str) -> bool {
    let s = s.trim();
    s.chars().any(|c| c.is_ascii_digit()) && s.chars().all(|c| c.is_ascii_digit() || " .,-+$%:/".contains(c))
}

struct FontSet {
    title: *mut GpFont,
    title_small: *mut GpFont,
    label: *mut GpFont,
    soon: *mut GpFont,
    value: *mut GpFont,
    section: *mut GpFont,
    count: *mut GpFont,
    chip: *mut GpFont,
    version: *mut GpFont,
    name: *mut GpFont,
    line: *mut GpFont,
    mono: *mut GpFont,
    hint: *mut GpFont,
    toast_title: *mut GpFont,
    toast_body: *mut GpFont,
    face: *mut GpFont,
}

impl FontSet {
    fn new(fonts: &mut Fonts) -> Self {
        let cond = |fonts: &mut Fonts, px: f32| {
            fonts.font(&[("Barlow Condensed", BOLD), ("Bahnschrift Condensed", BOLD), ("Segoe UI", BOLD)], px)
        };
        let body = |fonts: &mut Fonts, px: f32| {
            fonts.font(&[("Barlow SemiBold", REGULAR), ("Barlow", BOLD), ("Bahnschrift", BOLD), ("Segoe UI", BOLD)], px)
        };
        let mono = |fonts: &mut Fonts, px: f32| {
            fonts.font(
                &[
                    ("JetBrains Mono Medium", REGULAR),
                    ("JetBrains Mono", REGULAR),
                    ("JetBrains Mono", BOLD),
                    ("Consolas", REGULAR),
                    ("Courier New", REGULAR),
                ],
                px,
            )
        };
        FontSet {
            title: cond(fonts, 30.0),
            title_small: cond(fonts, 26.0),
            label: body(fonts, 17.0),
            soon: body(fonts, 16.0),
            value: body(fonts, 15.0),
            section: body(fonts, 13.0),
            count: cond(fonts, 22.0),
            chip: mono(fonts, 11.0),
            version: mono(fonts, 12.0),
            name: body(fonts, 14.0),
            line: body(fonts, 15.0),
            mono: mono(fonts, 14.0),
            hint: body(fonts, 13.0),
            toast_title: mono(fonts, 11.0),
            toast_body: cond(fonts, 21.0),
            face: cond(fonts, 15.0),
        }
    }

    fn free(&self) {
        for f in [
            self.title,
            self.title_small,
            self.label,
            self.soon,
            self.value,
            self.section,
            self.count,
            self.chip,
            self.version,
            self.name,
            self.line,
            self.mono,
            self.hint,
            self.toast_title,
            self.toast_body,
            self.face,
        ] {
            if !f.is_null() {
                unsafe { GdipDeleteFont(f) };
            }
        }
    }
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut GpPath {
    let mut path: *mut GpPath = std::ptr::null_mut();
    let d = (r * 2.0).min(w).min(h);
    unsafe {
        GdipCreatePath(0, &mut path);
        if d <= 0.0 {
            GdipAddPathRectangle(path, x, y, w, h);
        } else {
            GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(path);
        }
    }
    path
}

fn fill_rounded(g: *mut GpGraphics, brush: *mut GpBrush, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let path = rounded(x, y, w, h, r);
    unsafe {
        GdipFillPath(g, brush, path);
        GdipDeleteBrush(brush);
        GdipDeletePath(path);
    }
}

fn stroke_rounded(g: *mut GpGraphics, argb: u32, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let path = rounded(x + 0.5, y + 0.5, w - 1.0, h - 1.0, r);
    unsafe {
        let mut pen: *mut GpPen = std::ptr::null_mut();
        GdipCreatePen1(argb, 1.0, UnitPixel, &mut pen);
        GdipDrawPath(g, pen, path);
        GdipDeletePen(pen);
        GdipDeletePath(path);
    }
}

fn card(g: *mut GpGraphics, x: f32, y: f32, w: f32, h: f32) -> *mut GpPath {
    fill_rounded(g, solid(CARD), x, y, w, h, RADIUS);
    let clip = rounded(x, y, w, h, RADIUS);
    unsafe { GdipSetClipPath(g, clip, CombineModeReplace) };
    clip
}

fn close_card(g: *mut GpGraphics, clip: *mut GpPath, x: f32, y: f32, w: f32, h: f32) {
    unsafe {
        GdipResetClip(g);
        GdipDeletePath(clip);
    }
    stroke_rounded(g, BORDER, x, y, w, h, RADIUS);
}

fn chip(
    g: *mut GpGraphics,
    f: *mut GpFont,
    s: &str,
    ink: u32,
    bg: u32,
    edge: u32,
    x: f32,
    y: f32,
    h: f32,
    pad: f32,
    r: f32,
) -> f32 {
    let w = measure(g, s, f) + pad * 2.0;
    if bg != 0 {
        fill_rounded(g, solid(bg), x, y, w, h, r);
    }
    if edge != 0 {
        stroke_rounded(g, edge, x, y, w, h, r);
    }
    text(g, s, f, ink, x, y, w, h, 1);
    w
}

fn info_icon(g: *mut GpGraphics, argb: u32, x: f32, y: f32, size: f32) {
    let s = size / 24.0;
    let mut pen: *mut GpPen = std::ptr::null_mut();
    unsafe {
        GdipCreatePen1(argb, 2.0 * s, UnitPixel, &mut pen);
        GdipSetPenStartCap(pen, LineCapRound);
        GdipSetPenEndCap(pen, LineCapRound);
        GdipDrawEllipse(g, pen, x + 3.0 * s, y + 3.0 * s, 18.0 * s, 18.0 * s);
        GdipDrawLine(g, pen, x + 12.0 * s, y + 11.0 * s, x + 12.0 * s, y + 16.0 * s);
        GdipDrawLine(g, pen, x + 12.0 * s, y + 8.0 * s, x + 12.01 * s, y + 8.0 * s);
        GdipDeletePen(pen);
    }
}

fn header(g: *mut GpGraphics, f: &FontSet, x: f32, y: f32) {
    let w = MENU_W;
    let art = header_art();
    if art.is_null() {
        fill(g, sunset(x, 0.0, x + w, 0.0, &[(orange(), 0.0), (pink(), 0.48), (violet(), 1.0)]), x, y, w, HEADER);
    } else {
        draw_cover(g, art, x, y, w, HEADER, 0.5, 0.5);
    }
    let version = format!("v{}", env!("CARGO_PKG_VERSION"));
    let cw = measure(g, &version, f.version) + 16.0;
    chip(g, f.version, &version, 0xFFE6E1F2, 0x73000000, 0x2EFFFFFF, x + w - 14.0 - cw, y + 14.0, 22.0, 8.0, 4.0);
}

fn draw_menu(g: *mut GpGraphics, v: &View, f: &FontSet, x: f32, y: f32) {
    let w = MENU_W;
    let h = menu_height(v);
    let clip = card(g, x, y, w, h);
    header(g, f, x, y);

    let tabs_y = y + HEADER;
    rect(g, TAB_BG, x, tabs_y, w, TABS);
    if !v.tabs.is_empty() {
        let cell = w / v.tabs.len() as f32;
        for (k, name) in v.tabs.iter().enumerate() {
            let cx = x + cell * k as f32;
            let active = k == v.tab;
            icon(
                g,
                name,
                if active { WHITE } else { INACTIVE },
                cx + (cell - 22.0) / 2.0,
                tabs_y + (TABS - 22.0) / 2.0,
                22.0,
            );
            if active {
                fill_rounded(
                    g,
                    sunset(cx, 0.0, cx + cell, 0.0, &[(pink(), 0.0), (violet(), 1.0)]),
                    cx + 10.0,
                    tabs_y + TABS - 3.0,
                    cell - 20.0,
                    3.0,
                    1.0,
                );
            }
        }
    }
    rect(g, HAIRLINE, x, tabs_y + TABS - 1.0, w, 1.0);

    let sub_y = tabs_y + TABS;
    let section =
        if v.crumb.is_empty() { v.tabs.get(v.tab).copied().unwrap_or("").to_string() } else { v.crumb.clone() };
    let selectable: Vec<usize> = (0..v.rows.len()).filter(|&i| !v.rows[i].section).collect();
    let pos = selectable.iter().position(|&i| i == v.cursor).map_or(0, |p| p + 1);
    let count = format!("{pos} / {}", selectable.len());
    let cw = measure(g, &count, f.count) + 10.0;
    text(g, &section, f.title, WHITE, x + 22.0, sub_y, w - 44.0 - cw, SUB, 0);
    text(g, &count, f.count, teal(), x + 22.0, sub_y, w - 40.0, SUB, 2);
    rect(g, HAIRLINE, x, sub_y + SUB - 1.0, w, 1.0);

    let rows_y = sub_y + SUB;
    let last = (v.first + VISIBLE_ROWS).min(v.rows.len());
    for (slot, i) in (v.first..last).enumerate() {
        draw_row(g, f, &v.rows[i], i == v.cursor, x, rows_y + slot as f32 * ROW);
    }

    let foot_y = rows_y + ROW * visible_rows(v) as f32;
    rect(g, FOOT_BG, x, foot_y, w, FOOT);
    rect(g, HAIRLINE, x, foot_y, w, 1.0);
    let mut hx = x + 20.0;
    for (gl, what) in hints(v.input) {
        hx += glyph(g, f, gl, hx, foot_y + FOOT / 2.0) + 7.0;
        let tw = measure(g, what, f.hint);
        text(g, what, f.hint, MUTED, hx, foot_y, tw + 4.0, FOOT, 0);
        hx += tw + 18.0;
    }
    close_card(g, clip, x, y, w, h);
}

fn draw_row(g: *mut GpGraphics, f: &FontSet, r: &Row, selected: bool, x: f32, y: f32) {
    let w = MENU_W;
    if r.section {
        text(g, &r.label, f.section, teal(), x + 22.0, y + 14.0, w - 44.0, ROW - 18.0, 0);
        return;
    }
    if selected {
        let bg = if r.enabled {
            sunset(x, 0.0, x + w, 0.0, &[(pink(), 0.0), (mid(), 0.72), (deep(), 1.0)])
        } else {
            solid(0xFF2E2547)
        };
        fill(g, bg, x, y, w, ROW);
        rect(g, teal(), x, y, 4.0, ROW);
    }
    let value = r.value.trim();
    if !r.enabled && value == "SOON" {
        let cw = measure(g, "SOON", f.chip) + 18.0;
        chip(
            g,
            f.chip,
            "SOON",
            if selected { WHITE } else { MUTED },
            0,
            if selected { 0x99FFFFFF } else { 0x38FFFFFF },
            x + w - 18.0 - cw,
            y + (ROW - 20.0) / 2.0,
            20.0,
            9.0,
            10.0,
        );
        text(g, &r.label, f.soon, if selected { WHITE } else { SOON_INK }, x + 22.0, y, w - 44.0 - cw - 10.0, ROW, 0);
        return;
    }
    let ink = if r.enabled { WHITE } else { SOON_INK };
    let right = x + w - 14.0;
    let mut used = 0.0;
    if let Some(c) = r.swatch {
        let (sw, sh) = (40.0, ROW - 16.0);
        let sx = right - 6.0 - sw;
        rect(g, if selected { WHITE } else { 0x40FFFFFF }, sx - 2.0, y + 6.0, sw + 4.0, sh + 4.0);
        rect(g, c, sx, y + 8.0, sw, sh);
        used = sw + 20.0;
        if !value.is_empty() {
            let vw = measure(g, value, f.value) + 10.0;
            text(g, value, f.value, if selected { WHITE } else { MUTED }, x + 22.0, y, w - 22.0 - used - 14.0, ROW, 2);
            used += vw;
        }
    } else if value == "ON" || value == "OFF" {
        let (bw, bh) = (46.0, 26.0);
        let (bx, by) = (right - 50.0, y + (ROW - bh) / 2.0);
        let on = value == "ON";
        pill(g, if on { teal() } else { 0x33FFFFFF }, bx, by, bw, bh);
        let kx = if on { bx + 23.0 } else { bx + 3.0 };
        unsafe {
            let b = solid(if on { KNOB_ON } else { KNOB_OFF });
            GdipFillEllipse(g, b, kx, by + 3.0, 20.0, 20.0);
            GdipDeleteBrush(b);
        }
        used = 70.0;
    } else if let Some(rest) = value.strip_suffix('›') {
        let (cx, cy) = (right - 10.0, y + ROW / 2.0);
        line(
            g,
            if selected { WHITE } else { teal() },
            2.2,
            &[(cx - 4.0, cy - 6.0), (cx + 2.0, cy), (cx - 4.0, cy + 6.0)],
        );
        let rest = rest.trim();
        let rw = if rest.is_empty() { 0.0 } else { measure(g, rest, f.value) + 10.0 };
        text(g, rest, f.value, if selected { WHITE } else { MUTED }, x + 22.0, y, w - 22.0 - 40.0, ROW, 2);
        used = 40.0 + rw;
    } else if !value.is_empty() {
        let vw = measure(g, value, f.value) + 10.0;
        text(g, value, f.value, if selected { WHITE } else { MUTED }, x + 22.0, y, w - 22.0 - 18.0, ROW, 2);
        used = vw + 18.0;
    }
    text(g, &r.label, f.label, ink, x + 22.0, y, w - 22.0 - used - 8.0, ROW, 0);
}

fn value_ink(value: &str) -> u32 {
    match value {
        "ON" => teal(),
        "OFF" => MUTED,
        v if v.contains('★') => STAR,
        _ => WHITE,
    }
}

fn info_row(g: *mut GpGraphics, f: &FontSet, k: usize, name: &str, value: &str, x: f32, y: f32, w: f32) {
    if k.is_multiple_of(2) {
        fill_rounded(g, solid(0x0AFFFFFF), x + 10.0, y, w - 20.0, LINE, 3.0);
    }
    text(g, name, f.name, MUTED, x + 20.0, y, w * 0.55, LINE, 0);
    let vf = if is_number(value) { f.mono } else { f.line };
    text(g, value, vf, value_ink(value), x + 20.0, y, w - 40.0, LINE, 2);
}

fn draw_panel(g: *mut GpGraphics, p: &Panel, f: &FontSet, x: f32, y: f32) {
    let w = PANEL_W;
    let h = panel_height(p);
    let clip = card(g, x, y, w, h);
    fill(g, sunset(x, 0.0, x + w, 0.0, &[(orange(), 0.0), (pink(), 0.5), (violet(), 1.0)]), x, y, w, 3.0);
    text(g, &p.title, f.title_small, WHITE, x + 20.0, y + 3.0 + 14.0, w - 40.0, 30.0, 0);
    let mut cy = y + PANEL_TITLE;
    if let Some(path) = &p.image {
        let wpath = wide(path);
        let mut img: *mut GpImage = std::ptr::null_mut();
        unsafe { GdipLoadImageFromFile(wpath.as_ptr(), &mut img) };
        if !img.is_null() {
            draw_cover(g, img, x + 10.0, cy, w - 20.0, PICTURE_H, 0.5, 0.5);
            unsafe { GdipDisposeImage(img) };
        } else {
            rect(g, 0xFF0B0818, x + 10.0, cy, w - 20.0, PICTURE_H);
            text(g, "NO PICTURE YET", f.value, FAINT, x + 10.0, cy, w - 20.0, PICTURE_H, 1);
        }
        cy += PICTURE_H + 12.0;
    }
    if !p.swatches.is_empty() {
        let x0 = x + (w - SWATCH_CELL * SWATCH_COLUMNS as f32) / 2.0;
        for (k, c) in p.swatches.iter().enumerate() {
            let sx = x0 + (k % SWATCH_COLUMNS) as f32 * SWATCH_CELL;
            let sy = cy + (k / SWATCH_COLUMNS) as f32 * SWATCH_CELL;
            if p.mark == Some(k) {
                rect(g, WHITE, sx - 1.0, sy - 1.0, SWATCH_CELL, SWATCH_CELL);
                rect(g, 0xFF0B0818, sx + 2.0, sy + 2.0, SWATCH_CELL - 6.0, SWATCH_CELL - 6.0);
                rect(g, 0xFF00_0000 | c, sx + 4.0, sy + 4.0, SWATCH_CELL - 10.0, SWATCH_CELL - 10.0);
            } else {
                rect(g, 0xFF00_0000 | c, sx + 1.0, sy + 1.0, SWATCH_CELL - 2.0, SWATCH_CELL - 2.0);
            }
        }
        cy += swatch_height(p);
    }
    for (k, (name, value)) in p.lines.iter().enumerate() {
        info_row(g, f, k, name, value, x, cy, w);
        cy += LINE;
    }
    if !p.active.is_empty() || p.show_active {
        text(g, "ACTIVE OPTIONS", f.section, teal(), x + 20.0, cy + 12.0, w - 40.0, 24.0, 0);
        cy += 40.0;
        if p.active.is_empty() {
            info_row(g, f, 0, "NONE ON", "", x, cy, w);
        }
        for (k, name) in p.active.iter().enumerate() {
            info_row(g, f, k, name, "ON", x, cy, w);
            cy += LINE;
        }
    }
    close_card(g, clip, x, y, w, h);
}

fn toast_size(g: *mut GpGraphics, f: &FontSet, message: &str) -> (f32, f32) {
    let w = (measure(g, message, f.toast_body) + 4.0 + 16.0 + 22.0 + 14.0 + 22.0).clamp(TOAST_MIN_W, TOAST_MAX_W);
    (w, TOAST_H)
}

fn draw_toast(g: *mut GpGraphics, title: &str, message: &str, f: &FontSet, x: f32, y: f32, w: f32, h: f32) {
    let clip = card(g, x, y, w, h);
    fill(g, sunset(0.0, y, 0.0, y + h, &[(pink(), 0.0), (violet(), 1.0)]), x, y, 4.0, h);
    info_icon(g, 0xFFFF6FAE, x + 20.0, y + (h - 22.0) / 2.0, 22.0);
    let tx = x + 4.0 + 16.0 + 22.0 + 14.0;
    text(g, title, f.toast_title, teal(), tx, y + 12.0, w - (tx - x) - 22.0, 16.0, 0);
    text(g, message, f.toast_body, WHITE, tx, y + 28.0, w - (tx - x) - 22.0, h - 38.0, 0);
    close_card(g, clip, x, y, w, h);
}

fn pill(g: *mut GpGraphics, argb: u32, x: f32, y: f32, w: f32, h: f32) {
    unsafe {
        let mut path: *mut GpPath = std::ptr::null_mut();
        GdipCreatePath(0, &mut path);
        GdipAddPathArc(path, x, y, h, h, 90.0, 180.0);
        GdipAddPathArc(path, x + w - h, y, h, h, 270.0, 180.0);
        GdipClosePathFigure(path);
        let b = solid(argb);
        GdipFillPath(g, b, path);
        GdipDeleteBrush(b);
        GdipDeletePath(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_hd_places_menu_left_and_panel_right() {
        let at = layout(1920.0, 1080.0, 72.0, 0, 800.0, 300.0, (400.0, 68.0));
        assert_eq!(at.menu, (72.0, 72.0));
        assert_eq!(at.panel, (1920.0 - 72.0 - 360.0, 72.0));
        assert_eq!(at.toast, (760.0, 1080.0 - 72.0 - 68.0));
    }

    #[test]
    fn other_corners_swap_sides() {
        let at = layout(1920.0, 1080.0, 72.0, 1, 800.0, 300.0, (400.0, 68.0));
        assert_eq!(at.menu, (1920.0 - 72.0 - 520.0, 72.0));
        assert_eq!(at.panel, (72.0, 72.0));
        let at = layout(1920.0, 1080.0, 72.0, 2, 800.0, 300.0, (0.0, 0.0));
        assert_eq!(at.menu, (72.0, 1080.0 - 72.0 - 800.0));
        assert_eq!(at.panel, (1920.0 - 72.0 - 360.0, 1080.0 - 72.0 - 300.0));
    }

    #[test]
    fn scale_follows_the_screen_height() {
        assert_eq!(scale_of(1080.0), 1.0);
        assert_eq!(scale_of(2160.0), 2.0);
        assert_eq!(scale_of(720.0), 720.0 / 1080.0);
        assert_eq!(scale_of(0.0), 1.0);
        let s = scale_of(1440.0);
        let at = layout(2560.0 / s, 1080.0, 72.0, 0, 800.0, 300.0, (0.0, 0.0));
        assert_eq!(at.panel.0, 2560.0 / s - 72.0 - 360.0);
    }

    #[test]
    fn small_screens_do_not_go_negative() {
        let at = layout(600.0, 500.0, 72.0, 3, 800.0, 300.0, (900.0, 68.0));
        assert!(at.menu.0 >= 0.0 && at.menu.1 >= 0.0 && at.toast.0 >= 0.0);
    }

    #[test]
    fn the_legend_follows_the_last_input() {
        assert_eq!(hints(Input::Keyboard)[1].0, Glyph::Key("ENTER"));
        assert_eq!(hints(Input::XInput)[1].0, Glyph::Face('A'));
        assert_eq!(hints(Input::XInput)[2].0, Glyph::Shoulders("LB", "RB"));
        assert_eq!(hints(Input::DualSense)[1].0, Glyph::Face('x'));
        assert_eq!(hints(Input::DualSense)[3].0, Glyph::Face('o'));
        assert!(hints(Input::XInput).iter().zip(hints(Input::DualSense)).all(|(a, b)| a.1 == b.1));
    }

    #[test]
    fn the_edge_stays_72_px_on_screen_at_any_ui_scale() {
        let s = scale_of(2160.0) * UI_SCALE;
        let at = layout(3840.0 / s, 2160.0 / s, EDGE / UI_SCALE, 0, 600.0, 200.0, (0.0, 0.0));
        assert!((at.menu.0 * s - 72.0 * 2.0).abs() < 0.01);
    }

    #[test]
    fn numbers_get_the_mono_font() {
        assert!(is_number("-2544.375"));
        assert!(is_number("$999,540,539"));
        assert!(is_number("12:00"));
        assert!(!is_number("ON FOOT"));
        assert!(!is_number("NONE"));
        assert!(!is_number(""));
    }

    #[test]
    fn menu_height_counts_the_visible_rows() {
        let v = View {
            tabs: vec!["A"],
            tab: 0,
            corner: 0,
            input: Input::Keyboard,
            crumb: String::new(),
            rows: Vec::new(),
            cursor: 0,
            first: 0,
            message: String::new(),
            search: None,
            panel: None,
        };
        assert_eq!(menu_height(&v), HEADER + TABS + SUB + ROW * 4.0 + FOOT);
    }
}
