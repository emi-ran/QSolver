use crate::types::*;
use image::{codecs::png::PngEncoder, ImageEncoder};
use std::{sync::mpsc, thread};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Rect {
    fn between(a: (i32, i32), b: (i32, i32)) -> Self {
        Self {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            w: (a.0 - b.0).abs(),
            h: (a.1 - b.1).abs(),
        }
    }
    fn absolute(self, screen: Self) -> Self {
        Self {
            x: self.x + screen.x,
            y: self.y + screen.y,
            ..self
        }
    }
}
#[derive(Clone, Copy)]
pub struct Anchor {
    left: i32,
    edge: i32,
    above: bool,
    pub width: i32,
    scale: f64,
    work: Rect,
}
impl Anchor {
    fn new(selection: Rect, work: Rect, scale: f64) -> Self {
        let logical = |v: f64| (v * scale).round() as i32;
        let width = selection.w.clamp(logical(380.), logical(620.)).min(work.w);
        let left = selection.x.clamp(work.x, work.x + work.w - width);
        let gap = logical(10.);
        let below = selection.y + selection.h + gap;
        let above = below + logical(64.) > work.y + work.h;
        Self {
            left,
            edge: if above { selection.y - gap } else { below },
            above,
            width,
            scale,
            work,
        }
    }
    pub fn place(self, height: f64) -> Rect {
        let h = ((height * self.scale).ceil() as i32).clamp(1, (self.work.h * 3 / 5).max(1));
        let pad = (12. * self.scale).round() as i32;
        let y = if self.above {
            self.edge - h + pad
        } else {
            self.edge - pad
        };
        Rect {
            x: self.left - (12. * self.scale).round() as i32,
            y: y.clamp(self.work.y, self.work.y + self.work.h - h),
            w: self.width + (24. * self.scale).round() as i32,
            h,
        }
    }
    unsafe fn monitor(s: Rect) -> Self {
        let monitor = MonitorFromRect(
            &RECT {
                left: s.x,
                top: s.y,
                right: s.x + s.w,
                bottom: s.y + s.h,
            },
            MONITOR_DEFAULTTONEAREST,
        );
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return Self::new(s, s, 1.);
        }
        let r = info.rcWork;
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        Self::new(
            s,
            Rect {
                x: r.left,
                y: r.top,
                w: r.right - r.left,
                h: r.bottom - r.top,
            },
            x as f64 / 96.,
        )
    }
}
pub struct Capture {
    pub anchor: Anchor,
    pub png: Vec<u8>,
}
fn fail<T>(_: T) -> AppError {
    err("capture_failed")
}

/// Windows fades hidden windows out; a fading window would end up in the screenshot.
pub fn window_animation(window: &tauri::WebviewWindow, enabled: bool) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};
    let Ok(handle) = window.hwnd() else { return };
    let disabled = i32::from(!enabled);
    unsafe {
        let _ = DwmSetWindowAttribute(
            HWND(handle.0),
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&raw const disabled).cast(),
            size_of::<i32>() as u32,
        );
    }
}
pub fn flush_compositor() {
    unsafe {
        let _ = windows::Win32::Graphics::Dwm::DwmFlush();
        let _ = windows::Win32::Graphics::Dwm::DwmFlush();
    }
}

pub fn encode(rgb: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(rgb, width, height, image::ExtendedColorType::Rgb8)
        .map_err(fail)?;
    Ok(bytes)
}

fn glyph(ch: char) -> Option<[u8; 7]> {
    Some(match ch {
        '3' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110,
        ],
        '+' => [
            0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '=' => [
            0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000,
        ],
        '?' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b00100, 0b00000, 0b00100,
        ],
        _ => return None,
    })
}

