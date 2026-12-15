//! Win32 retains the normal rectangle even when a minimized window reports
//! (-32000, -32000) and a zero client size. Keep workspace coordinates in
//! the placement API so a taskbar above or left of the desktop cannot cause drift.
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::{
        GetWindowPlacement, SW_SHOWMAXIMIZED, SW_SHOWNOACTIVATE, SetWindowPlacement,
        WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED,
    },
};

const KEY: &str = "placement";
pub(super) type Placement = ([i32; 4], bool);

fn native(window: &impl HasWindowHandle) -> Option<HWND> {
    let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    Some(handle.hwnd.get() as HWND)
}

fn valid(([left, top, right, bottom], _): &Placement) -> bool {
    let extent = |start: &i32, end: &i32| {
        (-100_000..=100_000).contains(start) && (128..=32768).contains(&end.saturating_sub(*start))
    };
    extent(left, right) && extent(top, bottom)
}

pub(super) fn capture(frame: &eframe::Frame) -> Option<Placement> {
    let hwnd = native(frame)?;
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: the borrowed frame owns the live window on this UI thread.
    // The writable structure has the required length and outlives the call.
    if unsafe { GetWindowPlacement(hwnd, &mut placement) } == 0 {
        return None;
    }
    let r = placement.rcNormalPosition;
    let maximized = placement.showCmd == SW_SHOWMAXIMIZED as u32
        || placement.flags & WPF_RESTORETOMAXIMIZED != 0;
    Some(([r.left, r.top, r.right, r.bottom], maximized)).filter(valid)
}

pub(super) fn save(storage: &mut dyn eframe::Storage, placement: Option<Placement>) {
    if let Some(value) = placement {
        eframe::set_value(storage, KEY, &value);
    }
}

pub(super) fn restore(cc: &eframe::CreationContext<'_>) {
    let value = cc.storage.and_then(|s| eframe::get_value(s, KEY));
    let (Some(([left, top, right, bottom], maximized)), Some(hwnd)) =
        (value.filter(valid), native(cc))
    else {
        return;
    };
    let placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        showCmd: if maximized {
            SW_SHOWMAXIMIZED
        } else {
            SW_SHOWNOACTIVATE
        } as u32,
        rcNormalPosition: RECT {
            left,
            top,
            right,
            bottom,
        },
        ..Default::default()
    };
    // SAFETY: the creation context still owns this window. Windows copies
    // the placement synchronously and brings disconnected positions on screen.
    unsafe { SetWindowPlacement(hwnd, &placement) };
}

#[test]
fn accepts_negative_monitor_origins_and_rejects_invalid_bounds() {
    assert!(valid(&([-1440, -50, -300, 700], true)));
    for rect in [
        [0; 4],
        [-32000; 4],
        [0, 0, 12, 24],
        [1000, 0, 0, 600],
        [0, 0, i32::MAX, 600],
    ] {
        assert!(!valid(&(rect, false)));
    }
}
