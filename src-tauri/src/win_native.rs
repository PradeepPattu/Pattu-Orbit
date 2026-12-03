use crate::models::{AppSettings, MonitorInfo, SavedRect, SnapPreset, SystemStats};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::Window;

#[cfg(windows)]
use windows::Win32::{
    Foundation::{GetLastError, SetLastError, BOOL, COLORREF, HWND, LPARAM, RECT, WIN32_ERROR},
    Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFOEXW,
        MONITOR_DEFAULTTONEAREST,
    },
    UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
    UI::WindowsAndMessaging::{
        GetWindowLongW, SetForegroundWindow, SetLayeredWindowAttributes, SetWindowPos, ShowWindow,
        GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, LWA_ALPHA, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SW_MINIMIZE, SW_RESTORE, WS_EX_LAYERED,
    },
};

#[cfg(all(windows, target_pointer_width = "64"))]
use windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW;

#[cfg(all(windows, target_pointer_width = "32"))]
use windows::Win32::UI::WindowsAndMessaging::SetWindowLongW;

#[cfg(windows)]
fn hwnd_from_tauri_window(window: &Window) -> Option<HWND> {
    let handle = window.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => {
            let ptr = win32.hwnd.get() as *mut core::ffi::c_void;
            Some(HWND(ptr))
        }
        _ => None,
    }
}

#[cfg(windows)]
unsafe extern "system" fn monitor_enum_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<MonitorInfo>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(hmonitor, &mut info as *mut MONITORINFOEXW as *mut _).as_bool() {
        let rc = info.monitorInfo.rcMonitor;
        let work = info.monitorInfo.rcWork;
        let mut dpi_x: u32 = 96;
        let mut dpi_y: u32 = 96;
        let _ = GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        let scale_factor = (dpi_x as f64 / 96.0).max(1.0);

        let end = info
            .szDevice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(info.szDevice.len());
        let name = String::from_utf16_lossy(&info.szDevice[..end]);
        let is_primary = (info.monitorInfo.dwFlags & 1) != 0;
        let friendly = if is_primary {
            format!("Primary ({})", name.trim_start_matches("\\\\.\\"))
        } else {
            name.trim_start_matches("\\\\.\\").to_string()
        };

        list.push(MonitorInfo {
            name,
            friendly_name: friendly,
            x: rc.left,
            y: rc.top,
            width: (rc.right - rc.left).max(1) as u32,
            height: (rc.bottom - rc.top).max(1) as u32,
            work_x: work.left,
            work_y: work.top,
            work_width: (work.right - work.left).max(1) as u32,
            work_height: (work.bottom - work.top).max(1) as u32,
            scale_factor,
            is_primary,
        });
    }
    BOOL(1)
}

pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    #[cfg(windows)]
    {
        let mut monitors: Vec<MonitorInfo> = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(
                HDC::default(),
                None,
                Some(monitor_enum_proc),
                LPARAM(&mut monitors as *mut Vec<MonitorInfo> as isize),
            );
        }
        monitors.sort_by_key(|m| !m.is_primary);
        if !monitors.is_empty() {
            return monitors;
        }
    }

    vec![MonitorInfo {
        name: "\\\\.\\DISPLAY1".to_string(),
        friendly_name: "Primary Display".to_string(),
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        work_x: 0,
        work_y: 0,
        work_width: 1920,
        work_height: 1040,
        scale_factor: 1.0,
        is_primary: true,
    }]
}