pub fn test_image_png() -> Result<Vec<u8>> {
    const TEXT: &str = "3 + 4 = ?";
    const SCALE: usize = 6;
    const PAD: usize = 24;
    const GLYPH_W: usize = 5 * SCALE;
    const GLYPH_H: usize = 7 * SCALE;
    const GAP: usize = 2 * SCALE;
    const SPACE_W: usize = 2 * SCALE;

    let text_w: usize = TEXT
        .chars()
        .enumerate()
        .map(|(i, c)| {
            let w = if c == ' ' { SPACE_W } else { GLYPH_W };
            if i == 0 {
                w
            } else {
                GAP + w
            }
        })
        .sum();
    let width = text_w + PAD * 2;
    let height = GLYPH_H + PAD * 2;
    let mut rgb = vec![255u8; width * height * 3];

    let mut cursor_x = PAD;
    for (i, ch) in TEXT.chars().enumerate() {
        if i > 0 {
            cursor_x += GAP;
        }
        if let Some(rows) = glyph(ch) {
            for (ry, bits) in rows.iter().enumerate() {
                for rx in 0..5 {
                    if (bits >> (4 - rx)) & 1 == 1 {
                        for sy in 0..SCALE {
                            for sx in 0..SCALE {
                                let x = cursor_x + rx * SCALE + sx;
                                let y = PAD + ry * SCALE + sy;
                                let idx = (y * width + x) * 3;
                                rgb[idx] = 0;
                                rgb[idx + 1] = 0;
                                rgb[idx + 2] = 0;
                            }
                        }
                    }
                }
            }
            cursor_x += GLYPH_W;
        } else {
            cursor_x += SPACE_W;
        }
    }
    encode(&rgb, width as u32, height as u32)
}
/// A white cross with a dark edge. The system cross inverts what is under it, so it
/// disappears on the mid grey that a dimmed white page turns into.
fn cross(size: i32) -> Vec<u32> {
    let unit = (size / 32).max(1);
    let (centre, core, edge, length) = (size / 2, unit, unit * 2, unit * 12);
    let mut pixels = Vec::with_capacity((size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = ((x - centre).abs(), (y - centre).abs());
            let (across, along) = (dx.min(dy), dx.max(dy));
            pixels.push(if across <= core && along <= length {
                0xffff_ffff
            } else if across <= edge && along <= length + unit {
                0xff10_1828
            } else {
                0
            });
        }
    }
    pixels
}
/// Made once and kept: the window class holds on to it.
fn cursor() -> Result<HCURSOR> {
    static CURSOR: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let made = *CURSOR.get_or_init(|| unsafe {
        let size = GetSystemMetrics(SM_CXCURSOR).clamp(32, 256);
        let pixels = cross(size);
        let mask = vec![0u8; (size as usize).div_ceil(16) * 2 * size as usize];
        let info = ICONINFO {
            fIcon: false.into(),
            xHotspot: (size / 2) as u32,
            yHotspot: (size / 2) as u32,
            hbmMask: CreateBitmap(size, size, 1, 1, Some(mask.as_ptr().cast())),
            hbmColor: CreateBitmap(size, size, 1, 32, Some(pixels.as_ptr().cast())),
        };
        let icon = CreateIconIndirect(&info).map_or(0, |icon| icon.0 as usize);
        let _ = DeleteObject(info.hbmMask.into());
        let _ = DeleteObject(info.hbmColor.into());
        icon
    });
    if made == 0 {
        return unsafe { LoadCursorW(None, IDC_CROSS) }.map_err(fail);
    }
    Ok(HCURSOR(made as *mut _))
}
struct Overlay {
    screen: Rect,
    info: BITMAPINFO,
    frozen: Vec<u32>,
    dim: Vec<u32>,
    buffer: Vec<u32>,
    start: Option<(i32, i32)>,
    selection: Option<Rect>,
    accepted: bool,
}
impl Overlay {
    unsafe fn freeze() -> Result<Self> {
        let screen = Rect {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            w: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            h: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        };
        let Rect { x, y, w, h } = screen;
        if w <= 0 || h <= 0 {
            return Err(fail(()));
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let desktop = GetDC(None);
        let mem = CreateCompatibleDC(Some(desktop));
        let mut bits = std::ptr::null_mut();
        // Copy the entire virtual desktop with one blit. Release GDI handles before interaction.
        let result = CreateDIBSection(Some(desktop), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            .and_then(|bmp| {
                let old = SelectObject(mem, bmp.into());
                let copy = BitBlt(mem, 0, 0, w, h, Some(desktop), x, y, SRCCOPY | CAPTUREBLT);
                let _ = GdiFlush();
                let pixels = copy.map(|_| {
                    std::slice::from_raw_parts(bits.cast::<u32>(), w as usize * h as usize).to_vec()
                });
                SelectObject(mem, old);
                let _ = DeleteObject(bmp.into());
                pixels
            });
        let _ = DeleteDC(mem);
        ReleaseDC(None, desktop);
        let frozen = result.map_err(fail)?;
        let dim: Vec<_> = frozen.iter().map(|p| (p >> 1) & 0x007f7f7f).collect();
        Ok(Self {
            screen,
            info,
            frozen,
            buffer: dim.clone(),
            dim,
            start: None,
            selection: None,
            accepted: false,
        })
    }
    fn draw(&mut self) {
        self.buffer.copy_from_slice(&self.dim);
        if let Some(Rect { x, y, w, h }) = self.selection {
            for row in y..y + h {
                let begin = (row * self.screen.w + x) as usize;
                let end = begin + w as usize;
                self.buffer[begin..end].copy_from_slice(&self.frozen[begin..end]);
                for col in 0..w {
                    if col < 2 || col >= w - 2 || row < y + 2 || row >= y + h - 2 {
                        self.buffer[begin + col as usize] = 0x4c8dff;
                    }
                }
            }
        }
    }
    fn crop(&self) -> Result<Option<Capture>> {
        if !self.accepted {
            return Ok(None);
        }
        let r = self.selection.ok_or_else(|| fail(()))?;
        let mut rgb = image::RgbImage::new(r.w as u32, r.h as u32);
        for (x, y, p) in rgb.enumerate_pixels_mut() {
            let pixel = self.frozen[((y as i32 + r.y) * self.screen.w + x as i32 + r.x) as usize];
            let [b, g, r, _] = pixel.to_le_bytes();
            *p = image::Rgb([r, g, b]);
        }
        let rgb = if r.w.max(r.h) > 2048 {
            image::imageops::thumbnail(&rgb, 2048, 2048)
        } else {
            rgb
        };
        let png = encode(&rgb, rgb.width(), rgb.height())?;
        Ok(Some(Capture {
            anchor: unsafe { Anchor::monitor(r.absolute(self.screen)) },
            png,
        }))
    }
}

// The window borrows a stack-owned Overlay only until DestroyWindow returns.
// End each mutable borrow before calling APIs that may dispatch nested messages.
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Overlay;
    if state.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let frame = &mut *state;
            frame.draw();
            let Rect { w, h, .. } = frame.screen;
            SetDIBitsToDevice(
                dc,
                0,
                0,
                w as u32,
                h as u32,
                0,
                0,
                0,
                h as u32,
                frame.buffer.as_ptr().cast(),
                &frame.info,
                DIB_RGB_COLORS,
            );
            let _ = EndPaint(hwnd, &ps);
        }
        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP => {
            let mut pt = POINT::default();
            if GetCursorPos(&mut pt).is_err() {
                return LRESULT(0);
            }
            let screen = (*state).screen;
            let point = (
                (pt.x - screen.x).clamp(0, screen.w),
                (pt.y - screen.y).clamp(0, screen.h),
            );
            if msg == WM_LBUTTONDOWN {
                (*state).start = Some(point);
                SetCapture(hwnd);
            } else if let Some(start) = (*state).start {
                let rect = Rect::between(start, point);
                (*state).selection = Some(rect);
                if msg == WM_LBUTTONUP {
                    (*state).start = None;
                    let _ = ReleaseCapture();
                    if rect.w >= 10 && rect.h >= 10 {
                        (*state).accepted = true;
                        PostQuitMessage(0);
                    } else {
                        (*state).selection = None;
                    }
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => PostQuitMessage(0),
        WM_RBUTTONDOWN | WM_CLOSE | WM_CANCELMODE => PostQuitMessage(0),
        WM_ACTIVATE if wp.0 & 0xffff == 0 => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}
pub fn select() -> Result<Option<Capture>> {
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut frame = Overlay::freeze()?;
        let module = GetModuleHandleW(None).map_err(fail)?;
        let class = w!("QSolver.Selection");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: module.into(),
            lpszClassName: class,
            hCursor: cursor()?,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let Rect { x, y, w, h } = frame.screen;
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class,
            w!("QSolver"),
            WS_POPUP,
            x,
            y,
            w,
            h,
            None,
            None,
            Some(module.into()),
            None,
        )
        .map_err(fail)?;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut frame as *mut Overlay) as isize);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = UpdateWindow(hwnd);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let _ = DestroyWindow(hwnd);
        frame.crop()
    }
}

