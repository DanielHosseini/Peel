//! A stand-in for League's own window in ARAM champion select: ten places for the bench, three cards, and the two summoner spells with the menu that opens above them, where the real client has them.
//! After 8 seconds it moves, as if you dragged it. Closes itself after the given number of seconds. The second number is its width, and a 1 after that keeps it above your other windows.
//! It only shows where the marks land. What is on the cards comes from a pretend client.
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use std::{sync::OnceLock, time::Instant};
    use windows::{Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{HiDpi::*, WindowsAndMessaging::*}}, core::w};
    static START: OnceLock<Instant> = OnceLock::new();
    START.set(Instant::now()).unwrap();
    fn arg(n: usize, or: i32) -> i32 { std::env::args().nth(n).and_then(|s| s.parse().ok()).unwrap_or(or) }
    unsafe extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe {
            match m {
                WM_TIMER => {
                    let secs = START.get().unwrap().elapsed().as_secs() as i32;
                    if secs == 8 { let _ = SetWindowPos(h, None, 260, 180, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
                    if secs > arg(1, 25) { PostQuitMessage(0); }
                    LRESULT(0)
                }
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let dc = BeginPaint(h, &mut ps);
                    let mut r = RECT::default(); let _ = GetClientRect(h, &mut r);
                    // In the client's own pixels, as in Marks.svelte.
                    let fill = |x: f64, y: f64, w: f64, hh: f64, c: u32| { let u = r.right as f64 / 1280.0; let b = CreateSolidBrush(COLORREF(c)); FillRect(dc, &RECT { left: (x * u).round() as i32, top: (y * u).round() as i32, right: ((x + w) * u).round() as i32, bottom: ((y + hh) * u).round() as i32 }, b); let _ = DeleteObject(b.into()); };
                    fill(0.0, 0.0, 1280.0, 720.0, 0x2a1c10);
                    for i in 0..10 { fill(351.5 + 58.667 * i as f64, 11.0, 50.0, 50.0, 0x806040); }
                    for x in [324.0, 540.0, 756.0] { fill(x, 181.0, 200.0, 300.0, 0x604830); }
                    fill(633.0, 215.0, 270.0, 430.0, 0x352818);
                    for x in [726.0, 773.0] { fill(x, 667.0, 37.0, 37.0, 0x40a0c0); }
                    let _ = EndPaint(h, &ps); LRESULT(0)
                }
                _ => DefWindowProcW(h, m, wp, lp),
            }
        }
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let inst = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: w!("RCLIENT"), ..Default::default() });
        let width = arg(2, 1280);
        let h = CreateWindowExW(if arg(3, 0) > 0 { WS_EX_TOPMOST } else { WINDOW_EX_STYLE::default() }, w!("RCLIENT"), w!("League of Legends"), WS_POPUP | WS_VISIBLE, 120, 90, width, width * 9 / 16, None, None, Some(inst.into()), None)?;
        SetTimer(Some(h), 1, 400, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
    }
    Ok(())
}
#[cfg(not(windows))]
fn main() {}
