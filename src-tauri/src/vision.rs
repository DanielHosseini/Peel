//! Reads the picture on your screen, the same thing you see. No game memory, no injection.
use crate::statics::Augment;

#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize)]
pub struct Rect { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
/// Pixels as BGRA rows, top to bottom.
pub struct Shot { pub w: usize, pub h: usize, pub px: Vec<u8> }
#[derive(Debug, Clone)]
pub struct Word { pub text: String, pub x: f64, pub y: f64, pub w: f64, pub h: f64 }

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Offer { pub id: i64, /** middle of the card, from the middle of the screen */ pub x: f64, /** top of its name */ pub y: f64 }

/// Letters and digits only. Text recognition mixes up l, I and 1, and o and 0, so those count as the same.
fn norm(t: &str) -> String { t.to_lowercase().chars().filter(|c| c.is_alphanumeric()).map(|c| match c { 'i' | '1' => 'l', '0' => 'o', c => c }).collect() }

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0]; row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() { let cur = row[j + 1]; row[j + 1] = (prev + (ca != *cb) as usize).min(cur + 1).min(row[j] + 1); prev = cur; }
    }
    row[b.len()]
}

/// Find augment names among the words on screen, with places in League's units (see `UNITS`). Names may wrap over two lines inside a card, and
/// text recognition may misread a letter. One name alone is not an offer, unless it's in the place of a card and something is written on the other two as well.
pub fn find_offers(words: &[Word], known: &[Augment]) -> Vec<Offer> {
    // Words close together on one line form a phrase. Going left to right and comparing middles keeps
    // short words such as "of" on the line they belong to.
    let mut ws: Vec<&Word> = words.iter().collect();
    ws.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut phrases: Vec<Word> = vec![];
    for x in ws {
        let near = |p: &Word| { let tall = p.h.max(x.h); ((p.y + p.h / 2.0) - (x.y + x.h / 2.0)).abs() < tall * 0.5 && (-tall * 0.5..tall * 1.1).contains(&(x.x - (p.x + p.w))) };
        if let Some(p) = phrases.iter_mut().find(|p| near(p)) {
            let (top, end) = (p.y.min(x.y), (p.y + p.h).max(x.y + x.h));
            p.text = format!("{} {}", p.text, x.text); p.w = x.x + x.w - p.x; p.y = top; p.h = end - top;
        } else { phrases.push(x.clone()); }
    }
    // The card itself does not always say "Quest: " where the game's list does.
    let bare = |t: &str| { let n = norm(t); n.strip_prefix("quest").filter(|r| r.len() >= 4).map(String::from).unwrap_or(n) };
    let mut names: Vec<(String, i64)> = vec![];
    for a in known { let n = bare(&a.name); if n.len() >= 4 && !names.iter().any(|x| x.0 == n) { names.push((n, a.id)); } }
    let test = |t: &str| -> Option<(i64, usize)> {
        let n = bare(t);
        names.iter().filter(|(k, _)| k.len().abs_diff(n.len()) <= 2).map(|(k, id)| (*id, distance(k, &n), k.len()))
            .filter(|(_, d, len)| *d <= len / 7).min_by_key(|x| x.1).map(|x| (x.0, x.1))
    };
    let mut hits: Vec<(usize, Offer)> = vec![];
    for p in &phrases {
        let mid = p.x + p.w / 2.0;
        let below = phrases.iter().find(|q| q.y > p.y + p.h * 0.5 && q.y - p.y < p.h * 2.2 && (q.x + q.w / 2.0 - mid).abs() < 64.0);
        let two = below.and_then(|q| test(&format!("{} {}", p.text, q.text)));
        if let Some((id, d)) = two.or_else(|| test(&p.text)) { hits.push((d, Offer { id, x: mid, y: p.y })); }
    }
    // Titles sit on one line across the cards; anything far from the topmost row is body text.
    hits.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    let mut best: Vec<Offer> = vec![];
    for i in 0..hits.len() {
        let mut row: Vec<Offer> = vec![];
        // The same augment is never offered twice, so a second find is a mention in another card's text.
        for x in &hits[i..] { if x.1.y - hits[i].1.y < 43.0 && !row.iter().any(|r| r.id == x.1.id || (r.x - x.1.x).abs() < 128.0) { row.push(x.1.clone()); } }
        if row.len() > best.len() { best = row; }
    }
    best.sort_by(|a, b| a.x.total_cmp(&b.x));
    best.truncate(4);
    let written = |y: f64, x: f64| phrases.iter().any(|p| (p.y - y).abs() < 43.0 && (p.x + p.w / 2.0 - x).abs() < 40.0);
    let in_place = |o: &Offer| CARDS.iter().any(|x| (o.x - x).abs() < 40.0) && CARDS.iter().all(|x| written(o.y, *x));
    if best.len() >= 2 || best.first().is_some_and(in_place) { best } else { vec![] }
}
/// Some items have the name of an augment, such as The Brutalizer. Without a name that only an augment has, it's the shop that is open. Only three of them can't be that.
pub fn is_shop(found: &[Offer], sold: impl Fn(i64) -> bool) -> bool { found.len() < 3 && found.iter().all(|o| sold(o.id)) }

