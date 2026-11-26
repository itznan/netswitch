// NetSwitch | Author: itznan | 2026

use crate::error::AppError;
use crate::network::list::list_adapters_sync;
use crate::network::model::normalize_guid;
use windows::core::{s, w, BOOL};
use windows::Win32::Foundation::{
    FreeLibrary, GetLastError, ERROR_INSUFFICIENT_BUFFER, ERROR_INVALID_DATA, ERROR_NOT_FOUND,
    NO_ERROR,
};
use windows::Win32::NetworkManagement::IpHelper::{
    GetInterfaceInfo, IpReleaseAddress, IpRenewAddress, IP_ADAPTER_INDEX_MAP, IP_INTERFACE_INFO,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

pub fn flush_dns_sync() -> Result<(), AppError> {
    unsafe {
        let module = LoadLibraryW(w!("dnsapi.dll"))
            .map_err(|e| AppError::invalid_operation(format!("Could not load dnsapi.dll: {e}")))?;
        let proc = GetProcAddress(module, s!("DnsFlushResolverCache"));
        let res = if let Some(func) = proc {
            let flush = std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                unsafe extern "system" fn() -> BOOL,
            >(func);
            if flush().as_bool() {
                Ok(())
            } else {
                Err(AppError::win32("flush DNS cache", GetLastError().0))
            }
        } else {
            Err(AppError::invalid_operation(
                "DnsFlushResolverCache is unavailable on this version of Windows.",
            ))
        };
        let _ = FreeLibrary(module);
        res
    }
}

fn match_interface_entry(
    entries: &[IP_ADAPTER_INDEX_MAP],
    index: u32,
    guid: &str,
) -> Option<IP_ADAPTER_INDEX_MAP> {
    entries
        .iter()
        .copied()
        .find(|e| {
            let len = e.Name.iter().position(|&c| c == 0).unwrap_or(e.Name.len());
            String::from_utf16_lossy(&e.Name[..len])
                .to_ascii_uppercase()
                .contains(guid)
        })
        .or_else(|| {
            (index > 0)
                .then(|| entries.iter().copied().find(|e| e.Index == index))
                .flatten()
        })
}

fn find_interface_map(index: u32, guid: &str) -> Result<IP_ADAPTER_INDEX_MAP, AppError> {
    let mut size: u32 = 0;
    let first = unsafe { GetInterfaceInfo(None, &mut size) };
    if first != ERROR_INSUFFICIENT_BUFFER.0 && first != NO_ERROR.0 {
        return Err(AppError::win32("enumerate IP interfaces", first));
    }
    if size < std::mem::size_of::<IP_INTERFACE_INFO>() as u32 {
        return Err(AppError::not_found(guid));
    }
    let mut buf = vec![0u8; size as usize];
    let rc = unsafe { GetInterfaceInfo(Some(buf.as_mut_ptr().cast()), &mut size) };
    if rc != NO_ERROR.0 {
        return Err(AppError::win32("read IP interfaces", rc));
    }

    let info = unsafe { &*buf.as_ptr().cast::<IP_INTERFACE_INFO>() };
    let count = info.NumAdapters.max(0) as usize;
    let max_fit = buf
        .len()
        .saturating_sub(std::mem::offset_of!(IP_INTERFACE_INFO, Adapter))
        / std::mem::size_of::<IP_ADAPTER_INDEX_MAP>();
    let entries = unsafe { std::slice::from_raw_parts(info.Adapter.as_ptr(), count.min(max_fit)) };

    match_interface_entry(entries, index, guid).ok_or_else(|| AppError::not_found(guid))
}

pub fn renew_dhcp_sync(raw_guid: &str) -> Result<(), AppError> {
    let target_guid = normalize_guid(raw_guid)?;
    let adapters = list_adapters_sync()?;
    let target = adapters
        .iter()
        .find(|a| a.guid == target_guid)
        .ok_or_else(|| AppError::not_found(&target_guid))?;

    if !target.enabled {
        return Err(AppError::invalid_operation(format!(
            "Enable \"{}\" before renewing its DHCP lease.",
            target.name
        )));
    }
    if !target.dhcp_enabled {
        return Err(AppError::invalid_operation(format!(
            "\"{}\" uses a static IP configuration (DHCP is not enabled).",
            target.name
        )));
    }

    let entry = find_interface_map(target.interface_index, &target.guid)?;
    let rel_rc = unsafe { IpReleaseAddress(&entry) };
    if rel_rc != NO_ERROR.0 && rel_rc != ERROR_INVALID_DATA.0 && rel_rc != ERROR_NOT_FOUND.0 {
        return Err(AppError::win32("release DHCP lease", rel_rc));
    }
    let renew_rc = unsafe { IpRenewAddress(&entry) };
    if renew_rc != NO_ERROR.0 {
        return Err(AppError::win32("renew DHCP lease", renew_rc));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(index: u32, name: &str) -> IP_ADAPTER_INDEX_MAP {
        let mut buf = [0u16; 128];
        for (dst, src) in buf.iter_mut().zip(name.encode_utf16()) {
            *dst = src;
        }
        IP_ADAPTER_INDEX_MAP {
            Index: index,
            Name: buf,
        }
    }

    #[test]
    fn prefers_guid_over_zero_index_in_interface_map() {
        let entries = [
            make_entry(0, "\\DEVICE\\TCPIP_{11111111-1111-1111-1111-111111111111}"),
            make_entry(7, "\\DEVICE\\TCPIP_{22222222-2222-2222-2222-222222222222}"),
        ];
        let hit = match_interface_entry(&entries, 0, "{22222222-2222-2222-2222-222222222222}");
        assert_eq!(hit.map(|e| e.Index), Some(7));
        assert!(
            match_interface_entry(&entries, 0, "{99999999-9999-9999-9999-999999999999}").is_none()
        );
    }
}
