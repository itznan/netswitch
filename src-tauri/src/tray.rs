// NetSwitch | Author: itznan | 2026

use crate::error::AppError;
use crate::network::dhcp_dns::flush_dns_sync;
use crate::network::list::list_adapters_sync;
use crate::network::model::{Adapter, ConnectionState};
use crate::network::mutate_and_list;
use crate::network::priority::{reset_automatic_metrics_sync, set_preferred_route_sync};
use crate::network::toggle::enable_all_sync;
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::{Menu, MenuBuilder, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

const TRAY_ID: &str = "main-tray";
static LAST_TRAY_SIG: Mutex<String> = Mutex::new(String::new());

pub fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

fn tray_signature(adapters: &[Adapter]) -> String {
    adapters
        .iter()
        .filter(|a| !a.is_virtual)
        .map(|a| {
            format!(
                "{}|{}|{}|{:?}",
                a.guid, a.name, a.is_active_route, a.connection_state
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn build_menu(app: &AppHandle, adapters: &[Adapter]) -> tauri::Result<Menu<tauri::Wry>> {
    let active_name = adapters
        .iter()
        .find(|a| a.is_active_route)
        .map_or("None", |a| a.name.as_str());

    let mut builder = MenuBuilder::new(app)
        .item(&MenuItem::new(
            app,
            format!("Active route: {active_name}"),
            false,
            None::<&str>,
        )?)
        .separator();

    let physical: Vec<&Adapter> = adapters.iter().filter(|a| !a.is_virtual).take(12).collect();
    if physical.is_empty() {
        builder = builder.item(&MenuItem::new(
            app,
            "No physical adapters found",
            false,
            None::<&str>,
        )?);
    } else {
        for adapter in physical {
            let marker = if adapter.is_active_route { "● " } else { "" };
            let state_label = match adapter.connection_state {
                ConnectionState::Connected => "Connected",
                ConnectionState::Disconnected => "Disconnected",
                ConnectionState::Disabled => "Disabled",
            };
            builder = builder.text(
                format!("use:{}", adapter.guid),
                format!("{marker}{} ({state_label})", adapter.name),
            );
        }
    }

    builder
        .separator()
        .text("tray:enable_all", "Enable all adapters")
        .text("tray:reset_priority", "Reset automatic priority")
        .text("tray:flush_dns", "Flush DNS cache")
        .separator()
        .text("tray:show", "Open NetSwitch")
        .text("tray:quit", "Quit")
        .build()
}

pub fn refresh_tray_menu(app: &AppHandle, adapters: &[Adapter]) {
    let sig = tray_signature(adapters);
    {
        let mut prev = LAST_TRAY_SIG.lock().unwrap_or_else(|p| p.into_inner());
        if *prev == sig && !sig.is_empty() {
            return;
        }
        *prev = sig;
    }

    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let active_name = adapters
        .iter()
        .find(|a| a.is_active_route)
        .map(|a| format!("NetSwitch — Active: {}", a.name))
        .unwrap_or_else(|| "NetSwitch".to_owned());
    let _ = tray.set_tooltip(Some(active_name));
    if let Ok(menu) = build_menu(app, adapters) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn run_tray_task<F>(app: AppHandle, work: F)
where
    F: FnOnce() -> Result<(), AppError> + Send + 'static,
{
    tauri::async_runtime::spawn(async move {
        let res = tauri::async_runtime::spawn_blocking(move || mutate_and_list(work)).await;
        match res {
            Ok(Ok(adapters)) => {
                refresh_tray_menu(&app, &adapters);
                let _ = app.emit("adapters-updated", &adapters);
            }
            Ok(Err(err)) => {
                let _ = app.emit("tray-error", err);
            }
            Err(err) => {
                let _ = app.emit("tray-error", AppError::invalid_operation(err.to_string()));
            }
        }
    });
}

pub fn init_tray(app: &AppHandle) -> tauri::Result<()> {
    let initial_menu = build_menu(app, &[])?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("NetSwitch")
        .menu(&initial_menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            if let Some(guid) = id.strip_prefix("use:") {
                let guid = guid.to_owned();
                run_tray_task(app.clone(), move || set_preferred_route_sync(&guid));
            } else {
                match id {
                    "tray:enable_all" => run_tray_task(app.clone(), enable_all_sync),
                    "tray:reset_priority" => {
                        run_tray_task(app.clone(), reset_automatic_metrics_sync)
                    }
                    "tray:flush_dns" => run_tray_task(app.clone(), flush_dns_sync),
                    "tray:show" => show_main_window(app),
                    "tray:quit" => {
                        let _ = crate::network::speedtest::cancel_speedtest_sync();
                        app.exit(0);
                    }
                    _ => {}
                }
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;

    let handle = app.clone();
    std::thread::spawn(move || loop {
        let hidden = handle
            .get_webview_window("main")
            .is_some_and(|w| !w.is_visible().unwrap_or(true));
        if hidden
            || LAST_TRAY_SIG
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .is_empty()
        {
            if let Ok(adapters) = list_adapters_sync() {
                refresh_tray_menu(&handle, &adapters);
            }
        }
        std::thread::sleep(Duration::from_secs(5));
    });
    Ok(())
}