pub fn apply_window_pin(window: &Window, pinned: bool) {
    let _ = window.set_always_on_top(pinned);
    #[cfg(windows)]
    if let Some(hwnd) = hwnd_from_tauri_window(window) {
        unsafe {
            let insert_after = if pinned { HWND_TOPMOST } else { HWND_NOTOPMOST };
            let _ = SetWindowPos(
                hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

#[cfg(windows)]
unsafe fn set_window_ex_style(hwnd: HWND, new_style: u32) -> bool {
    SetLastError(WIN32_ERROR(0));
    #[cfg(target_pointer_width = "64")]
    let prev = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style as usize as isize);
    #[cfg(target_pointer_width = "32")]
    let prev = SetWindowLongW(hwnd, GWL_EXSTYLE, new_style as i32) as isize;
    if prev == 0 {
        let err = GetLastError();
        if err != WIN32_ERROR(0) {
            eprintln!("SetWindowLongPtrW(GWL_EXSTYLE) failed: {:?}", err);
            return false;
        }
    }
    true
}

pub fn apply_window_opacity(window: &Window, opacity: f64, performance_mode: bool) {
    let clamped = if performance_mode {
        1.0
    } else {
        opacity.clamp(0.35, 1.0)
    };

    #[cfg(windows)]
    if let Some(hwnd) = hwnd_from_tauri_window(window) {
        unsafe {
            SetLastError(WIN32_ERROR(0));
            let ex_style_raw = GetWindowLongW(hwnd, GWL_EXSTYLE);
            if ex_style_raw == 0 {
                let err = GetLastError();
                if err != WIN32_ERROR(0) {
                    eprintln!("GetWindowLongW(GWL_EXSTYLE) failed: {:?}", err);
                    return;
                }
            }
            let ex_style = ex_style_raw as u32;
            let layered_flag = WS_EX_LAYERED.0;
            if clamped < 0.995 {
                if (ex_style & layered_flag) == 0
                    && !set_window_ex_style(hwnd, ex_style | layered_flag)
                {
                    return;
                }
                let alpha = (clamped * 255.0).round().clamp(89.0, 255.0) as u8;
                if let Err(err) = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA) {
                    eprintln!("SetLayeredWindowAttributes failed: {err}");
                }
            } else if (ex_style & layered_flag) != 0 {
                if let Err(err) = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA) {
                    eprintln!("SetLayeredWindowAttributes(opaque) failed: {err}");
                }
                let _ = set_window_ex_style(hwnd, ex_style & !layered_flag);
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (window, clamped);
}

pub fn apply_window_geometry(window: &Window, x: i32, y: i32, width: u32, height: u32) {
    let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    let _ = window.set_size(tauri::PhysicalSize::new(width.max(240), height.max(180)));
}

pub fn focus_native_window(window: &Window) {
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
    #[cfg(windows)]
    if let Some(hwnd) = hwnd_from_tauri_window(window) {
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

pub fn minimize_native_window(window: &Window) {
    let _ = window.minimize();
    #[cfg(windows)]
    if let Some(hwnd) = hwnd_from_tauri_window(window) {
        unsafe {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        }
    }
}

pub fn monitor_for_window(window: &Window, monitors: &[MonitorInfo]) -> MonitorInfo {
    #[cfg(windows)]
    if let Some(hwnd) = hwnd_from_tauri_window(window) {
        unsafe {
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(hmon, &mut info as *mut MONITORINFOEXW as *mut _).as_bool() {
                let end = info
                    .szDevice
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(info.szDevice.len());
                let name = String::from_utf16_lossy(&info.szDevice[..end]);
                if let Some(found) = monitors.iter().find(|m| m.name == name) {
                    return found.clone();
                }
            }
        }
    }
    monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
        .cloned()
        .unwrap_or_else(|| enumerate_monitors().into_iter().next().unwrap())
}

pub fn resolve_monitor_and_clamp_rect(
    preferred_name: Option<&str>,
    rect: SavedRect,
    monitors: &[MonitorInfo],
) -> (MonitorInfo, SavedRect) {
    let mon = preferred_name
        .and_then(|name| monitors.iter().find(|m| m.name == name))
        .or_else(|| {
            // Also check if rect center sits on an existing monitor
            let cx = rect.x + (rect.width as i32 / 2);
            let cy = rect.y + (rect.height as i32 / 2);
            monitors.iter().find(|m| {
                cx >= m.x && cx < m.x + m.width as i32 && cy >= m.y && cy < m.y + m.height as i32
            })
        })
        .or_else(|| monitors.iter().find(|m| m.is_primary))
        .or_else(|| monitors.first())
        .cloned()
        .unwrap_or_else(|| enumerate_monitors().into_iter().next().unwrap());

    let min_w = 280u32.min(mon.work_width);
    let min_h = 200u32.min(mon.work_height);
    let clamped_w = rect.width.clamp(min_w, mon.work_width);
    let clamped_h = rect.height.clamp(min_h, mon.work_height);
    let max_x = mon.work_x + (mon.work_width as i32 - clamped_w as i32).max(0);
    let max_y = mon.work_y + (mon.work_height as i32 - clamped_h as i32).max(0);
    let clamped_x = rect.x.clamp(mon.work_x, max_x);
    let clamped_y = rect.y.clamp(mon.work_y, max_y);

    (
        mon,
        SavedRect {
            x: clamped_x,
            y: clamped_y,
            width: clamped_w,
            height: clamped_h,
        },
    )
}

pub fn compute_snap_rect(preset: &SnapPreset, monitor: &MonitorInfo) -> SavedRect {
    let gap = 8i32;
    let wx = monitor.work_x + gap;
    let wy = monitor.work_y + gap;
    let ww = (monitor.work_width as i32 - gap * 2).max(320);
    let wh = (monitor.work_height as i32 - gap * 2).max(240);
    let half_w = (ww - gap) / 2;
    let half_h = (wh - gap) / 2;

    match preset {
        SnapPreset::Left => SavedRect {
            x: wx,
            y: wy,
            width: half_w as u32,
            height: wh as u32,
        },
        SnapPreset::Right => SavedRect {
            x: wx + half_w + gap,
            y: wy,
            width: half_w as u32,
            height: wh as u32,
        },
        SnapPreset::Top => SavedRect {
            x: wx,
            y: wy,
            width: ww as u32,
            height: half_h as u32,
        },
        SnapPreset::Bottom => SavedRect {
            x: wx,
            y: wy + half_h + gap,
            width: ww as u32,
            height: half_h as u32,
        },
        SnapPreset::TopLeft => SavedRect {
            x: wx,
            y: wy,
            width: half_w as u32,
            height: half_h as u32,
        },
        SnapPreset::TopRight => SavedRect {
            x: wx + half_w + gap,
            y: wy,
            width: half_w as u32,
            height: half_h as u32,
        },
        SnapPreset::BottomLeft => SavedRect {
            x: wx,
            y: wy + half_h + gap,
            width: half_w as u32,
            height: half_h as u32,
        },
        SnapPreset::BottomRight => SavedRect {
            x: wx + half_w + gap,
            y: wy + half_h + gap,
            width: half_w as u32,
            height: half_h as u32,
        },
        SnapPreset::Center | SnapPreset::Grid => {
            let cw = ((ww as f64) * 0.65).round() as i32;
            let ch = ((wh as f64) * 0.7).round() as i32;
            SavedRect {
                x: wx + (ww - cw) / 2,
                y: wy + (wh - ch) / 2,
                width: cw.max(360) as u32,
                height: ch.max(260) as u32,
            }
        }
    }
}

pub fn compute_grid_rects(count: usize, monitor: &MonitorInfo) -> Vec<SavedRect> {
    if count == 0 {
        return Vec::new();
    }
    let gap = 10i32;
    let cols = (count as f64).sqrt().ceil() as usize;
    let rows = count.div_ceil(cols);
    let usable_w = (monitor.work_width as i32 - gap * (cols as i32 + 1)).max(320);
    let usable_h = (monitor.work_height as i32 - gap * (rows as i32 + 1)).max(240);
    let cell_w = (usable_w / cols as i32).max(260);
    let cell_h = (usable_h / rows as i32).max(200);

    let mut rects = Vec::with_capacity(count);
    for idx in 0..count {
        let r = idx / cols;
        let c = idx % cols;
        rects.push(SavedRect {
            x: monitor.work_x + gap + (c as i32) * (cell_w + gap),
            y: monitor.work_y + gap + (r as i32) * (cell_h + gap),
            width: cell_w as u32,
            height: cell_h as u32,
        });
    }
    rects
}

pub fn collect_system_stats(
    sys: &mut System,
    settings: &AppSettings,
    active_window_count: usize,
    active_webview_count: usize,
    suspended_webview_count: usize,
) -> SystemStats {
    sys.refresh_memory();
    let pid = Pid::from_u32(std::process::id());
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );

    let (cpu, mem_mb) = sys
        .process(pid)
        .map(|p| (p.cpu_usage(), p.memory() / (1024 * 1024)))
        .unwrap_or((0.0, 0));

    let total_mb = sys.total_memory() / (1024 * 1024);
    let used_mb = sys.used_memory() / (1024 * 1024);

    let mut warnings = Vec::new();
    if cpu >= settings.cpu_warning_threshold {
        warnings.push(format!(
            "High Pattu-Orbit CPU usage ({cpu:.1}% >= {:.0}%)",
            settings.cpu_warning_threshold
        ));
    }
    if mem_mb >= settings.ram_warning_mb {
        warnings.push(format!(
            "High Pattu-Orbit memory usage ({mem_mb} MB >= {} MB)",
            settings.ram_warning_mb
        ));
    }

    SystemStats {
        process_cpu_percent: cpu,
        process_memory_mb: mem_mb,
        system_memory_used_mb: used_mb,
        system_memory_total_mb: total_mb,
        active_window_count,
        active_webview_count,
        suspended_webview_count,
        high_resource_warning: if warnings.is_empty() {
            None
        } else {
            Some(warnings.join(" • "))
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_monitors() -> Vec<MonitorInfo> {
        vec![
            MonitorInfo {
                name: "\\\\.\\DISPLAY1".into(),
                friendly_name: "Primary".into(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                work_x: 0,
                work_y: 0,
                work_width: 1920,
                work_height: 1040,
                scale_factor: 1.0,
                is_primary: true,
            },
            MonitorInfo {
                name: "\\\\.\\DISPLAY2".into(),
                friendly_name: "Secondary".into(),
                x: 1920,
                y: 0,
                width: 1920,
                height: 1080,
                work_x: 1920,
                work_y: 0,
                work_width: 1920,
                work_height: 1040,
                scale_factor: 1.0,
                is_primary: false,
            },
        ]
    }

    #[test]
    fn snap_left_and_right_do_not_overlap() {
        let mons = sample_monitors();
        let left = compute_snap_rect(&SnapPreset::Left, &mons[0]);
        let right = compute_snap_rect(&SnapPreset::Right, &mons[0]);
        assert!(left.x + (left.width as i32) < right.x);
        assert_eq!(left.height, right.height);
    }

    #[test]
    fn grid_layout_places_four_windows_within_bounds() {
        let mons = sample_monitors();
        let rects = compute_grid_rects(4, &mons[1]);
        assert_eq!(rects.len(), 4);
        for r in rects {
            assert!(r.x >= mons[1].work_x);
            assert!(r.x + (r.width as i32) <= mons[1].work_x + mons[1].work_width as i32);
            assert!(r.y + (r.height as i32) <= mons[1].work_y + mons[1].work_height as i32);
        }
    }

    #[test]
    fn disconnected_monitor_falls_back_to_primary_and_clamps() {
        let mons = vec![sample_monitors()[0].clone()];
        let offscreen = SavedRect {
            x: 3500,
            y: 100,
            width: 800,
            height: 600,
        };
        let (resolved, clamped) =
            resolve_monitor_and_clamp_rect(Some("\\\\.\\DISPLAY3"), offscreen, &mons);
        assert_eq!(resolved.name, "\\\\.\\DISPLAY1");
        assert!(clamped.x >= 0 && clamped.x + clamped.width as i32 <= 1920);
        assert!(clamped.y >= 0 && clamped.y + clamped.height as i32 <= 1040);
    }
}