/// The cards in front of you, as the last few looks saw them. Looking often means that one look can miss a name, and that must not make a letter blink.
#[derive(Debug, Default)]
pub struct Hand { cards: Vec<(Offer, f64)>, /** looks in a row without any name */ missed: u32 }
impl Hand {
    pub fn is_empty(&self) -> bool { self.cards.is_empty() }
    /// What was `found` in this look, at a time in seconds. Another name in the same place is a card you rerolled, and counts at once.
    pub fn step(&mut self, found: Vec<Offer>, now: f64) -> Vec<Offer> {
        // Without any name the cards are gone or hidden. With some of them, the missing one is only hard to read for a moment.
        // Where one look takes long, a quarter of a second is a single look, and that one alone proves nothing.
        self.missed = if found.is_empty() { self.missed + 1 } else { 0 };
        let wait = if self.missed > 1 { 0.25 } else { 1.0 };
        for o in found {
            // The middle of a name moves a little from look to look, and the letter shouldn't.
            let o = self.cards.iter().map(|c| &c.0).find(|c| c.id == o.id && (c.x - o.x).abs() < 20.0).cloned().unwrap_or(o);
            self.cards.retain(|(c, _)| c.id != o.id && (c.x - o.x).abs() >= 128.0);
            self.cards.push((o, now));
        }
        self.cards.retain(|c| now - c.1 < wait);
        self.cards.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        self.cards.iter().map(|c| c.0.clone()).collect()
    }
}

/// How much larger the corner with the minimap is read. On a low-resolution screen what lies there is only a few pixels wide.
pub fn zoom(game_h: i32) -> i32 { match game_h { ..860 => 3, 860..1080 => 2, _ => 1 } }
/// The same on a screen with `sharp` pixels to a point, as Macs have, and how large League's own pixels can be in that picture.
/// There it may draw every pixel of the screen or only every point, and nobody has seen yet which.
pub fn closeness(game_h: i32, sharp: f64) -> (i32, Vec<f64>) {
    let k = zoom(game_h).max(sharp.ceil() as i32);
    (k, if sharp > 1.0 { vec![k as f64 / sharp, k as f64] } else { vec![k as f64] })
}

/// The top middle of the game, where League's scoreboard has the timers of the health relics. `hud::board` reads it.
pub fn board_area(r: Rect) -> Rect { let h = r.h as f64; Rect { x: r.x + r.w / 2 - (h * 0.16).round() as i32, y: r.y, w: (h * 0.36).round() as i32, h: (h * 0.065).round() as i32 } }

