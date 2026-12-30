//! Places the app's window, also beside its icon, and holds the shape of its page.
use super::api::windows_sys::{
    core::BOOL,
    w,
    Win32::{
        Foundation::{HWND, LPARAM, RECT},
        Graphics::{Dwm::*, Gdi::*},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};
use super::api::{
    app_window, hold_shape, set_popup, shaped, status_item, Context, GetWindowBoundsArgs,
    Operations, PlaceAtStatusItemArgs, SetAspectRatioArgs, SetBoundsArgs, SetPopupArgs,
    WindowBounds,
};
use std::{
    array::from_fn,
    io::Error,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc,
    },
    thread::{sleep, spawn, JoinHandle},
    time::{Duration, Instant},
};

const STEP: Duration = Duration::from_millis(16);
const MOVE: Duration = Duration::from_millis(200);
/// What a person needs of the title bar to drag the window: its buttons take 138 of the width.
const GRIP: [f64; 2] = [200., 32.];
/// Units between a popup and the taskbar.
const GAP: f64 = 8.;

/// An animated move, and what stops it.
#[derive(Default)]
pub struct Provider(Option<(JoinHandle<Result<bool, String>>, Arc<AtomicBool>)>);

impl Operations for Provider {
    fn get_window_bounds(
        &mut self,
        _: &Context,
        _: GetWindowBoundsArgs,
    ) -> Result<WindowBounds, String> {
        let (window, displays) = (own()?, unsafe { displays() }?);
        let frame = match unsafe { restored(window, &displays) } {
            Some(frame) => frame,
            None => unsafe { frames(window) }?.0,
        };
        let display = nearest(&displays, frame, |d| d.area);
        let [left, top, right, bottom] = display.units(frame);
        let free = display.units(display.work);
        Ok(WindowBounds {
            screen_x: left,
            screen_y: top,
            outer_width: right - left,
            outer_height: bottom - top,
            avail_left: free[0],
            avail_top: free[1],
            avail_width: free[2] - free[0],
            avail_height: free[3] - free[1],
        })
    }

