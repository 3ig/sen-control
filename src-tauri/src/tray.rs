//! Menu bar (tray) icon: quick status, ANC toggle, show/hide, quit.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::image::Image;

use parking_lot::Mutex;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Rect, Runtime, Wry};

use crate::state::{Link, Mode, Snapshot};

pub struct TrayHandles {
    tray: TrayIcon<Wry>,
    status: MenuItem<Wry>,
    detail: MenuItem<Wry>,
    anc: CheckMenuItem<Wry>,
    /// Whether the tray glyph currently shows the charging bolt.
    charging_icon: AtomicBool,
}

/// When the popover last hid itself on blur. Clicking the tray icon blurs the
/// popover first, so a click right after that must not re-open it.
static LAST_BLUR_HIDE: Mutex<Option<Instant>> = Mutex::new(None);

pub fn hide_on_blur<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app
        .get_webview_window("main")
        .filter(|w| w.is_visible().unwrap_or(false))
    {
        let _ = w.hide();
        *LAST_BLUR_HIDE.lock() = Some(Instant::now());
    }
}

/// Shows the popover anchored below the tray icon (or hides it).
pub fn toggle_popover<R: Runtime>(app: &AppHandle<R>, anchor: Option<Rect>) {
    let Some(w) = app.get_webview_window("main") else {
        return;
    };
    if w.is_visible().unwrap_or(false) {
        let _ = w.hide();
        return;
    }
    if LAST_BLUR_HIDE
        .lock()
        .is_some_and(|t| t.elapsed() < Duration::from_millis(300))
    {
        return;
    }
    show_popover(app, anchor);
}

pub fn show_popover<R: Runtime>(app: &AppHandle<R>, anchor: Option<Rect>) {
    let Some(w) = app.get_webview_window("main") else {
        return;
    };
    let anchor = anchor.or_else(|| app.tray_by_id("main").and_then(|t| t.rect().ok().flatten()));
    if let (Some(rect), Ok(size)) = (anchor, w.outer_size()) {
        let scale = w.scale_factor().unwrap_or(1.0);
        let pos: PhysicalPosition<f64> = rect.position.to_physical(scale);
        let icon: PhysicalSize<f64> = rect.size.to_physical(scale);
        let mut x = pos.x + icon.width / 2.0 - size.width as f64 / 2.0;
        let y = pos.y + icon.height + 6.0 * scale;
        // Keep the panel on the monitor that holds the tray icon.
        if let Ok(Some(m)) = w.available_monitors().map(|ms| {
            ms.into_iter().find(|m| {
                let (mp, ms) = (m.position(), m.size());
                pos.x >= mp.x as f64 && pos.x < (mp.x + ms.width as i32) as f64
            })
        }) {
            let (mp, ms) = (m.position(), m.size());
            let margin = 8.0 * scale;
            let max_x = (mp.x + ms.width as i32) as f64 - size.width as f64 - margin;
            x = x.clamp(mp.x as f64 + margin, max_x.max(mp.x as f64 + margin));
        }
        let _ = w.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
    }
    let _ = w.show();
    let _ = w.set_focus();
}

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "status", "Not connected", false, None::<&str>)?;
    let detail = MenuItem::with_id(
        app,
        "detail",
        "Looking for headphones…",
        false,
        None::<&str>,
    )?;
    let anc = CheckMenuItem::with_id(app, "anc", "Noise Cancelling", false, false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open Sen Control", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Sen Control", true, Some("CmdOrCtrl+Q"))?;
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &detail,
            &PredefinedMenuItem::separator(app)?,
            &anc,
            &PredefinedMenuItem::separator(app)?,
            &open,
            &quit,
        ],
    )?;

    let tray = TrayIconBuilder::with_id("main")
        .icon_templated(headphones_icon(false))
        .tooltip("Sen Control")
        .menu(&menu)
        // Left click opens the popover; right click shows this quick menu.
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                toggle_popover(tray.app_handle(), Some(rect));
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_popover(app, None),
            "quit" => app.exit(0),
            "anc" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let on = app
                        .state::<crate::state::AppState>()
                        .inner
                        .lock()
                        .status
                        .as_ref()
                        .map(|s| !s.anc);
                    if let Some(on) = on {
                        let _ = crate::commands::set_anc(app.clone(), on).await;
                    } else if let Some(snapshot) = current(&app) {
                        // Not connected: undo the menu's own check toggle.
                        update(&app, &snapshot);
                    }
                });
            }
            _ => {}
        })
        .build(app)?;

    app.manage(TrayHandles {
        tray,
        status,
        detail,
        anc,
        charging_icon: AtomicBool::new(false),
    });
    Ok(())
}

fn current(app: &AppHandle) -> Option<Snapshot> {
    app.try_state::<crate::state::AppState>()
        .map(|s| s.inner.lock().snapshot())
}

/// Short, plain-language line for a connection problem (matches the UI).
fn problem_text(kind: &str) -> &'static str {
    match kind {
        "bluetoothOff" => "Bluetooth is off",
        "permissionPending" | "permissionDenied" => "Needs Bluetooth access",
        "notPaired" => "Headphones not paired",
        "headsetOff" => "Headphones are off",
        "channelBusy" => "In use by another app",
        _ => "Can't connect",
    }
}