/// League draws the augment cards as if every screen were 1200 high, from the middle outwards. The HUD size in its settings changes nothing about them.
/// These are its own numbers, from `kiwiaugmentselection` on CommunityDragon: a card goes from 237 to 823, and its name from 498 to 531, or higher with two lines.
pub const UNITS: f64 = 1200.0;
pub const CARD_TOP: f64 = 237.0;
/// The middle of each of the three cards, from the middle of the screen.
const CARDS: [f64; 3] = [-409.0, 0.0, 409.0];
/// Only the names on the cards. That is read in a few milliseconds, so it can be done many times a second.
pub fn names_area(r: Rect) -> Rect {
    let at = |v: f64| (v * r.h as f64 / UNITS).round() as i32;
    let w = at(1412.0).min(r.w);
    Rect { x: r.x + (r.w - w) / 2, y: r.y + at(462.0), w, h: at(76.0) }
}
/// The top edge of these cards. When their names are not where they should be, League has moved the cards, and their tops along with them.
pub fn card_top(cards: &[Offer]) -> f64 { let y = cards.iter().map(|o| o.y).fold(f64::MAX, f64::min); if (450.0..550.0).contains(&y) { CARD_TOP } else { y - 265.0 } }
/// How wide a picture of `area` is made before it is read, so that the names are neither tiny nor needlessly large.
pub fn read_width(area: Rect, game_h: i32, sharp: f64) -> i32 { let full = area.w as f64 * UNITS * 1.125 / game_h as f64; if game_h < 900 { area.w * 2 } else { (area.w as f64 * sharp).min(full) as i32 } }
/// Words in a picture of `area`, `w` pixels wide, in League's units: from the middle of the screen, and from the top.
pub fn in_units(words: Vec<Word>, w: usize, area: Rect, game: Rect) -> Vec<Word> {
    let (k, u) = (area.w as f64 / w as f64, UNITS / game.h as f64);
    let (x, y) = (area.x as f64 - game.x as f64 - game.w as f64 / 2.0, (area.y - game.y) as f64);
    words.into_iter().map(|a| Word { x: (x + a.x * k) * u, y: (y + a.y * k) * u, w: a.w * k * u, h: a.h * k * u, ..a }).collect()
}
/// The augment cards on screen in this moment, by the names in `area`. None when there was no picture to read.
pub fn look_for_cards(area: Rect, game: Rect, known: &[Augment]) -> Option<Vec<Offer>> {
    let s = grab(area, read_width(area, game.h, sharpness(game)))?;
    Some(find_offers(&in_units(read_words(&s).ok()?, s.w, area, game), known))
}
/// The middle of the game, in case a new patch moves the names. Without the sides of a very wide screen,
/// as the picture is made smaller before it is read, and the names would end up too small.
pub fn cards_area(r: Rect) -> Rect { let w = (r.w * 3 / 4).min(r.h * 16 / 9); Rect { x: r.x + (r.w - w) / 2, y: r.y + r.h / 10, w, h: r.h * 6 / 10 } }

/// Where `Marks.svelte` draws over League's own window, as parts of it: below the outer cards and between them, or on the bench and just below it.
pub const fn marks(offered: bool) -> [(f64, f64); 3] { if offered { [(0.34, 0.74), (0.66, 0.74), (0.5, 0.24)] } else { [(0.29, 0.05), (0.71, 0.05), (0.5, 0.18)] } }
/// The same for `SpellNote.svelte`: right of the spell buttons, below the enemy team.
pub const NOTE: [(f64, f64); 3] = [(0.76, 0.86), (0.96, 0.86), (0.86, 0.9)];

/// A screen: all of it, the part the taskbar leaves free, and its scale in Windows.
#[derive(Debug, Clone, Copy)]
pub struct Monitor { pub all: Rect, pub free: Rect, pub scale: f64 }

