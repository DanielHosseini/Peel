//! A Mac: where League is, how the overlay lies over it, and the picture of the game. Places are in points, from the top left of the main screen,
//! so they are the same on every screen, sharp or not. macOS gives out places freely, but a picture only with your permission (`sight`).
use crate::vision::{Rect, Shot, Word};

/// A window in the list macOS keeps, front to back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pane { pub pid: i32, /** how high it lies: 0 is usual */ pub level: i32, pub at: Rect }

/// The Dock and everything of the system's own starts here. None of it covers League for long.
const DOCK: i32 = 20;
const TITLE_BAR: i32 = 28;

/// The largest window of a program.
pub fn largest(panes: &[Pane], pid: i32) -> Option<usize> { (0..panes.len()).filter(|i| panes[*i].pid == pid).max_by_key(|i| panes[*i].at.w as i64 * panes[*i].at.h as i64) }

/// The part of the game's window that shows the game. In Fullscreen and Borderless League raises its window and fills the screen, so that is all of it.
/// In Windowed it is a usual one with a title bar. A window that fills the screen has none either. Beside a camera notch it can start a little lower.
pub fn picture(game: &Pane, screens: &[Rect]) -> Rect {
    let r = game.at;
    let fills = screens.iter().any(|s| r.x == s.x && r.w == s.w && r.y + r.h == s.y + s.h && (0..=40).contains(&(r.y - s.y)));
    if game.level != 0 || fills || r.h <= TITLE_BAR { r } else { Rect { y: r.y + TITLE_BAR, h: r.h - TITLE_BAR, ..r } }
}

/// Whether these places of a window, as parts of it, can be seen. `above` is what lies in front of it.
pub fn in_sight(at: Rect, above: &[Pane], places: &[(f64, f64)]) -> bool {
    let over = |r: &Rect, x: i32, y: i32| (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y);
    // Our own overlay lies far above the Dock, so it doesn't count.
    places.iter().all(|(x, y)| !above.iter().any(|p| p.level < DOCK && over(&p.at, at.x + (at.w as f64 * x) as i32, at.y + (at.h as f64 * y) as i32)))
}

/// The screen that has the middle of this place.
pub fn screen_of(r: Rect, screens: &[Rect]) -> Option<usize> {
    let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
    screens.iter().position(|s| (s.x..s.x + s.w).contains(&x) && (s.y..s.y + s.h).contains(&y))
}

/// The part of `r` that lies on this screen.
pub fn overlap(r: Rect, s: Rect) -> Option<Rect> {
    let (x, y) = (r.x.max(s.x), r.y.max(s.y));
    let (w, h) = ((r.x + r.w).min(s.x + s.w) - x, (r.y + r.h).min(s.y + s.h) - y);
    (w > 0 && h > 0).then_some(Rect { x, y, w, h })
}
/// A part of a picture, made `ow` by `oh` pixels large. `from` is its place there in pixels (from the left, from the top, wide, high), and a line takes `row` bytes. Beyond the edge it is black.
pub fn cut(px: &[u8], row: usize, (w, h): (usize, usize), from: (f64, f64, f64, f64), (ow, oh): (usize, usize)) -> Shot {
    // Which old pixels make a new one, and how much each counts. It is at least the size of one old pixel, so a larger picture gets no hard steps.
    let parts = |start: f64, long: f64, n: usize, max: usize| -> Vec<(usize, Vec<f32>)> { (0..n).map(|i| {
        let step = long / n as f64;
        let (mid, half) = (start + (i as f64 + 0.5) * step, step.max(1.0) / 2.0);
        if mid < 0.0 || mid >= max as f64 { return (0, vec![]); }
        let (a, b) = ((mid - half).max(0.0), (mid + half).min(max as f64));
        (a as usize, (a as usize..b.ceil() as usize).map(|p| ((b.min(p as f64 + 1.0) - a.max(p as f64)) / (b - a)) as f32).collect())
    }).collect() };
    let (across, down) = (parts(from.0, from.2, ow, w), parts(from.1, from.3, oh, h));
    let mut out = vec![0u8; ow * oh * 4];
    for (line, (y, high)) in out.chunks_exact_mut((ow * 4).max(1)).zip(&down) { for (p, (x, wide)) in line.chunks_exact_mut(4).zip(&across) {
        let mut sum = [0.5f32; 3];
        for (j, v) in high.iter().enumerate() { for (i, u) in wide.iter().enumerate() { let at = (y + j) * row + (x + i) * 4; for k in 0..3 { sum[k] += px[at + k] as f32 * u * v; } } }
        for k in 0..3 { p[k] = sum[k] as u8; }
    } }
    Shot { w: ow, h: oh, px: out }
}

