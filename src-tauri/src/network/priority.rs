// NetSwitch | Author: itznan | 2026

use crate::error::AppError;
use crate::network::list::list_adapters_sync;
use crate::network::model::normalize_guid;
use crate::network::toggle::set_adapter_enabled_sync;
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_NOT_FOUND, ERROR_NOT_SUPPORTED, NO_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{
    GetBestInterfaceEx, GetIpInterfaceEntry, InitializeIpInterfaceEntry, SetIpInterfaceEntry,
    MIB_IPINTERFACE_ROW,
};
use windows::Win32::NetworkManagement::Ndis::NET_LUID_LH;
use windows::Win32::Networking::WinSock::{
    ADDRESS_FAMILY, AF_INET, AF_INET6, IN6_ADDR, IN6_ADDR_0, IN_ADDR, IN_ADDR_0, IN_ADDR_0_0,
    SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6,
};

const PREFERRED_METRIC: u32 = 1;

pub fn best_interface_index_sync() -> Option<u32> {
    let v4 = SOCKADDR_IN {
        sin_family: AF_INET,
        sin_port: 0,
        sin_addr: IN_ADDR {
            S_un: IN_ADDR_0 {
                S_un_b: IN_ADDR_0_0 {
                    s_b1: 1,
                    s_b2: 1,
                    s_b3: 1,
                    s_b4: 1,
                },
            },
        },
        sin_zero: [0; 8],
    };
    let mut idx = 0u32;
    let rc4 =
        unsafe { GetBestInterfaceEx((&v4 as *const SOCKADDR_IN).cast::<SOCKADDR>(), &mut idx) };
    if rc4 == NO_ERROR.0 && idx > 1 {
        return Some(idx);
    }

    let v6 = SOCKADDR_IN6 {
        sin6_family: AF_INET6,
        sin6_addr: IN6_ADDR {
            u: IN6_ADDR_0 {
                Byte: [
                    0x26, 0x06, 0x47, 0x00, 0x47, 0x00, 0, 0, 0, 0, 0, 0, 0, 0, 0x11, 0x11,
                ],
            },
        },
        ..Default::default()
    };
    let rc6 =
        unsafe { GetBestInterfaceEx((&v6 as *const SOCKADDR_IN6).cast::<SOCKADDR>(), &mut idx) };
    if rc6 == NO_ERROR.0 && idx > 1 {
        Some(idx)
    } else {
        None
    }
}

pub fn read_ipv4_metric(net_luid: u64) -> Option<(bool, u32)> {
    let mut row = MIB_IPINTERFACE_ROW::default();
    unsafe {
        InitializeIpInterfaceEntry(&mut row);
        row.Family = AF_INET;
        row.InterfaceLuid = NET_LUID_LH { Value: net_luid };
        if GetIpInterfaceEntry(&mut row) == NO_ERROR {
            Some((row.UseAutomaticMetric, row.Metric))
        } else {
            None
        }
    }
}

fn set_family_metric(
    net_luid: u64,
    family: ADDRESS_FAMILY,
    automatic: bool,
    metric: u32,
) -> Result<bool, AppError> {
    let mut row = MIB_IPINTERFACE_ROW::default();
    unsafe {
        InitializeIpInterfaceEntry(&mut row);
        row.Family = family;
        row.InterfaceLuid = NET_LUID_LH { Value: net_luid };
        let rc = GetIpInterfaceEntry(&mut row);
        if rc == ERROR_NOT_FOUND || rc == ERROR_NOT_SUPPORTED {
            return Ok(false);
        }
        if rc != NO_ERROR {
            return Err(AppError::win32("read interface metric", rc.0));
        }
        row.UseAutomaticMetric = automatic;
        if !automatic {
            row.Metric = metric;
        }
        if family == AF_INET {
            // Windows requires SitePrefixLength = 0 on IPv4 SetIpInterfaceEntry calls.
            row.SitePrefixLength = 0;
        }
        let set_rc = SetIpInterfaceEntry(&mut row);
        if set_rc != NO_ERROR {
            return Err(AppError::win32("set interface metric", set_rc.0));
        }
        Ok(true)
    }
}

fn wait_for_ip_interface(net_luid: u64) {
    for _ in 0..16 {
        if read_ipv4_metric(net_luid).is_some() {
            return;
        }
        thread::sleep(Duration::from_millis(300));
    }
}

pub fn set_preferred_route_sync(raw_guid: &str) -> Result<(), AppError> {
    let target_guid = normalize_guid(raw_guid)?;
    let adapters = list_adapters_sync()?;
    let target = adapters
        .iter()
        .find(|a| a.guid == target_guid)
        .ok_or_else(|| AppError::not_found(&target_guid))?;

    if !target.enabled {
        set_adapter_enabled_sync(&target_guid, true)?;
        wait_for_ip_interface(target.net_luid);
    } else if read_ipv4_metric(target.net_luid).is_none() {
        wait_for_ip_interface(target.net_luid);
    }

    for adapter in &adapters {
        if adapter.guid != target_guid && adapter.net_luid != 0 {
            let _ = set_family_metric(adapter.net_luid, AF_INET, true, 0)?;
            let _ = set_family_metric(adapter.net_luid, AF_INET6, true, 0)?;
        }
    }

    let v4_ok = set_family_metric(target.net_luid, AF_INET, false, PREFERRED_METRIC)?;
    let v6_ok = set_family_metric(target.net_luid, AF_INET6, false, PREFERRED_METRIC)?;
    if !v4_ok && !v6_ok {
        return Err(AppError::win32(
            "apply metric because no IP stack is bound yet",
            ERROR_NOT_FOUND.0,
        ));
    }
    Ok(())
}

pub fn reset_automatic_metrics_sync() -> Result<(), AppError> {
    let adapters = list_adapters_sync()?;
    for adapter in adapters {
        if adapter.net_luid != 0 {
            let _ = set_family_metric(adapter.net_luid, AF_INET, true, 0)?;
            let _ = set_family_metric(adapter.net_luid, AF_INET6, true, 0)?;
        }
    }
    Ok(())
}