    /// False if a newer call or the person's hand ends the move early.
    fn set_bounds(&mut self, context: &Context, args: SetBoundsArgs) -> Result<bool, String> {
        positive(args.width, args.height)?;
        let Some(window) = self.stop()? else {
            return Ok(false);
        };
        let [x, y] = [args.x, args.y].map(|n| n.clamp(-1e6, 1e6));
        // Windows widens a smaller window after it is placed.
        let least = unsafe { least(window) }?;
        let width = args.width.clamp(least[0], 1e6);
        let height = args.height.clamp(least[1], 1e6);
        let displays = unsafe { displays() }?;
        let to = placed(&displays, [x, y, x + width, y + height]);
        unsafe { normal(window) };
        if !args.animate || !unsafe { animates(window) } {
            return unsafe { settle(window, &displays, to) };
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (told, handle) = (stop.clone(), window as usize);
        let thread = spawn(move || unsafe { glide(handle as HWND, &displays, to, &told) });
        while !thread.is_finished() {
            // The page has left this call. The window still arrives, unless the next call moves it.
            if context.cancelled() {
                self.0 = Some((thread, stop));
                return Ok(false);
            }
            sleep(Duration::from_millis(2));
        }
        thread
            .join()
            .unwrap_or_else(|_| Err("The move ended.".into()))
    }

    /// Holds the width of the page at `ratio` times its height while a person resizes the window.
    /// 0 lets go. False if the display has no room for the shape.
    fn set_aspect_ratio(&mut self, _: &Context, args: SetAspectRatioArgs) -> Result<bool, String> {
        if args.ratio < 0. {
            return Err("ratio: Give the width divided by the height, or 0 to let go.".into());
        }
        if let Some((thread, _)) = self.0.take() {
            let _ = thread.join();
        }
        let window = own()?;
        if unsafe { taken(window) } {
            return Ok(false);
        }
        if args.ratio == 0. {
            hold_shape(window, 0.);
            return Ok(true);
        }
        // Without room for the shape, a maximized window stays so.
        let Some(fits) = shaped(window, args.ratio) else {
            return Ok(false);
        };
        unsafe { normal(window) };
        let [width, height] = shaped(window, args.ratio).unwrap_or(fits);
        hold_shape(window, args.ratio);
        let displays = unsafe { displays() }?;
        let (seen, border) = unsafe { frames(window) }?;
        let display = nearest(&displays, seen, |d| d.area);
        let right = seen[0] + f64::from(width) + border[0] - border[2];
        let bottom = seen[1] + f64::from(height) + border[1] - border[3];
        let to = reachable(&displays, display, [seen[0], seen[1], right, bottom]);
        unsafe { settle(window, &displays, to) }
    }

    fn set_popup(&mut self, _: &Context, args: SetPopupArgs) -> Result<bool, String> {
        let Some(window) = self.stop()? else {
            return Ok(false);
        };
        unsafe { normal(window) };
        Ok(set_popup(window, args.popup))
    }

    fn place_at_status_item(
        &mut self,
        _: &Context,
        args: PlaceAtStatusItemArgs,
    ) -> Result<bool, String> {
        positive(args.width, args.height)?;
        let Some(window) = self.stop()? else {
            return Ok(false);
        };
        let least = unsafe { least(window) }?;
        let size = [args.width.max(least[0]), args.height.max(least[1])];
        let (displays, bar) = unsafe { (displays()?, taskbar()?) };
        let to = beside(&displays, bar, status_item().map(edges), size);
        unsafe { normal(window) };
        unsafe { settle(window, &displays, to) }
    }
}

impl Provider {
    /// The window, where a move that still ran leaves it. The newest call wins. `None` while the
    /// person has the window.
    fn stop(&mut self) -> Result<Option<HWND>, String> {
        if let Some((thread, stop)) = self.0.take() {
            stop.store(true, Relaxed);
            let _ = thread.join();
        }
        let window = own()?;
        Ok((!unsafe { taken(window) }).then_some(window))
    }
}

fn positive(width: f64, height: f64) -> Result<(), String> {
    for (name, value) in [("width", width), ("height", height)] {
        if value <= 0. {
            return Err(format!("{name}: Give a size above 0."));
        }
    }
    Ok(())
}

fn own() -> Result<HWND, String> {
    app_window().ok_or("The app has no window.".into())
}

/// Left, top, right and bottom: in pixels, or in the page's units of 96 to the inch.
type Edges = [f64; 4];

pub struct Display {
    pub area: Edges,
    /// The part that the taskbar leaves free.
    pub work: Edges,
    /// Pixels for each unit, never below 1.
    pub scale: f64,
}

impl Display {
    /// A display keeps its corner in both units, so no two of them share a position.
    pub fn units(&self, pixels: Edges) -> Edges {
        from_fn(|n| self.area[n % 2] + (pixels[n] - self.area[n % 2]) / self.scale)
    }