/// Where a window goes so that it does not touch the game's screen: where it is, or the middle of another screen. None without another screen.
/// In two steps, because Windows makes the window larger or smaller once it arrives at a screen with another scale. The first is small
/// enough to stay on the new screen before and after that, the second is where it ends.
pub fn beside(w: Rect, scale: f64, game: Rect, screens: &[Monitor]) -> Option<[Rect; 2]> {
    let (x, y) = (game.x + game.w / 2, game.y + game.h / 2);
    let to = screens.iter().find(|s| !(s.all.x..s.all.x + s.all.w).contains(&x) || !(s.all.y..s.all.y + s.all.h).contains(&y))?;
    let touches = w.x < game.x + game.w && w.x + w.w > game.x && w.y < game.y + game.h && w.y + w.h > game.y;
    if !touches { return Some([w, w]); }
    let (f, by) = (to.free, to.scale / scale);
    let new = |v: i32, max: i32| ((v as f64 * by).round() as i32).min(max);
    let (nw, nh) = (new(w.w, f.w), new(w.h, f.h));
    let small = |v: i32| (v as f64 / by.max(1.0)).round() as i32;
    Some([Rect { x: f.x, y: f.y, w: small(nw), h: small(nh) }, Rect { x: f.x + (f.w - nw) / 2, y: f.y + (f.h - nh) / 2, w: nw, h: nh }])
}