/// The words of a line, and where each begins and how long it is. macOS counts in halves of a character here, as Windows does.
pub fn split(line: &str) -> Vec<(String, usize, usize)> {
    let (mut words, mut at): (Vec<(String, usize, usize)>, usize) = (vec![], 0);
    let mut open = false;
    for c in line.chars() {
        if c.is_whitespace() { open = false; } else {
            if !open { words.push((String::new(), at, 0)); open = true; }
            if let Some(w) = words.last_mut() { w.0.push(c); w.2 += c.len_utf16(); }
        }
        at += c.len_utf16();
    }
    words
}
/// macOS gives places in a picture as parts of it, and from the bottom left.
pub fn upright(text: String, (x, y, w, h): (f64, f64, f64, f64), wide: f64, high: f64) -> Word { Word { text, x: x * wide, y: (1.0 - y - h) * high, w: w * wide, h: h * high } }

#[cfg(target_os = "macos")]
mod os {
    use super::*;
    use block2::RcBlock;
    use objc2::{AnyThread, DefinedClass, define_class, msg_send, rc::{Retained, autoreleasepool}, runtime::{NSObject, NSObjectProtocol, ProtocolObject}};
    use objc2_app_kit::{NSRunningApplication, NSWindow, NSWindowCollectionBehavior, NSWorkspace};
    use objc2_core_foundation::{CFArray, CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize};
    use objc2_core_graphics::*;
    use objc2_core_media::{CMSampleBuffer, CMTime};
    use objc2_core_video::{CVPixelBuffer, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight, CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress, kCVPixelFormatType_32BGRA};
    use objc2_foundation::{NSActivityOptions, NSArray, NSDictionary, NSError, NSProcessInfo, NSRange, NSString};
    use objc2_screen_capture_kit::{SCContentFilter, SCShareableContent, SCStream, SCStreamConfiguration, SCStreamDelegate, SCStreamOutput, SCStreamOutputType};
    use objc2_vision::{VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel};
    use std::{sync::Mutex, time::{Duration, Instant}};

    // The game and the client are two programs, and both are called "League of Legends".
    const GAME: &str = "com.riotgames.LeagueofLegends.GameClient";
    const CLIENT: &str = "com.riotgames.LeagueofLegends.LeagueClientUx";