    fn pixels(&self, units: Edges) -> Edges {
        from_fn(|n| (self.area[n % 2] + (units[n] - self.area[n % 2]) * self.scale).round())
    }
}

/// The display that shows most of `frame`, else the one whose middle is nearest.
fn nearest(displays: &[Display], frame: Edges, area: fn(&Display) -> Edges) -> &Display {
    let rank = |display: &Display| {
        let area = area(display);
        let part = |n: usize| (frame[n + 2].min(area[n + 2]) - frame[n].max(area[n])).max(0.);
        let away = |n: usize| (frame[n] + frame[n + 2] - area[n] - area[n + 2]) / 2.;
        [part(0) * part(1), -away(0).hypot(away(1))]
    };
    let ranked = displays.iter().map(|display| (rank(display), display));
    let best = ranked.reduce(|a, b| if b.0 > a.0 { b } else { a });
    best.expect("a display").1
}

/// The pixels of the frame that a page asks for.
pub fn placed(displays: &[Display], asked: Edges) -> Edges {
    let display = nearest(displays, asked, |d| d.units(d.area));
    reachable(displays, display, display.pixels(asked))
}

/// `frame`, moved onto `display` if a person can reach the title bar on none. A page can ask for
/// any number, and nobody has to press anything first.
fn reachable(displays: &[Display], display: &Display, frame: Edges) -> Edges {
    let [left, top, ..] = frame;
    // Windows makes no window larger than all displays together.
    let [width, height] = from_fn(|n| {
        let far = displays
            .iter()
            .map(|d| d.area[n + 2])
            .fold(f64::MIN, f64::max);
        let near = displays.iter().map(|d| d.area[n]).fold(f64::MAX, f64::min);
        (frame[n + 2] - frame[n]).min(far - near)
    });
    let right = left + width;
    let grip = |d: &Display| [(GRIP[0] * d.scale).min(width), GRIP[1] * d.scale];
    let reaches = |d: &Display| {
        let ([across, down], work) = (grip(d), d.work);
        right.min(work[2]) - left.max(work[0]) >= across && top >= work[1] && top + down <= work[3]
    };
    if displays.iter().any(reaches) {
        return [left, top, right, top + height];
    }
    let ([across, down], work) = (grip(display), display.work);
    let left = left.min(work[2] - across).max(work[0] + across - width);
    let top = top.min(work[3] - down).max(work[1]);
    [left, top, left + width, top + height]
}

/// The pixels of a window of `size` units beside the taskbar `bar`: at the middle of `icon`, or at
/// the end with the clock if the taskbar does not show it.
pub fn beside(displays: &[Display], bar: Edges, icon: Option<Edges>, size: [f64; 2]) -> Edges {
    let display = nearest(displays, bar, |d| d.area);
    let middle = |r: Edges, n: usize| (r[n] + r[n + 2]) / 2.;
    let along = usize::from(bar[3] - bar[1] > bar[2] - bar[0]);
    let across = 1 - along;
    let leads = middle(bar, across) < middle(display.area, across);
    // A taskbar that hides itself takes nothing from the work area.
    let mut free = display.work;
    match leads {
        true => free[across] = free[across].max(bar[across + 2]),
        false => free[across + 2] = free[across + 2].min(bar[across]),
    }
    let gap = GAP * display.scale;
    let on_bar = |r: &Edges| (0..2).all(|n| (bar[n]..=bar[n + 2]).contains(&middle(*r, n)));
    let at = icon
        .filter(on_bar)
        .map_or(bar[along + 2], |icon| middle(icon, along));
    let size: [f64; 2] = from_fn(|n| {
        let room = free[n + 2] - free[n] - 2. * gap;
        (size[n] * display.scale).min(room)
    });
    let start: [f64; 2] = from_fn(|n| {
        let (first, last) = (free[n] + gap, free[n + 2] - gap - size[n]);
        match n == along {
            true => (at - size[n] / 2.).clamp(first, last),
            false if leads => first,
            false => last,
        }
    });
    from_fn(|n| (start[n % 2] + if n < 2 { 0. } else { size[n % 2] }).round())
}

unsafe fn taskbar() -> Result<Edges, String> {
    match FindWindowW(w!("Shell_TrayWnd"), null()) {
        bar if bar.is_null() => Err("The taskbar is not there.".into()),
        bar => rect(bar).map(edges),
    }
}

fn edges(r: RECT) -> Edges {
    [r.left, r.top, r.right, r.bottom].map(f64::from)
}

unsafe fn displays() -> Result<Vec<Display>, String> {
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (mut dpi, mut same) = (0, 0);
        if GetMonitorInfoW(monitor, &mut info) != 0
            && GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same) == 0
        {
            (*(list as *mut Vec<Display>)).push(Display {
                area: edges(info.rcMonitor),
                work: edges(info.rcWork),
                scale: f64::from(dpi) / 96.,
            });
        }
        1
    }
    let mut list = Vec::new();
    EnumDisplayMonitors(null_mut(), null(), Some(add), &raw mut list as LPARAM);
    match list.is_empty() {
        true => Err("No display is connected.".into()),
        false => Ok(list),
    }
}

/// Where a minimized window comes back.
unsafe fn restored(window: HWND, displays: &[Display]) -> Option<Edges> {
    let mut place = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    let read = IsIconic(window) != 0 && GetWindowPlacement(window, &mut place) != 0;
    let frame = edges(place.rcNormalPosition);
    let display = nearest(displays, frame, |d| d.area);
    // Windows counts this frame from the work area.
    read.then(|| from_fn(|n| frame[n] + display.work[n % 2] - display.area[n % 2]))
}

unsafe fn rect(window: HWND) -> Result<RECT, String> {
    let mut rect = RECT::default();
    match GetWindowRect(window, &mut rect) {
        0 => Err(failed("GetWindowRect")),
        _ => Ok(rect),
    }
}

