//! A stand-in for the game window: three augment cards in League's own places, which come up after 3 seconds, get their middle one rerolled
//! after 6 and go after 10 (it prints when, in ms), and pieces of a real screenshot (tests/hud) with
//! the minimap and the items. After 8 seconds a health relic is taken, and the ward is used for 10 seconds. From 12 to 13 the scoreboard's timers for the relics are there: 1:14 and 0:33 on the blue side. Closes itself after the given number of seconds. A second and third number make it a smaller window. Run it from `src-tauri`.
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use peel_lib::vision::{Shot, decode};
    use std::{sync::OnceLock, time::Instant};
    use windows::{Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{HiDpi::*, WindowsAndMessaging::*}}, core::w};
    static START: OnceLock<Instant> = OnceLock::new();
    static STEP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    START.set(Instant::now()).unwrap();
    unsafe extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe {
            match m {
                WM_TIMER => { let _ = InvalidateRect(Some(h), None, false); let max = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(25);
                    if START.get().unwrap().elapsed().as_secs() > max { PostQuitMessage(0); } LRESULT(0) }
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let dc = BeginPaint(h, &mut ps);
                    let mut r = RECT::default(); let _ = GetClientRect(h, &mut r);
                    let (sw, sh) = (r.right, r.bottom);
                    let fill = |x: i32, y: i32, w: i32, hh: i32, c: u32| { let b = CreateSolidBrush(COLORREF(c)); FillRect(dc, &RECT { left: x, top: y, right: x + w, bottom: y + hh }, b); let _ = DeleteObject(b.into()); };
                    fill(0, 0, sw, sh, 0x3a2a1a);
                    SetBkMode(dc, TRANSPARENT);
                    let secs = START.get().unwrap().elapsed().as_secs_f64();
                    let text = |t: &str, cx: i32, y: i32, size: i32, c: u32| {
                        let f = CreateFontW(size, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Georgia"));
                        let old = SelectObject(dc, f.into()); SetTextColor(dc, COLORREF(c));
                        let mut u: Vec<u16> = t.encode_utf16().collect();
                        DrawTextW(dc, &mut u, &mut RECT { left: cx - sh * 12 / 100, top: y, right: cx + sh * 12 / 100, bottom: y + sh / 5 }, DT_CENTER | DT_WORDBREAK);
                        SelectObject(dc, old); let _ = DeleteObject(f.into()); };
                    for (i, (name, body)) in [("Courage of the Colossus", "Gain a Shield after Immobilizing or Grounding an enemy champion."), ("Goliath", "Become large, gaining Health and Adaptive Force."), ("Magic Missile", "Dealing Ability damage fires missiles at each enemy hit.")].iter().enumerate() {
                        if !(3.0..10.0).contains(&secs) { continue; }
                        let name = if i == 1 && secs > 6.0 { "Firebrand" } else { name };
                        let u = |v: i32| v * sh / 1200;
                        let cx = sw / 2 + (i as i32 - 1) * u(409);
                        fill(cx - u(178), u(237), u(356), u(586), 0x20180f);
                        text(name, cx, u(500), u(27), 0xd0e8f0);
                        text(body, cx, u(585), u(18), 0xa0a0a0);
                    }
                    let step = [3.0, 6.0, 10.0].iter().filter(|s| secs > **s).count();
                    if STEP.swap(step, std::sync::atomic::Ordering::Relaxed) != step { println!("{} {}", ["", "cards", "reroll", "gone"][step], std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()); }
                    let put = |s: &Shot, x: i32, y: i32, z: i32| {
                        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: s.w as i32, biHeight: -(s.h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                        let at = |v: i32, all: i32, of: i32| (v as i64 * all as i64 / of as i64) as i32;
                        SetStretchBltMode(dc, HALFTONE);
                        StretchDIBits(dc, at(x, sw, 3840), at(y, sh, 2160), at(s.w as i32 * z, sw, 3840), at(s.h as i32 * z, sh, 2160), 0, 0, s.w as i32, s.h as i32, Some(s.px.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY);
                    };
                    let pic = |n: &str| decode(&std::fs::read(format!("tests/hud/{n}.png")).unwrap()).unwrap();
                    let mut s = pic("minimap");
                    if secs > 8.0 { for y in 0..13 { for x in 0..13 { let (i, j) = (((258 + y) * s.w + 403 + x) * 4, ((255 * s.w) + 402) * 4); s.px.copy_within(j..j + 3, i); } } }
                    put(&s, 3200, 1600, 1);
                    let (mut s, ward) = (pic("items"), pic("3340"));
                    for y in 0..48 { for x in 0..48 { for k in 0..3 { s.px[((147 + y) * s.w + 422 + x) * 4 + k] = (ward.px[(y * 64 / 48 * ward.w + x * 64 / 48) * 4 + k] as f64 * if (8.0..18.0).contains(&secs) { 0.4 } else { 1.0 }) as u8; } } }
                    put(&s, 1920, 1840, 1);
                    if (12.0..13.0).contains(&secs) { put(&pic("board"), 1574, 0, 2); }
                    let _ = EndPaint(h, &ps); LRESULT(0)
                }
                _ => DefWindowProcW(h, m, wp, lp),
            }
        }
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let inst = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: w!("RiotWindowClass"), ..Default::default() });
        let size = |n: usize, all: i32| std::env::args().nth(n).and_then(|s| s.parse().ok()).unwrap_or(all);
        let (cw, ch) = (size(2, GetSystemMetrics(SM_CXSCREEN)), size(3, GetSystemMetrics(SM_CYSCREEN)));
        let h = CreateWindowExW(WINDOW_EX_STYLE::default(), w!("RiotWindowClass"), w!("Peel test game"), WS_POPUP | WS_VISIBLE, 0, 0, cw, ch, None, None, Some(inst.into()), None)?;
        let _ = SetForegroundWindow(h);
        SetTimer(Some(h), 1, 50, None);
        println!("{cw}x{ch} front: {}", GetForegroundWindow() == h);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
    }
    Ok(())
}
#[cfg(not(windows))]
fn main() {}
