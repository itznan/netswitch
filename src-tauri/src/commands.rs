// NetSwitch | Author: itznan | 2026

use crate::error::AppError;
use crate::network::dhcp_dns::{flush_dns_sync, renew_dhcp_sync};
use crate::network::list::list_adapters_sync;
use crate::network::model::Adapter;
use crate::network::mutate_and_list;
use crate::network::priority::{reset_automatic_metrics_sync, set_preferred_route_sync};
use crate::network::speedtest::{
    cancel_speedtest_sync, install_speedtest_cli_sync, run_speedtest_sync, SpeedtestResult,
};
use crate::network::toggle::{
    enable_all_sync, rename_adapter_sync, set_adapter_enabled_sync, use_only_this_sync,
};
use crate::tray::refresh_tray_menu;
use crate::error::AppError;
use tauri::async_runtime::spawn_blocking;
use tauri::AppHandle;
use windows::core::w;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

async fn run_blocking<F, T>(action: &'static str, work: F) -> Result<T, AppError>
where
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
    T: Send + 'static,
{
    spawn_blocking(work).await.map_err(|err| AppError {
        code: "TASK_FAILED",
        message: format!("Failed while trying to {action}: {err}"),
    })?
}

async fn run_and_sync_tray<F>(
    app: AppHandle,
    action: &'static str,
    work: F,
) -> Result<Vec<Adapter>, AppError>
where
    F: FnOnce() -> Result<Vec<Adapter>, AppError> + Send + 'static,
{
    let adapters = run_blocking(action, work).await?;
    refresh_tray_menu(&app, &adapters);
    Ok(adapters)
}

#[tauri::command]
pub async fn list_adapters(app: AppHandle) -> Result<Vec<Adapter>, AppError> {
    run_and_sync_tray(app, "list network adapters", list_adapters_sync).await
}

#[tauri::command]
pub async fn toggle_adapter(
    app: AppHandle,
    guid: String,
    enabled: bool,
) -> Result<Vec<Adapter>, AppError> {
    run_and_sync_tray(app, "toggle network adapter", move || {
        mutate_and_list(|| set_adapter_enabled_sync(&guid, enabled))
    })
    .await
}

#[tauri::command]
pub async fn use_adapter(app: AppHandle, guid: String) -> Result<Vec<Adapter>, AppError> {
    run_and_sync_tray(app, "switch preferred internet route", move || {
        mutate_and_list(|| set_preferred_route_sync(&guid))
    })
    .await
}

#[tauri::command]
pub async fn use_only_adapter(app: AppHandle, guid: String) -> Result<Vec<Adapter>, AppError> {
    run_and_sync_tray(app, "isolate network adapter", move || {
        mutate_and_list(|| use_only_this_sync(&guid))
    })
    .await
}

#[tauri::command]
pub async fn enable_all_adapters(app: AppHandle) -> Result<Vec<Adapter>, AppError> {
    run_and_sync_tray(app, "enable all adapters", || {
        mutate_and_list(enable_all_sync)
    })
    .await
}

#[tauri::command]
pub async fn reset_automatic_priority(app: AppHandle) -> Result<Vec<Adapter>, AppError> {
    run_and_sync_tray(app, "reset automatic priority", || {
        mutate_and_list(reset_automatic_metrics_sync)
    })
    .await
}

#[tauri::command]
pub async fn rename_adapter(
    app: AppHandle,
    guid: String,
    new_name: String,
) -> Result<Vec<Adapter>, AppError> {
    run_and_sync_tray(app, "rename network adapter", move || {
        mutate_and_list(|| rename_adapter_sync(&guid, &new_name))
    })
    .await
}

#[tauri::command]
pub async fn renew_dhcp(app: AppHandle, guid: String) -> Result<Vec<Adapter>, AppError> {
    run_and_sync_tray(app, "renew DHCP lease", move || {
        mutate_and_list(|| renew_dhcp_sync(&guid))
    })
    .await
}

#[tauri::command]
pub async fn flush_dns() -> Result<(), AppError> {
    run_blocking("flush DNS cache", flush_dns_sync).await
}

#[tauri::command]
pub async fn run_speedtest(
    app: AppHandle,
    ip: Option<String>,
) -> Result<SpeedtestResult, AppError> {
    run_blocking("run internet speed test", move || {
        run_speedtest_sync(&app, ip)
    })
    .await
}

#[tauri::command]
pub fn cancel_speedtest() -> Result<(), AppError> {
    cancel_speedtest_sync()
}

#[tauri::command]
pub async fn install_speedtest_cli() -> Result<(), AppError> {
    run_blocking("install Ookla Speedtest CLI", install_speedtest_cli_sync).await
}

#[tauri::command]
pub async fn forget_wifi(app: AppHandle, profile_name: String) -> Result<(), AppError> {
    run_blocking("forget Wi-Fi profile", move || -> Result<(), AppError> {
        forget_wifi_profile(&profile_name)
    })
    .await
}

#[tauri::command]
pub fn get_system_accent() -> Option<String> {
    let mut abgr: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\DWM"),
            w!("AccentColor"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut abgr as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if rc != ERROR_SUCCESS {
        return None;
    }
    let r = abgr & 0xff;
    let g = (abgr >> 8) & 0xff;
    let b = (abgr >> 16) & 0xff;
    Some(format!("#{r:02X}{g:02X}{b:02X}"))
}
