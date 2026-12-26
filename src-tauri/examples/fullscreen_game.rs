//! A stand-in game in exclusive Direct3D full screen, the way League's Fullscreen setting works.
//! It covers the main screen for a few seconds: cargo run --example fullscreen_game -- 12
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use windows::{core::{Interface, w}, Win32::{Foundation::*, Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dxgi::{*, Common::*}}, System::LibraryLoader::GetModuleHandleW, UI::{HiDpi::*, WindowsAndMessaging::*}}};
    unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, w, l) } }
    let secs: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(12);
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let inst = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: w!("RiotWindowClass"), ..Default::default() });
        let (cw, ch) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let h = CreateWindowExW(WS_EX_TOPMOST, w!("RiotWindowClass"), w!("Peel test game"), WS_POPUP | WS_VISIBLE, 0, 0, cw, ch, None, None, Some(inst.into()), None)?;
        let _ = SetForegroundWindow(h);
        let desc = DXGI_SWAP_CHAIN_DESC { BufferDesc: DXGI_MODE_DESC { Width: cw as u32, Height: ch as u32, Format: DXGI_FORMAT_R8G8B8A8_UNORM, ..Default::default() }, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, OutputWindow: h, Windowed: true.into(), SwapEffect: DXGI_SWAP_EFFECT_DISCARD, Flags: 0 };
        let (mut chain, mut dev, mut ctx): (Option<IDXGISwapChain>, Option<ID3D11Device>, Option<ID3D11DeviceContext>) = (None, None, None);
        D3D11CreateDeviceAndSwapChain(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_FLAG(0), None, D3D11_SDK_VERSION, Some(&desc), Some(&mut chain), Some(&mut dev), None, Some(&mut ctx))?;
        let (chain, dev, ctx) = (chain.unwrap(), dev.unwrap(), ctx.unwrap());
        println!("exclusive full screen: {:?}", chain.SetFullscreenState(true, None));
        chain.ResizeBuffers(0, 0, 0, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
        let back: ID3D11Texture2D = chain.GetBuffer(0)?;
        let mut view = None;
        dev.CreateRenderTargetView(&back.cast::<ID3D11Resource>()?, None, Some(&mut view))?;
        let (view, end) = (view.unwrap(), std::time::Instant::now() + std::time::Duration::from_secs(secs));
        let (mut frames, mut lost) = (0u32, 0u32);
        while std::time::Instant::now() < end {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
            ctx.ClearRenderTargetView(&view, &[0.10, 0.25, 0.16, 1.0]);
            let _ = chain.Present(1, DXGI_PRESENT(0));
            frames += 1;
            let mut full = windows::core::BOOL::default();
            if chain.GetFullscreenState(Some(&mut full), None).is_err() || !full.as_bool() || GetForegroundWindow() != h { lost += 1; }
        }
        println!("{frames} frames, {lost} of them without full screen or focus");
        let _ = chain.SetFullscreenState(false, None);
    }
    Ok(())
}
#[cfg(not(windows))]
fn main() {}