    fn rect(r: CGRect) -> Rect { let v = |x: f64| x.round() as i32; Rect { x: v(r.origin.x), y: v(r.origin.y), w: v(r.size.width), h: v(r.size.height) } }
    fn running(id: &str) -> Option<i32> { Some(NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(id)).firstObject()?.processIdentifier()) }

    /// Every window that is on screen now.
    fn panes() -> Vec<Pane> {
        let Some(list) = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements, kCGNullWindowID) else { return vec![] };
        // Apple promises a list of dictionaries with text as keys.
        let list = unsafe { &*(&*list as *const CFArray as *const CFArray<CFDictionary<CFString, CFType>>) };
        list.iter().filter_map(|w| {
            let (pid, level, alpha, bounds) = unsafe { (kCGWindowOwnerPID, kCGWindowLayer, kCGWindowAlpha, kCGWindowBounds) };
            let number = |k: &CFString| w.get(k)?.downcast::<CFNumber>().ok();
            if number(alpha).and_then(|a| a.as_f64()) == Some(0.0) { return None; }
            let place = w.get(bounds)?.downcast::<CFDictionary>().ok()?;
            let mut at = CGRect::default();
            unsafe { CGRectMakeWithDictionaryRepresentation(Some(&place), &mut at) }.then_some(())?;
            Some(Pane { pid: number(pid)?.as_i32()?, level: number(level)?.as_i32()?, at: rect(at) })
        }).collect()
    }
    fn displays() -> Vec<(u32, Rect)> {
        let (mut ids, mut n) = ([0u32; 16], 0u32);
        unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut n) };
        ids[..(n as usize).min(16)].iter().map(|id| (*id, rect(CGDisplayBounds(*id)))).collect()
    }
    fn screens() -> Vec<Rect> { displays().into_iter().map(|d| d.1).collect() }
    /// How many pixels of the screen below `r` make one point: 2 on a sharp one.
    pub fn sharpness(r: Rect) -> f64 {
        let all = displays();
        let Some(i) = screen_of(r, &all.iter().map(|d| d.1).collect::<Vec<_>>()) else { return 1.0 };
        let mode = CGDisplayCopyDisplayMode(all[i].0);
        let (points, pixels) = (CGDisplayMode::width(mode.as_deref()), CGDisplayMode::pixel_width(mode.as_deref()));
        if points > 0 && pixels > points { pixels as f64 / points as f64 } else { 1.0 }
    }
    /// Whether the game runs, also without a window that can be seen.
    pub fn game_open() -> bool { autoreleasepool(|_| running(GAME).is_some()) }

    /// Where the game is drawn on screen, and whether it is the program in front.
    pub fn game_window() -> Option<(Rect, bool)> {
        autoreleasepool(|_| {
            let pid = running(GAME)?;
            let all = panes();
            let front = NSWorkspace::sharedWorkspace().frontmostApplication().is_some_and(|a| a.processIdentifier() == pid);
            let game = &all[largest(&all, pid)?];
            *SEEN.lock().unwrap() = Some((pid, game.at));
            Some((picture(game, &screens()), front))
        })
    }
    /// Where League's own window is, and whether these `places` in it can be seen. It has no title bar.
    pub fn client_window(places: &[(f64, f64)]) -> Option<(Rect, bool)> {
        autoreleasepool(|_| {
            let (pid, all) = (running(CLIENT)?, panes());
            let i = largest(&all, pid)?;
            Some((all[i].at, in_sight(all[i].at, &all[..i], places)))
        })
    }
    /// Lay the overlay over this place and show it, without taking the keyboard or mouse from the game. Only on the main thread.
    /// League lies at level 1000 in Borderless and at the shielding level in Fullscreen, so one above that is over both.
    pub fn lay_over(window: *mut core::ffi::c_void, r: Rect) {
        let Some(w) = (unsafe { (window as *const NSWindow).as_ref() }) else { return };
        // Here windows are placed from the bottom of the main screen.
        let bottom = CGDisplayBounds(CGMainDisplayID()).size.height - (r.y + r.h) as f64;
        w.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle);
        w.setLevel(CGShieldingWindowLevel() as isize + 1);
        w.setIgnoresMouseEvents(true);
        // Hiding Peel with Command + H is about its own window.
        w.setCanHide(false);
        w.setFrame_display(CGRect::new(CGPoint::new(r.x as f64, bottom), CGSize::new(r.w as f64, r.h as f64)), true);
        w.orderFrontRegardless();
    }

    // ---- Looking at the game ----

    /// A game's program and its whole window. Number 0 is no game but the main screen, for `glance`.
    type Game = (i32, Rect);
    /// The one that was last seen.
    static SEEN: Mutex<Option<Game>> = Mutex::new(None);
    /// The picture that macOS keeps sending, one for everyone who looks. It shows the game and nothing else: not our own overlay, and no window that lies over it.
    /// Taking a screenshot for every look would be thousands in a game. macOS isn't made for that, and it has logged people out over fewer (`lwouis/alt-tab-macos` 5786, 6025).
    struct Feed { live: Option<Live>, last: Option<Frame>, /** when macOS may be asked again */ next: Option<Instant>, /** when somebody last looked */ used: Option<Instant>, /** you said no to macOS or stopped it in the menu bar, so not again for this one */ barred: Option<i32> }
    static FEED: Mutex<Feed> = Mutex::new(Feed { live: None, last: None, next: None, used: None, barred: None });
    struct Live { game: Game, stream: Retained<SCStream>, /** macOS only borrows it */ _eye: Retained<Eye> }
    #[derive(Clone)]
    struct Frame { image: CFRetained<CVPixelBuffer>, game: Game, /** what it shows, in points */ at: Rect, came: Instant }
    // Any thread may use these. A picture that has been sent never changes again.
    unsafe impl Send for Live {}
    unsafe impl Send for Frame {}
    /// While macOS hasn't answered it may be waiting for you, so it is given time. After an answer it is asked again sooner.
    const PATIENCE: Duration = Duration::from_secs(120);
    const AGAIN: Duration = Duration::from_secs(3);

    /// What keeps Peel from seeing the game: nothing, or your permission.
    pub fn sight() -> &'static str { if CGPreflightScreenCaptureAccess() && FEED.lock().unwrap().barred != Some(0) { "" } else { "ask" } }
    /// Asks for that permission. macOS puts its question only once, and after that only its settings help.
    pub fn ask() { CGRequestScreenCaptureAccess(); }
    /// From version 15 on, macOS asks once more as soon as an app really looks, and again every month or so. In a game that question would lie behind League and take the keyboard.
    /// So Peel looks once while no game runs, at a tiny picture that it throws away.
    pub fn glance() {
        static LAST: Mutex<Option<Instant>> = Mutex::new(None);
        if !CGPreflightScreenCaptureAccess() || game_open() { return; }
        { let mut last = LAST.lock().unwrap(); if last.is_some_and(|t| t.elapsed().as_secs() < 3600) { return; } *last = Some(Instant::now()); }
        // Once you have said no, only the next start asks again.
        { let mut f = FEED.lock().unwrap(); if f.barred == Some(0) { return; } f.used = Some(Instant::now()); }
        open((0, Rect::default()));
    }

    define_class!(
        /// Takes what macOS sends. It knows which game that is, and which part of the screen.
        #[unsafe(super(NSObject))]
        #[ivars = (Game, Rect)]
        struct Eye;
        unsafe impl NSObjectProtocol for Eye {}
        unsafe impl SCStreamOutput for Eye {
            #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
            fn sent(&self, _: &SCStream, what: &CMSampleBuffer, _: SCStreamOutputType) {
                let (game, at) = *self.ivars();
                let image = unsafe { what.image_buffer() };
                let mut f = FEED.lock().unwrap();
                if !f.live.as_ref().is_some_and(|l| l.game == game) { return; }
                match image {
                    Some(image) => f.last = Some(Frame { image, game, at, came: Instant::now() }),
                    // Without a picture nothing has changed since the last one.
                    None => if let Some(l) = &mut f.last { l.came = Instant::now(); }
                }
            }
        }
        unsafe impl SCStreamDelegate for Eye {
            #[unsafe(method(stream:didStopWithError:))]
            fn stopped(&self, stream: &SCStream, why: &NSError) { answered(stream, self.ivars().0, Some(why)); }
        }
    );

    /// Asks macOS to send this game's picture. That comes by itself some time later, so nobody ever has to wait here, or the overlay would stay over other windows for that long.
    fn open(game: Game) {
        let old = {
            let mut f = FEED.lock().unwrap();
            // Without the permission macOS would put its question in the middle of a game.
            if f.next.is_some_and(|t| Instant::now() < t) || f.barred.is_some_and(|b| b == game.0 || b == 0) || !CGPreflightScreenCaptureAccess() { return; }
            f.next = Some(Instant::now() + PATIENCE);
            f.last = None;
            f.live.take()
        };
        stop(old);
        let found = RcBlock::new(move |all: *mut SCShareableContent, _: *mut NSError| {
            let live = unsafe { all.as_ref() }.and_then(|all| aim(all, game));
            let mut f = FEED.lock().unwrap();
            let Some(live) = live.filter(|_| f.used.is_some()) else { f.next = Some(Instant::now() + AGAIN); return };
            let stream = live.stream.clone();
            f.live = Some(live);
            drop(f);
            let same = stream.clone();
            let started = RcBlock::new(move |why: *mut NSError| answered(&same, game, unsafe { why.as_ref() }));
            unsafe { stream.startCaptureWithCompletionHandler(Some(&started)) };
        });
        unsafe { SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(true, true, &found) };
    }
    /// A picture of the game alone, as sharp as its screen, up to 15 times a second.
    fn aim(all: &SCShareableContent, game: Game) -> Option<Live> {
        unsafe {
            let displays = all.displays().to_vec();
            let conf = SCStreamConfiguration::new();
            let (filter, at) = if game.0 == 0 {
                conf.setWidth(16); conf.setHeight(16);
                (SCContentFilter::initWithDisplay_excludingWindows(SCContentFilter::alloc(), displays.first()?, &NSArray::new()), Rect::default())
            } else {
                let screens: Vec<Rect> = displays.iter().map(|d| rect(d.frame())).collect();
                let i = screen_of(game.1, &screens)?;
                let (s, at) = (screens[i], overlap(game.1, screens[i])?);
                let app = all.applications().to_vec().into_iter().find(|a| a.processID() == game.0)?;
                let sharp = sharpness(at);
                conf.setSourceRect(CGRect::new(CGPoint::new((at.x - s.x) as f64, (at.y - s.y) as f64), CGSize::new(at.w as f64, at.h as f64)));
                conf.setWidth((at.w as f64 * sharp).round() as usize);
                conf.setHeight((at.h as f64 * sharp).round() as usize);
                (SCContentFilter::initWithDisplay_includingApplications_exceptingWindows(SCContentFilter::alloc(), &displays[i], &NSArray::from_retained_slice(&[app]), &NSArray::new()), at)
            };
            conf.setMinimumFrameInterval(CMTime::new(1, 15));
            conf.setPixelFormat(kCVPixelFormatType_32BGRA);
            // The colours a Windows screen has. A Mac's own screen has stronger ones, and relics are found by their green.
            conf.setColorSpaceName(kCGColorSpaceSRGB);
            conf.setShowsCursor(false);
            let eye = Eye::alloc().set_ivars((game, at));
            let eye: Retained<Eye> = msg_send![super(eye), init];
            let stream = SCStream::initWithFilter_configuration_delegate(SCStream::alloc(), &filter, &conf, Some(ProtocolObject::from_ref(&*eye)));
            stream.addStreamOutput_type_sampleHandlerQueue_error(ProtocolObject::from_ref(&*eye), SCStreamOutputType::Screen, None).ok()?;
            Some(Live { game, stream, _eye: eye })
        }
    }
    /// macOS has started to send, or won't, or has stopped.
    fn answered(stream: &SCStream, game: Game, why: Option<&NSError>) {
        let old = {
            let mut f = FEED.lock().unwrap();
            if !f.live.as_ref().is_some_and(|l| &*l.stream == stream) { if why.is_none() { drop(f); unsafe { stream.stopCaptureWithCompletionHandler(None) }; } return; }
            f.next = Some(Instant::now() + AGAIN);
            let Some(why) = why else { return };
            // You said no, or stopped it in the menu bar.
            if [-3801, -3817].contains(&why.code()) { f.barred = Some(game.0); }
            f.last = None;
            f.live.take()
        };
        drop(old);
    }
    fn stop(live: Option<Live>) { if let Some(l) = live { unsafe { l.stream.stopCaptureWithCompletionHandler(None) }; } }
    /// Ends the sending when nobody has looked for a while: the game is over, or another window is in front.
    pub fn rest() {
        let old = { let mut f = FEED.lock().unwrap(); if f.used.is_none_or(|t| t.elapsed().as_secs() < 10) { return; } (f.used, f.last) = (None, None); f.live.take() };
        autoreleasepool(|_| stop(old));
    }
    /// Part of the game as a picture `out_w` pixels wide. `r` is in points. None until macOS sends something.
    pub fn grab(r: Rect, out_w: i32) -> Option<Shot> {
        let (w, h) = (out_w.max(1), (r.h as i64 * out_w as i64 / r.w.max(1) as i64).max(1) as i32);
        let game = (*SEEN.lock().unwrap())?;
        let last = { let mut f = FEED.lock().unwrap(); f.used = Some(Instant::now()); f.last.clone().filter(|l| l.game == game && l.came.elapsed() < AGAIN) };
        let Some(Frame { image, at, .. }) = last else { autoreleasepool(|_| open(game)); return None };
        let (iw, ih, row) = (CVPixelBufferGetWidth(&image), CVPixelBufferGetHeight(&image), CVPixelBufferGetBytesPerRow(&image));
        if iw == 0 || ih == 0 || row < iw * 4 { return None; }
        let (kx, ky) = (iw as f64 / at.w as f64, ih as f64 / at.h as f64);
        let from = ((r.x - at.x) as f64 * kx, (r.y - at.y) as f64 * ky, r.w as f64 * kx, r.h as f64 * ky);
        unsafe {
            if CVPixelBufferLockBaseAddress(&image, CVPixelBufferLockFlags::ReadOnly) != 0 { return None; }
            let px = CVPixelBufferGetBaseAddress(&image).cast::<u8>();
            let shot = (!px.is_null()).then(|| cut(std::slice::from_raw_parts(px, row * ih), row, (iw, ih), from, (w as usize, h as usize)));
            CVPixelBufferUnlockBaseAddress(&image, CVPixelBufferLockFlags::ReadOnly);
            shot
        }
    }
    /// Opens Peel again once this one has closed, as a new permission only counts from then on. macOS itself has to open it, or the permission wouldn't be Peel's.
    pub fn reopen(show: bool) -> bool {
        use std::os::unix::process::CommandExt;
        let Some(app) = std::env::current_exe().ok().and_then(|p| Some(p.ancestors().nth(3)?.to_path_buf())).filter(|p| p.extension().is_some_and(|e| e == "app")) else { return false };
        // In a group of its own, or macOS would end it together with a Peel that started with your Mac.
        std::process::Command::new("/bin/sh").args(["-c", "while kill -0 \"$0\" 2>/dev/null; do sleep 0.2; done; open \"$@\"", &std::process::id().to_string()]).arg(app).args(if show { &[][..] } else { &["--args", crate::startup::QUIET] }).process_group(0).spawn().is_ok()
    }

    /// A drawing over these pixels, in the same order as on Windows: blue, green, red and one unused, from the top down.
    fn canvas(px: &mut [u8], w: usize, h: usize) -> Option<CFRetained<CGContext>> {
        if px.len() != w * h * 4 { return None; }
        let colours = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
        unsafe { CGBitmapContextCreate(px.as_mut_ptr().cast(), w, h, 8, w * 4, Some(&colours), CGImageAlphaInfo::NoneSkipFirst.0 | CGImageByteOrderInfo::Order32Little.0) }
    }
    fn paint(image: &CGImage, w: usize, h: usize) -> Option<Shot> {
        let mut px = vec![0u8; w * h * 4];
        CGContext::draw_image(Some(&*canvas(&mut px, w, h)?), CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w as f64, h as f64)), Some(image));
        Some(Shot { w, h, px })
    }
    /// A small PNG file as pixels. A downloaded file could claim to be enormous.
    pub fn decode(file: &[u8]) -> Result<Shot, String> {
        let image = CGDataProvider::with_cf_data(Some(&CFData::from_bytes(file))).and_then(|p| unsafe { CGImage::with_png_data_provider(Some(&p), std::ptr::null(), false, CGColorRenderingIntent::RenderingIntentDefault) }).ok_or("not a picture")?;
        let (w, h) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)));
        if w.max(h) > 1024 { return Err("too large".into()); }
        paint(&image, w, h).ok_or("not a picture".into())
    }
    /// The text recognition that is part of macOS. Runs on this Mac only.
    pub fn read_words(s: &Shot) -> Result<Vec<Word>, String> {
        autoreleasepool(|_| {
            let mut px = s.px.clone();
            let image = canvas(&mut px, s.w, s.h).and_then(|c| CGBitmapContextCreateImage(Some(&c))).ok_or("no picture")?;
            let ask = VNRecognizeTextRequest::new();
            ask.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
            ask.setRecognitionLanguages(&NSArray::from_retained_slice(&[NSString::from_str("en-US")]));
            // It would turn the made-up words of a game into usual ones.
            ask.setUsesLanguageCorrection(false);
            let handler = unsafe { VNImageRequestHandler::initWithCGImage_options(VNImageRequestHandler::alloc(), &image, &NSDictionary::new()) };
            let asked: &VNRequest = &ask;
            handler.performRequests_error(&NSArray::from_slice(&[asked])).map_err(|e| e.to_string())?;
            let mut out = vec![];
            for line in ask.results().map(|r| r.to_vec()).unwrap_or_default() {
                let Some(best) = line.topCandidates(1).firstObject() else { continue };
                for (text, at, len) in split(&best.string().to_string()) {
                    let Ok(place) = (unsafe { best.boundingBoxForRange_error(NSRange::new(at, len)) }) else { continue };
                    let b = unsafe { place.boundingBox() };
                    out.push(upright(text, (b.origin.x, b.origin.y, b.size.width, b.size.height), s.w as f64, s.h as f64));
                }
            }
            Ok(out)
        })
    }
    /// Whether Space is held down now. Other apps do this without any permission, and if macOS doesn't allow it, nothing happens.
    pub fn space_down() -> bool { CGEventSource::key_state(CGEventSourceStateID::CombinedSessionState, 49) }

    /// macOS slows down a program without a window in sight, and then it would notice a game seconds too late. Your Mac can still go to sleep.
    pub fn stay_awake() {
        std::mem::forget(NSProcessInfo::processInfo().beginActivityWithOptions_reason(NSActivityOptions::UserInitiatedAllowingIdleSystemSleep, &NSString::from_str("Waiting for your game")));
    }
}
#[cfg(target_os = "macos")]
pub use os::*;
