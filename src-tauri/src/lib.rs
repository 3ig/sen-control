pub mod commands;
pub mod gaia;
pub mod headset;
pub mod state;
pub mod transport;
mod tray;

use tauri::{Manager, WindowEvent};

use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let cache = app.path().app_data_dir().ok().and_then(|dir| {
                std::fs::create_dir_all(&dir)
                    .ok()
                    .map(|_| dir.join("rfcomm-channel"))
            });
            let handle = app.handle().clone();
            let main: transport::MainDispatcher = std::sync::Arc::new(move |job| {
                let _ = handle.run_on_main_thread(job);
            });
            app.manage(AppState::new(cache, main));

            // A menu-bar app: no Dock icon or app switcher entry.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            tray::build(app.handle())?;
            // Open once at launch so it's obvious where the app lives.
            tray::show_popover(app.handle(), None);

            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("connector".into())
                .spawn(move || {
                    let mut n = 0u32;
                    loop {
                        n = n.wrapping_add(1);
                        let open = handle
                            .get_webview_window("main")
                            .is_some_and(|w| w.is_visible().unwrap_or(false));
                        commands::tick(&handle, n, open);
                        std::thread::sleep(commands::TICK);
                    }
                })?;
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // The UI is a menu-bar popover: closing or clicking away hides it.
            WindowEvent::CloseRequested { api, .. } if window.label() == "main" => {
                api.prevent_close();
                let _ = window.hide();
            }
            WindowEvent::Focused(false) if window.label() == "main" => {
                tray::hide_on_blur(window.app_handle());
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::set_mode,
            commands::reconnect,
            commands::disconnect,
            commands::open_settings,
            commands::quit,
            commands::refresh,
            commands::set_anc,
            commands::set_adaptive,
            commands::set_transparency,
            commands::set_eq_band,
            commands::set_eq,
            commands::apply_preset,
            commands::set_switch,
            commands::set_touch_controls,
            commands::set_sound_mode,
            commands::set_auto_power_off,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, _event| {
            // Launching the app again (Finder, Spotlight, Launchpad) opens the panel.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                tray::show_popover(_app, None);
            }
        });
}