#[cfg(windows)]
mod os {
    use super::*;
    use windows::{Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, SoftwareBitmap}, Media::Ocr::OcrEngine, Storage::Streams::{Buffer, DataReader, DataWriter, InMemoryRandomAccessStream}, core::w,
        Win32::{Foundation::{HWND, POINT, RECT}, Graphics::Gdi::*, UI::WindowsAndMessaging::*}};

    /// Where the game is drawn on screen, and whether it is the window in front.
    pub fn game_window() -> Option<(Rect, bool)> {
        unsafe {
            let h = FindWindowW(w!("RiotWindowClass"), None).ok()?;
            let (mut r, mut p) = (RECT::default(), POINT::default());
            GetClientRect(h, &mut r).ok()?;
            let _ = ClientToScreen(h, &mut p);
            (r.right > 0 && !IsIconic(h).as_bool()).then(|| (Rect { x: p.x, y: p.y, w: r.right, h: r.bottom }, GetForegroundWindow() == h))
        }
    }
    /// Whether a game runs.
    pub fn game_open() -> bool { game_window().is_some() }
    /// Everything counts in pixels here, whatever the screen.
    pub fn sharpness(_: Rect) -> f64 { 1.0 }
    /// Where League's own window is, and whether these `places` in it can be seen, as parts of it.
    /// It doesn't have to be in front, because with two screens Peel often is. But nothing of ours may lie over another window that covers it.
    pub fn client_window(places: &[(f64, f64)]) -> Option<(Rect, bool)> {
        unsafe {
            let h = FindWindowW(w!("RCLIENT"), w!("League of Legends")).ok()?;
            let (mut r, mut p) = (RECT::default(), POINT::default());
            GetClientRect(h, &mut r).ok()?;
            let _ = ClientToScreen(h, &mut p);
            if r.right <= 0 || IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() { return None; }
            // Peel's own marks let the mouse through, so they don't count here. Nothing is found beyond the edge of the screen.
            let seen = places.iter().all(|(x, y)| { let o = WindowFromPoint(POINT { x: p.x + (r.right as f64 * x) as i32, y: p.y + (r.bottom as f64 * y) as i32 }); o.is_invalid() || GetAncestor(o, GA_ROOT) == h });
            Some((Rect { x: p.x, y: p.y, w: r.right, h: r.bottom }, seen))
        }
    }
    /// True while Space is held. Only looks, so the game still gets the key.
    pub fn space_down() -> bool { use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SPACE}; unsafe { GetAsyncKeyState(VK_SPACE.0 as i32) < 0 } }
    /// True while the keys of the shortcut are held, and no other of Ctrl, Alt and Shift. Only looks too, so it doesn't matter who else has them.
    pub fn keys_down(keys: &str) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
        let down = |k: u16| unsafe { GetAsyncKeyState(k as i32) < 0 };
        super::key_codes(keys).is_some_and(|(held, main)| down(main) && [VK_CONTROL, VK_MENU, VK_SHIFT].iter().zip(held).all(|(k, h)| down(k.0) == h))
    }
    /// Put a window above everything, the game in Fullscreen included, without taking the keyboard or mouse from it.
    /// The game puts itself on top again whenever it likes, so this is repeated.
    pub fn keep_on_top(window: *mut core::ffi::c_void) {
        unsafe { let _ = SetWindowPos(windows::Win32::Foundation::HWND(window), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING); }
    }
    /// True while a game has the whole screen to itself. Nothing can be drawn over it then.
    pub fn exclusive() -> bool {
        use windows::Win32::UI::Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
        unsafe { SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) }
    }
    /// Move a window to another screen if it is on the `game` screen. With `show` it also appears there. The game keeps the keyboard and stays in front.
    /// Position and visibility change in one step, so the window never appears over the game, not even when it was minimised.
    pub fn move_beside(window: *mut core::ffi::c_void, scale: f64, game: Rect, screens: &[Monitor], show: bool) {
        let h = HWND(window);
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        unsafe {
            if GetWindowPlacement(h, &mut p).is_err() { return; }
            let r = p.rcNormalPosition;
            let was = Rect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top };
            let Some([at, end]) = beside(was, scale, game, screens) else { return };
            let put = |z: Option<HWND>, r: Rect, how: SET_WINDOW_POS_FLAGS| { let _ = SetWindowPos(h, z, r.x, r.y, r.w, r.h, how | SWP_NOACTIVATE); };
            if !show { if at != was { for r in [at, end] { put(None, r, SWP_NOZORDER); } } return; }
            p.rcNormalPosition = RECT { left: at.x, top: at.y, right: at.x + at.w, bottom: at.y + at.h };
            p.showCmd = SW_SHOWNOACTIVATE.0 as u32;
            if SetWindowPlacement(h, &p).is_err() { return; }
            // Up and down again puts it above other windows on that screen without activating it.
            for z in [HWND_TOPMOST, HWND_NOTOPMOST] { put(Some(z), end, if at == was { SWP_NOMOVE | SWP_NOSIZE } else { Default::default() }); }
        }
    }
    /// The window library does not know about windows shown by `move_beside`, so hide them directly.
    /// Closes the program that runs under this name, and waits until it's gone. `id` is its identifier: the plugin that allows only one copy gives it a window that is named after that.
    pub fn retire(id: &str) {
        use windows::{Win32::{Foundation::CloseHandle, System::Threading::*}, core::HSTRING};
        unsafe {
            let Ok(h) = FindWindowW(&HSTRING::from(format!("{id}-sic")), &HSTRING::from(format!("{id}-siw"))) else { return };
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let Ok(p) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) else { return };
            if TerminateProcess(p, 0).is_ok() { WaitForSingleObject(p, 5000); }
            let _ = CloseHandle(p);
        }
    }
    pub fn hide(window: *mut core::ffi::c_void) { unsafe { let _ = ShowWindow(windows::Win32::Foundation::HWND(window), SW_HIDE); } }
    /// Copy part of the screen, scaled to `out_w` pixels wide.
    pub fn grab(r: Rect, out_w: i32) -> Option<Shot> {
        let (w, h) = (out_w.max(1), (r.h as i64 * out_w as i64 / r.w.max(1) as i64).max(1) as i32);
        unsafe {
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let bmp = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(mem, bmp.into());
            SetStretchBltMode(mem, if w == r.w { COLORONCOLOR } else { HALFTONE });
            let ok = StretchBlt(mem, 0, 0, w, h, Some(screen), r.x, r.y, r.w, r.h, SRCCOPY).as_bool();
            let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut px = vec![0u8; (w * h * 4) as usize];
            SelectObject(mem, old);
            let n = GetDIBits(mem, bmp, 0, h as u32, Some(px.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
            let _ = DeleteObject(bmp.into()); let _ = DeleteDC(mem); ReleaseDC(None, screen);
            (ok && n == h).then_some(Shot { w: w as usize, h: h as usize, px })
        }
    }
    /// A small PNG file as pixels. Nothing else is needed, and a downloaded file could claim to be enormous.
    pub fn decode(file: &[u8]) -> windows::core::Result<Shot> {
        let stream = InMemoryRandomAccessStream::new()?;
        let dw = DataWriter::CreateDataWriter(&stream)?;
        dw.WriteBytes(file)?; dw.StoreAsync()?.get()?; dw.DetachStream()?; stream.Seek(0)?;
        let d = BitmapDecoder::CreateWithIdAsync(BitmapDecoder::PngDecoderId()?, &stream)?.get()?;
        if d.PixelWidth()?.max(d.PixelHeight()?) > 1024 { return Err(windows::Win32::Foundation::E_INVALIDARG.into()); }
        let bmp = d.GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Ignore)?.get()?;
        let (w, h) = (bmp.PixelWidth()? as usize, bmp.PixelHeight()? as usize);
        let buf = Buffer::Create((w * h * 4) as u32)?;
        bmp.CopyToBuffer(&buf)?;
        let mut px = vec![0u8; w * h * 4];
        DataReader::FromBuffer(&buf)?.ReadBytes(&mut px)?;
        Ok(Shot { w, h, px })
    }
    /// Windows' built-in text recognition. Runs on this computer only.
    pub fn read_words(s: &Shot) -> windows::core::Result<Vec<Word>> {
        let dw = DataWriter::new()?;
        dw.WriteBytes(&s.px)?;
        let bmp = SoftwareBitmap::CreateCopyFromBuffer(&dw.DetachBuffer()?, BitmapPixelFormat::Bgra8, s.w as i32, s.h as i32)?;
        let res = OcrEngine::TryCreateFromUserProfileLanguages()?.RecognizeAsync(&bmp)?.get()?;
        let mut out = vec![];
        for l in res.Lines()? { for x in l.Words()? {
            let r = x.BoundingRect()?;
            out.push(Word { text: x.Text()?.to_string(), x: r.X as f64, y: r.Y as f64, w: r.Width as f64, h: r.Height as f64 });
        } }
        Ok(out)
    }
}
/// A shortcut such as "Ctrl+Shift+X" as Windows counts keys: whether Ctrl, Alt and Shift belong to it, and the key itself. None for keys that Settings doesn't offer.
pub fn key_codes(keys: &str) -> Option<([bool; 3], u16)> {
    let (mut held, mut main) = ([false; 3], None);
    for k in keys.split('+') { match k {
        "Ctrl" => held[0] = true, "Alt" => held[1] = true, "Shift" => held[2] = true,
        _ => main = Some(match (k.as_bytes(), k.strip_prefix('F').and_then(|n| n.parse::<u16>().ok())) { ([c], _) if c.is_ascii_uppercase() || c.is_ascii_digit() => *c as u16, (_, Some(n @ 1..=12)) => 0x6F + n, _ => return None }),
    } }
    main.map(|m| (held, m))
}
/// The same on a Mac.
#[cfg(target_os = "macos")]
mod os {
    pub use crate::mac::{client_window, decode, game_open, game_window, grab, read_words, sharpness, space_down};
    /// macOS doesn't say whether a game has the screen for itself.
    pub fn exclusive() -> bool { false }
    /// Not needed so far: there the shortcut comes from macOS alone.
    pub fn keys_down(_: &str) -> bool { false }
}
pub use os::*;