pub fn update(app: &AppHandle, snap: &Snapshot) {
    let Some(h) = app.try_state::<TrayHandles>() else {
        return;
    };
    let demo = if snap.mode == Mode::Mock {
        " (Demo)"
    } else {
        ""
    };
    let name = snap
        .device
        .as_ref()
        .map(|d| d.name.trim_end_matches(" (Mock)").to_string())
        .unwrap_or_else(|| "MOMENTUM 4".into());

    match (&snap.status, snap.connected) {
        (Some(s), true) => {
            let bolt = if s.charging == Some(true) {
                " · Charging"
            } else {
                ""
            };
            let noise = if s.anc {
                "Noise Cancelling on"
            } else {
                "Noise Cancelling off"
            };
            let _ = h
                .status
                .set_text(format!("{name}{demo} · {}%{bolt}", s.battery));
            set_charging_icon(&h, s.charging == Some(true));
            let _ = h.detail.set_text(noise);
            let _ = h.anc.set_enabled(true);
            let _ = h.anc.set_checked(s.anc);
            let _ = h.tray.set_title(Some(format!("{}%", s.battery)));
            let _ = h
                .tray
                .set_tooltip(Some(format!("{name}: {}%{bolt} · {noise}", s.battery)));
        }
        _ => {
            let line = match &snap.link {
                Link::Problem { kind, .. } => problem_text(kind),
                _ => "Looking for headphones…",
            };
            let _ = h.status.set_text(format!("{name}{demo}"));
            let _ = h.detail.set_text(line);
            let _ = h.anc.set_enabled(false);
            let _ = h.anc.set_checked(false);
            let _ = h.tray.set_title(None::<&str>);
            set_charging_icon(&h, false);
            let _ = h.tray.set_tooltip(Some(format!("Sen Control: {line}")));
        }
    }
}

/// Swaps the glyph only when the charging state changes.
fn set_charging_icon(h: &TrayHandles, charging: bool) {
    if h.charging_icon.swap(charging, Ordering::Relaxed) != charging {
        let _ = h.tray.set_icon_templated(Some(headphones_icon(charging)));
    }
}

/// A 36×36 (18 pt @2x) template headphones glyph, drawn with 4× supersampling
/// so no extra asset is needed. macOS tints template images for light/dark.
/// While charging, a lightning bolt sits between the ear cups.
fn headphones_icon(charging: bool) -> Image<'static> {
    Image::new_owned(glyph_rgba(charging), GLYPH as u32, GLYPH as u32)
}

const GLYPH: usize = 36;

fn glyph_rgba(charging: bool) -> Vec<u8> {
    const S: usize = GLYPH;
    const SS: usize = 4;
    // Lightning bolt between the cups (glyph coordinates, before the nudge).
    const BOLT: [(f32, f32); 6] = [
        (20.5, 14.5),
        (13.0, 24.0),
        (17.6, 24.0),
        (15.5, 32.0),
        (23.0, 22.0),
        (18.4, 22.0),
    ];
    let inside = |x: f32, y: f32| -> bool {
        // Nudge the glyph down so it lines up with the battery % title text,
        // whose digits sit slightly below the menu bar's centre line.
        let y = y - 1.5;
        // Headband: a ring segment above the cups.
        let (cx, cy) = (18.0, 19.0);
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        let band = y <= cy + 1.0 && (11.5..=14.0).contains(&d);
        // Cups: rounded rectangles.
        let cup = |x0: f32, x1: f32| {
            let (y0, y1, r) = (18.0, 31.0, 2.5);
            let qx = (x0 + r - x).max(x - (x1 - r)).max(0.0);
            let qy = (y0 + r - y).max(y - (y1 - r)).max(0.0);
            x >= x0 && x <= x1 && y >= y0 && y <= y1 && (qx * qx + qy * qy) <= r * r
        };
        band || cup(3.5, 10.5) || cup(25.5, 32.5) || (charging && in_polygon(&BOLT, x, y))
    };

    let mut rgba = vec![0u8; S * S * 4];
    for py in 0..S {
        for px in 0..S {
            let mut hits = 0;
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = px as f32 + (sx as f32 + 0.5) / SS as f32;
                    let y = py as f32 + (sy as f32 + 0.5) / SS as f32;
                    hits += inside(x, y) as u32;
                }
            }
            let a = (hits * 255 / (SS * SS) as u32) as u8;
            let i = (py * S + px) * 4;
            rgba[i..i + 4].copy_from_slice(&[0, 0, 0, a]);
        }
    }
    rgba
}

/// Even-odd point-in-polygon test.
fn in_polygon(poly: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let ((xi, yi), (xj, yj)) = (poly[i], poly[j]);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(rgba: &[u8], x: usize, y: usize) -> u8 {
        rgba[(y * GLYPH + x) * 4 + 3]
    }

    #[test]
    fn bolt_only_while_charging() {
        let (plain, charging) = (glyph_rgba(false), glyph_rgba(true));
        // Centre of the bolt, between the cups.
        assert_eq!(alpha(&plain, 18, 25), 0);
        assert!(alpha(&charging, 18, 25) > 200);
        // The cups are the same either way.
        assert_eq!(alpha(&plain, 7, 26), alpha(&charging, 7, 26));
        if let Ok(dir) = std::env::var("GLYPH_PREVIEW_DIR") {
            for (name, px) in [("plain", &plain), ("charging", &charging)] {
                let mut pgm = format!("P5 {GLYPH} {GLYPH} 255\n").into_bytes();
                pgm.extend(px.chunks(4).map(|p| 255 - p[3]));
                std::fs::write(format!("{dir}/{name}.pgm"), pgm).unwrap();
            }
        }
    }
}