/// The frame that a person sees, and how far each edge of the window lies from it. Windows adds an
/// invisible border, where a person drags the edges.
unsafe fn frames(window: HWND) -> Result<(Edges, Edges), String> {
    let outer = rect(window)?;
    let mut seen = outer;
    let (bounds, size) = (DWMWA_EXTENDED_FRAME_BOUNDS as u32, size_of::<RECT>() as u32);
    // A hidden window has no such frame.
    if DwmGetWindowAttribute(window, bounds, (&raw mut seen).cast(), size) != 0 {
        seen = outer;
    }
    let (outer, seen) = (edges(outer), edges(seen));
    Ok((seen, from_fn(|n| outer[n] - seen[n])))
}

/// The smallest frame that a person can give the window, in units.
unsafe fn least(window: HWND) -> Result<[f64; 2], String> {
    let mut info = MINMAXINFO::default();
    SendMessageW(window, WM_GETMINMAXINFO, 0, &raw mut info as isize);
    let least = [info.ptMinTrackSize.x, info.ptMinTrackSize.y].map(f64::from);
    let (border, scale) = (frames(window)?.1, f64::from(GetDpiForWindow(window)) / 96.);
    Ok(from_fn(|n| (least[n] + border[n] - border[n + 2]) / scale))
}

/// An overlay, a minimized window and one in the person's hand stay as they are.
unsafe fn taken(window: HWND) -> bool {
    let mut thread = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    GetGUIThreadInfo(GetWindowThreadProcessId(window, null_mut()), &mut thread);
    GetWindowLongPtrW(window, GWL_STYLE) as u32 & WS_SYSMENU == 0
        || IsIconic(window) != 0
        || IsZoomed(window) != 0 && IsWindowVisible(window) == 0
        || thread.flags & GUI_INMOVESIZE != 0
}

/// Takes a maximized window back to its size.
unsafe fn normal(window: HWND) {
    if IsZoomed(window) != 0 {
        ShowWindow(window, SW_SHOWNOACTIVATE);
    }
}

/// Whether a person sees the window, and lets windows move by themselves.
unsafe fn animates(window: HWND) -> bool {
    let mut on: BOOL = 1;
    SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0);
    on != 0 && IsWindowVisible(window) != 0
}

unsafe fn put(window: HWND, to: Edges) -> Result<(), String> {
    let border = frames(window)?.1;
    let [left, top, right, bottom] = from_fn(|n| (to[n] + border[n]).round() as i32);
    let quiet = SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE;
    let size = (right - left, bottom - top);
    match SetWindowPos(window, null_mut(), left, top, size.0, size.1, quiet) {
        0 => Err(failed("SetWindowPos")),
        _ => Ok(()),
    }
}

/// Windows resizes a window that arrives on a display of another scale. So the window is placed
/// again until it had that scale before.
unsafe fn settle(window: HWND, displays: &[Display], to: Edges) -> Result<bool, String> {
    let scale = nearest(displays, to, |d| d.area).scale;
    for _ in 0..10 {
        let arrived = f64::from(GetDpiForWindow(window)) / 96. == scale;
        put(window, to)?;
        if arrived {
            break;
        }
        sleep(STEP);
    }
    Ok(true)
}

unsafe fn glide(
    window: HWND,
    displays: &[Display],
    to: Edges,
    stop: &AtomicBool,
) -> Result<bool, String> {
    let (from, begun) = (frames(window)?.0, Instant::now());
    let place = || Ok::<_, String>((GetDpiForWindow(window), edges(rect(window)?)));
    let mut last = place()?;
    loop {
        sleep(STEP);
        // Another scale changes the frame too.
        let now = place()?;
        let moved = now.0 == last.0 && now.1 != last.1;
        if moved || stop.load(Relaxed) || taken(window) {
            return Ok(false);
        }
        let passed = begun.elapsed().as_secs_f64() / MOVE.as_secs_f64();
        if passed >= 1. {
            return settle(window, displays, to);
        }
        let part = passed * passed * (3. - 2. * passed);
        put(window, from_fn(|n| from[n] + (to[n] - from[n]) * part))?;
        last = place()?;
    }
}

fn failed(call: &str) -> String {
    format!("{call}: {}", Error::last_os_error())
}
