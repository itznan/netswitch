// NetSwitch | Author: itznan | 2026

use crate::error::AppError;
use crate::network::list::{connect_wmi, list_adapters_sync, query_wmi_adapters, WmiAdapterRow};
use crate::network::model::{normalize_guid, validate_adapter_name};
use crate::network::priority::set_preferred_route_sync;
use serde::{Deserialize, Serialize};
use std::process::Command;
use std::thread;
use std::time::Duration;
use wmi::WMIConnection;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct MethodOutput {
    return_value: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct RenameInput {
    new_name: String,
}

fn find_wmi_row_by_guid<'a>(
    rows: &'a [WmiAdapterRow],
    target_guid: &str,
) -> Result<&'a WmiAdapterRow, AppError> {
    rows.iter()
        .find(|r| {
            r.interface_guid
                .as_deref()
                .and_then(|g| normalize_guid(g).ok())
                .as_deref()
                == Some(target_guid)
        })
        .ok_or_else(|| AppError::not_found(target_guid))
}

fn invoke_wmi_method(
    wmi_con: &WMIConnection,
    row: &WmiAdapterRow,
    method: &str,
    in_params: impl Serialize,
) -> Result<(), AppError> {
    let name = row.name.as_deref().unwrap_or("adapter");
    let out: MethodOutput = wmi_con
        .exec_instance_method::<WmiAdapterRow, _>(&row.path, method, in_params)
        .map_err(|e| AppError::wmi(&format!("{method} \"{name}\""), e))?;
    if out.return_value != 0 {
        return Err(AppError::method_failed(method, name, out.return_value));
    }
    Ok(())
}

pub fn set_adapter_enabled_sync(raw_guid: &str, enable: bool) -> Result<(), AppError> {
    let target_guid = normalize_guid(raw_guid)?;
    let wmi_con = connect_wmi()?;
    let rows = query_wmi_adapters(&wmi_con)?;
    let row = find_wmi_row_by_guid(&rows, &target_guid)?;
    invoke_wmi_method(&wmi_con, row, if enable { "Enable" } else { "Disable" }, ())
}

pub fn rename_adapter_sync(raw_guid: &str, raw_new_name: &str) -> Result<(), AppError> {
    let target_guid = normalize_guid(raw_guid)?;
    let valid_name = validate_adapter_name(raw_new_name)?;
    let wmi_con = connect_wmi()?;
    let rows = query_wmi_adapters(&wmi_con)?;
    let row = find_wmi_row_by_guid(&rows, &target_guid)?;

    if row.name.as_deref() == Some(valid_name.as_str()) {
        return Ok(());
    }
    let conflict = rows.iter().any(|r| {
        let same_guid = r
            .interface_guid
            .as_deref()
            .and_then(|g| normalize_guid(g).ok())
            .as_deref()
            == Some(target_guid.as_str());
        !same_guid
            && r.name
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case(&valid_name))
    });
    if conflict {
        return Err(AppError::duplicate_name(&valid_name));
    }

    invoke_wmi_method(
        &wmi_con,
        row,
        "Rename",
        RenameInput {
            new_name: valid_name,
        },
    )
}

pub fn enable_all_sync() -> Result<(), AppError> {
    let wmi_con = connect_wmi()?;
    let rows = query_wmi_adapters(&wmi_con)?;
    let mut first_err: Option<AppError> = None;

    for row in &rows {
        if row.hidden == Some(true) || row.interface_admin_status != Some(2) {
            continue;
        }
        if let Err(err) = invoke_wmi_method(&wmi_con, row, "Enable", ()) {
            first_err.get_or_insert(err);
        }
    }
    match first_err {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

pub fn use_only_this_sync(raw_guid: &str) -> Result<(), AppError> {
    let target_guid = normalize_guid(raw_guid)?;
    let initial = list_adapters_sync()?;
    let target = initial
        .iter()
        .find(|a| a.guid == target_guid)
        .ok_or_else(|| AppError::not_found(&target_guid))?;

    let was_disabled = !target.enabled;
    let target_name = target.name.clone();
    if was_disabled {
        set_adapter_enabled_sync(&target_guid, true)?;
    }

    let max_polls = if was_disabled { 16 } else { 3 };
    let mut connected = target.enabled && target.connected;
    if !connected {
        for _ in 0..max_polls {
            thread::sleep(Duration::from_millis(500));
            let current = list_adapters_sync()?;
            if let Some(a) = current.iter().find(|a| a.guid == target_guid) {
                if a.enabled && a.connected {
                    connected = true;
                    break;
                }
            }
        }
    }

    if !connected {
        return Err(AppError::not_connected(&target_name));
    }

    set_preferred_route_sync(&target_guid)?;

    let latest = list_adapters_sync()?;
    let disable_guids: Vec<&str> = latest
        .iter()
        .filter(|a| a.is_physical && a.guid != target_guid && a.enabled)
        .map(|a| a.guid.as_str())
        .collect();
    if disable_guids.is_empty() {
        return Ok(());
    }
    let wmi_con = connect_wmi()?;
    let rows = query_wmi_adapters(&wmi_con)?;
    for guid in disable_guids {
        let row = find_wmi_row_by_guid(&rows, guid)?;
        invoke_wmi_method(&wmi_con, row, "Disable", ())?;
    }
    Ok(())
}

pub fn forget_wifi_profile(profile_name: &str) -> Result<(), AppError> {
    let output = Command::new("netsh")
        .args(&["wifi", "delete", "profile", profile_name])
        .output()
        .map_err(|e| AppError::generic(format!("failed to run netsh: {e}")))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(AppError::generic(format!("netsh failed: {stderr}")))
    }
}