fn parse(combo: &str) -> Result<(HOT_KEY_MODIFIERS, u32)> {
    let mut mods = MOD_NOREPEAT;
    let mut key = None;
    for part in combo.split('+') {
        let part = part.trim().to_ascii_uppercase();
        match part.as_str() {
            "CTRL" | "CONTROL" | "CMDORCTRL" | "COMMANDORCONTROL" => mods |= MOD_CONTROL,
            "SHIFT" => mods |= MOD_SHIFT,
            "ALT" => mods |= MOD_ALT,
            "WIN" | "SUPER" | "META" => mods |= MOD_WIN,
            _ if key.is_none() => {
                let v = match part.as_str() {
                    "SPACE" => 32,
                    "PRINTSCREEN" => 44,
                    "PAUSE" => 19,
                    "ENTER" => 13,
                    "TAB" => 9,
                    "ESCAPE" => 27,
                    "BACKSPACE" => 8,
                    "DELETE" => 46,
                    "INSERT" => 45,
                    "HOME" => 36,
                    "END" => 35,
                    "PAGEUP" => 33,
                    "PAGEDOWN" => 34,
                    "NUMPADADD" => 107,
                    "NUMPADSUBTRACT" => 109,
                    "NUMPADMULTIPLY" => 106,
                    "NUMPADDIVIDE" => 111,
                    "NUMPADDECIMAL" => 110,
                    "MINUS" => 189,
                    "EQUAL" => 187,
                    "COMMA" => 188,
                    "PERIOD" => 190,
                    "SLASH" => 191,
                    "SEMICOLON" => 186,
                    "QUOTE" => 222,
                    "BACKQUOTE" => 192,
                    "BRACKETLEFT" => 219,
                    "BRACKETRIGHT" => 221,
                    "BACKSLASH" => 220,
                    "CAPSLOCK" => 20,
                    "NUMLOCK" => 144,
                    "SCROLLLOCK" => 145,
                    k if k.len() == 7
                        && k.starts_with("NUMPAD")
                        && k.as_bytes()[6].is_ascii_digit() =>
                    {
                        96 + (k.as_bytes()[6] - b'0') as u32
                    }
                    "ARROWLEFT" => 37,
                    "ARROWUP" => 38,
                    "ARROWRIGHT" => 39,
                    "ARROWDOWN" => 40,
                    k if k.len() == 4
                        && k.starts_with("KEY")
                        && k.as_bytes()[3].is_ascii_alphabetic() =>
                    {
                        k.as_bytes()[3] as u32
                    }
                    k if k.len() == 6
                        && k.starts_with("DIGIT")
                        && k.as_bytes()[5].is_ascii_digit() =>
                    {
                        k.as_bytes()[5] as u32
                    }
                    k if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => {
                        k.as_bytes()[0] as u32
                    }
                    k => k
                        .strip_prefix('F')
                        .and_then(|n| n.parse::<u32>().ok())
                        .filter(|n| (1..=24).contains(n))
                        .map(|n| 111 + n)
                        .ok_or(err("hotkey_invalid"))?,
                };
                key = Some(v);
            }
            _ => return Err(err("hotkey_invalid")),
        }
    }
    Ok((mods, key.ok_or(err("hotkey_invalid"))?))
}

