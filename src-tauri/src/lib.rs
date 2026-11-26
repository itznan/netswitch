// NetSwitch | Author: itznan | 2026

mod commands;
mod error;
mod network;
mod tray;

use tauri::{Manager, WindowEvent};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main_window(app);
        }))
        .setup(|app| {
            tray::init_tray(app.handle())?;
            if let Some(window) = app.get_webview_window("main") {
                let win = window.clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = win.hide();
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_adapters,
            commands::toggle_adapter,
            commands::use_adapter,
            commands::use_only_adapter,
            commands::enable_all_adapters,
            commands::reset_automatic_priority,
            commands::rename_adapter,
            commands::renew_dhcp,
            commands::flush_dns,
            commands::run_speedtest,
            commands::cancel_speedtest,
            commands::install_speedtest_cli,
            commands::get_system_accent,
        ])
        .run(tauri::generate_context!())
        .expect("error while running NetSwitch");
}
