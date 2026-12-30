//! Where the installed `desktop-window` module puts a window (LLP 1271.008 D11). The tests call
//! nothing of Windows, so they run on every host.
#![cfg(feature = "modules")]
#![allow(dead_code)]
#[path = "../../../../modules/schema/src/local/install/desktop-window/lib.rs"]
mod provider;
use provider::{beside, placed, Display};

/// Stands in for the interface that the app's build generates.
mod api {
    pub use exact_windows_app::modules::Context;
    pub use windows_sys;
    use windows_sys::Win32::Foundation::{HWND, RECT};
    pub fn app_window() -> Option<HWND> {
        None
    }
    pub fn hold_shape(_: HWND, _: f64) {}
    pub fn set_popup(_: HWND, _: bool) -> bool {
        false
    }
    pub fn status_item() -> Option<RECT> {
        None
    }
    pub fn shaped(_: HWND, _: f64) -> Option<[i32; 2]> {
        None
    }
    pub struct GetWindowBoundsArgs;
    pub struct SetBoundsArgs {
        pub x: f64,
        pub y: f64,
        pub width: f64,
        pub height: f64,
        pub animate: bool,
    }
    pub struct SetAspectRatioArgs {
        pub ratio: f64,
    }
    pub struct SetPopupArgs {
        pub popup: bool,
    }
    pub struct PlaceAtStatusItemArgs {
        pub width: f64,
        pub height: f64,
    }
    pub struct WindowBounds {
        pub screen_x: f64,
        pub screen_y: f64,
        pub outer_width: f64,
        pub outer_height: f64,
        pub avail_left: f64,
        pub avail_top: f64,
        pub avail_width: f64,
        pub avail_height: f64,
    }
    pub trait Operations {
        fn get_window_bounds(
            &mut self,
            context: &Context,
            args: GetWindowBoundsArgs,
        ) -> Result<WindowBounds, String>;
        fn set_bounds(&mut self, context: &Context, args: SetBoundsArgs) -> Result<bool, String>;
        fn set_aspect_ratio(
            &mut self,
            context: &Context,
            args: SetAspectRatioArgs,
        ) -> Result<bool, String>;
        fn set_popup(&mut self, context: &Context, args: SetPopupArgs) -> Result<bool, String>;
        fn place_at_status_item(
            &mut self,
            context: &Context,
            args: PlaceAtStatusItemArgs,
        ) -> Result<bool, String>;
    }
}

/// The primary display at 150 percent, and one at 100 percent on its left. Each has a taskbar.
fn displays() -> [Display; 2] {
    [
        Display {
            area: [0., 0., 2880., 1800.],
            work: [0., 0., 2880., 1728.],
            scale: 1.5,
        },
        Display {
            area: [-1920., 0., 0., 1080.],
            work: [-1920., 0., 0., 1032.],
            scale: 1.,
        },
    ]
}

#[test]
fn seeded_a_frame_has_the_scale_of_the_display_that_holds_it() {
    let displays = displays();
    for (asked, pixels, holder) in [
        ([100., 60., 900., 660.], [150., 90., 1350., 990.], 0),
        ([-1820., 60., -1020., 660.], [-1820., 60., -1020., 660.], 1),
        // The page's units end at 1920 by 1200 here, so this frame touches the corner.
        ([1520., 852., 1920., 1152.], [2280., 1278., 2880., 1728.], 0),
    ] {
        assert_eq!(placed(&displays, asked), pixels);
        assert_eq!(displays[holder].units(pixels), asked);
    }
}

#[test]
fn seeded_the_title_bar_stays_in_reach() {
    let displays = displays();
    for (asked, pixels) in [
        // Above the display, behind the taskbar and far to the right.
        ([100., -50., 900., 550.], [150., 0., 1350., 900.]),
        ([100., 1130., 900., 1730.], [150., 1680., 1350., 2580.]),
        ([1e6, 60., 1e6 + 800., 660.], [2580., 90., 3780., 990.]),
        // Far to the left, 200 units of the title bar remain. A narrow window stays whole.
        ([-1e6, 60., 800. - 1e6, 660.], [-2520., 60., -1720., 660.]),
        ([-1e6, 60., 150. - 1e6, 660.], [-1920., 60., -1770., 660.]),
        // Windows lets no window be wider than all displays together.
        ([-5e5, 60., 6e5, 660.], [-4500., 90., 300., 990.]),
        // A window may span the displays.
        ([-400., 60., 100., 660.], [-400., 60., 100., 660.]),
    ] {
        assert_eq!(placed(&displays, asked), pixels, "{asked:?}");
    }
}

#[test]
fn seeded_a_popup_stands_beside_the_icon_on_any_side_of_the_display() {
    let displays = displays();
    let bottom = [0., 1728., 2880., 1800.];
    let icon = |x: f64, y: f64| Some([x - 24., y - 24., x + 24., y + 24.]);
    for (bar, icon, pixels) in [
        // Over the icon, and no nearer than 8 units to the edge of the display.
        (bottom, icon(2024., 1764.), [1754., 996., 2294., 1716.]),
        (bottom, icon(2824., 1764.), [2328., 996., 2868., 1716.]),
        // Without an icon on the taskbar, at the end with the clock.
        (bottom, None, [2328., 996., 2868., 1716.]),
        (bottom, icon(2024., 1624.), [2328., 996., 2868., 1716.]),
        // The taskbar of the other display, at its scale.
        ([-1920., 1032., 0., 1080.], None, [-368., 544., -8., 1024.]),
        // At the top, on the left and on the right, while the taskbar hides itself.
        (
            [0., 0., 2880., 72.],
            icon(2024., 36.),
            [1754., 84., 2294., 804.],
        ),
        (
            [0., 0., 120., 1800.],
            icon(60., 924.),
            [132., 564., 672., 1284.],
        ),
        ([2760., 0., 2880., 1800.], None, [2208., 996., 2748., 1716.]),
    ] {
        let stands = beside(&displays, bar, icon, [360., 480.]);
        assert_eq!(stands, pixels, "{bar:?} {icon:?}");
    }
    let short = beside(&displays, bottom, None, [360., 5000.]);
    assert_eq!(short, [2328., 12., 2868., 1716.]);
}