type Registration = (String, mpsc::Sender<Result>);
pub struct Hotkeys {
    sender: mpsc::Sender<Registration>,
    thread: u32,
}
impl Hotkeys {
    pub fn new(callback: impl Fn() + Send + 'static) -> Result<Self> {
        let (sender, receiver) = mpsc::channel::<Registration>();
        let (ready, thread_id) = mpsc::channel();
        thread::Builder::new()
            .name("hotkeys".into())
            .spawn(move || unsafe {
                let mut msg = MSG::default();
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                let _ = ready.send(windows::Win32::System::Threading::GetCurrentThreadId());
                let mut current = None;
                let mut id = 1;
                while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                    match msg.message {
                        WM_APP => {
                            if let Ok((combo, reply)) = receiver.try_recv() {
                                let result = parse(&combo).and_then(|(mods, vk)| {
                                    if current == Some((mods, vk)) {
                                        return Ok(());
                                    }
                                    let next = 3 - id;
                                    RegisterHotKey(None, next, mods, vk)
                                        .map_err(|_| err("hotkey_taken"))?;
                                    if current.is_some() {
                                        let _ = UnregisterHotKey(None, id);
                                    }
                                    current = Some((mods, vk));
                                    id = next;
                                    Ok(())
                                });
                                let _ = reply.send(result);
                            }
                        }
                        WM_HOTKEY if msg.wParam.0 == id as usize => callback(),
                        _ => {}
                    }
                }
            })
            .map_err(fail)?;
        Ok(Self {
            sender,
            thread: thread_id.recv().map_err(fail)?,
        })
    }
    pub fn register(&self, combo: &str) -> Result {
        let (tx, rx) = mpsc::channel();
        self.sender.send((combo.into(), tx)).map_err(fail)?;
        unsafe {
            PostThreadMessageW(self.thread, WM_APP, WPARAM(0), LPARAM(0)).map_err(fail)?;
        }
        rx.recv().map_err(fail)?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reverse_drag_and_mixed_dpi() {
        let local = Rect::between((910, 710), (100, 70));
        let screen = Rect {
            x: -2560,
            y: -1440,
            w: 4480,
            h: 2520,
        };
        let r = local.absolute(screen);
        assert_eq!((r.x, r.y, r.w, r.h), (-2460, -1370, 810, 640));
        let work = Rect {
            x: -2560,
            y: -1440,
            w: 2560,
            h: 1400,
        };
        let anchor = Anchor::new(r, work, 1.5);
        assert_eq!(
            anchor.place(100.),
            Rect {
                x: -2478,
                y: -733,
                w: 846,
                h: 150
            }
        );
        let lower = Anchor::new(
            Rect {
                x: -100,
                y: -150,
                w: 80,
                h: 90,
            },
            work,
            2.,
        );
        let small = lower.place(70.);
        let large = lower.place(999.);
        assert_eq!((small.x, small.w, large.h), (-784, 808, 840));
        assert_eq!(small.y + small.h, large.y + large.h);
        assert_eq!(Anchor::new(r, work, 1.).width, 620);
        assert_eq!(Anchor::new(work, work, 1.).place(500.).y, -1440);
    }

    #[test]
    fn capture_cursor_has_light_and_dark_parts() {
        for size in [32, 48, 64] {
            let pixels = cross(size);
            let at = |x: i32, y: i32| pixels[(y * size + x) as usize];
            let (centre, unit) = (size / 2, size / 32);
            assert_eq!(at(centre, centre), 0xffff_ffff);
            assert_eq!(at(centre + unit * 2, centre + unit * 6), 0xff10_1828);
            assert_eq!(at(0, 0), 0);
        }
        // The real cursor, not the system fallback.
        let system = unsafe { LoadCursorW(None, IDC_CROSS) }.unwrap();
        assert_ne!(cursor().unwrap(), system);
    }

    #[test]
    fn hotkey_parser_forms() {
        assert_eq!(
            parse("Ctrl+Shift+Q").unwrap(),
            (MOD_NOREPEAT | MOD_CONTROL | MOD_SHIFT, b'Q' as u32)
        );
        assert_eq!(
            parse("Alt+1").unwrap(),
            (MOD_NOREPEAT | MOD_ALT, b'1' as u32)
        );
        assert_eq!(parse("F9").unwrap(), (MOD_NOREPEAT, 120));
        assert_eq!(
            parse("Ctrl+ArrowUp").unwrap(),
            (MOD_NOREPEAT | MOD_CONTROL, 38)
        );
        assert_eq!(
            parse("Super+KeyQ").unwrap(),
            (MOD_NOREPEAT | MOD_WIN, b'Q' as u32)
        );
        assert_eq!(
            parse("Ctrl+Alt+Digit5").unwrap(),
            (MOD_NOREPEAT | MOD_CONTROL | MOD_ALT, b'5' as u32)
        );
        assert_eq!(
            parse("Shift+Space").unwrap(),
            (MOD_NOREPEAT | MOD_SHIFT, 32)
        );
        assert_eq!(
            parse("Ctrl+Numpad7").unwrap(),
            (MOD_NOREPEAT | MOD_CONTROL, 103)
        );
        assert_eq!(parse("").unwrap_err().code, "hotkey_invalid");
        assert_eq!(parse("Ctrl+").unwrap_err().code, "hotkey_invalid");
        assert_eq!(parse("Ctrl+A+B").unwrap_err().code, "hotkey_invalid");
        assert_eq!(parse("Ctrl+F25").unwrap_err().code, "hotkey_invalid");
        assert_eq!(parse("Ctrl+UnknownKey").unwrap_err().code, "hotkey_invalid");
    }

    #[test]
    fn test_image_is_valid_non_blank_png() {
        let png = test_image_png().unwrap();
        let img = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
            .unwrap()
            .to_rgb8();
        assert!(img.width() > 200 && img.height() > 60);
        let dark = img
            .pixels()
            .filter(|p| p[0] < 128 && p[1] < 128 && p[2] < 128)
            .count();
        let light = img
            .pixels()
            .filter(|p| p[0] > 200 && p[1] > 200 && p[2] > 200)
            .count();
        assert!(dark > 1000 && light > dark);
    }
}
