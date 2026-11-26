// NetSwitch | Author: itznan | 2026

use crate::error::AppError;
use crate::network::model::{
    classify_adapter_type, format_link_speed, format_mac_bytes, format_mac_hex,
    map_connection_state, normalize_guid, Adapter, AdapterType, RawTypeHints,
};
use crate::network::priority::{best_interface_index_sync, read_ipv4_metric};
use serde::Deserialize;
use std::collections::HashMap;
use std::ffi::CStr;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, NO_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_INCLUDE_PREFIX,
    IP_ADAPTER_ADDRESSES_LH, IP_ADAPTER_DHCP_ENABLED, IP_ADAPTER_DNS_SERVER_ADDRESS_XP,
    IP_ADAPTER_GATEWAY_ADDRESS_LH, IP_ADAPTER_UNICAST_ADDRESS_LH,
};
use windows::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6, SOCKET_ADDRESS,
};
use wmi::WMIConnection;

#[derive(Debug, Deserialize)]
#[serde(rename = "MSFT_NetAdapter")]
#[serde(rename_all = "PascalCase")]
pub struct WmiAdapterRow {
    #[serde(rename = "__Path")]
    pub path: String,
    pub name: Option<String>,
    pub interface_description: Option<String>,
    pub interface_guid: Option<String>,
    pub interface_index: Option<u32>,
    pub interface_type: Option<u32>,
    pub ndis_physical_medium: Option<u32>,
    #[serde(rename = "Virtual")]
    pub virtual_flag: Option<bool>,
    pub hardware_interface: Option<bool>,
    pub connector_present: Option<bool>,
    pub hidden: Option<bool>,
    pub interface_admin_status: Option<u32>,
    pub interface_operational_status: Option<u32>,
    pub media_connect_state: Option<u32>,
    pub speed: Option<u64>,
    pub transmit_link_speed: Option<u64>,
    pub receive_link_speed: Option<u64>,
    #[serde(rename = "PnPDeviceID")]
    pub pnp_device_id: Option<String>,
    #[serde(rename = "ComponentID")]
    pub component_id: Option<String>,
    pub driver_name: Option<String>,
    pub net_luid: Option<u64>,
    pub permanent_address: Option<String>,
}

#[derive(Default)]
struct AdapterNetDetails {
    ipv4: Option<(Ipv4Addr, bool)>,
    ipv6: Option<Ipv6Addr>,
    gateway: Option<String>,
    dns_servers: Vec<String>,
    mac_address: Option<String>,
    dhcp_enabled: bool,
}

pub fn connect_wmi() -> Result<WMIConnection, AppError> {
    WMIConnection::with_namespace_path("root\\StandardCimv2")
        .map_err(|e| AppError::wmi("connect to Windows network provider", e))
}

pub fn query_wmi_adapters(wmi_con: &WMIConnection) -> Result<Vec<WmiAdapterRow>, AppError> {
    wmi_con
        .query()
        .map_err(|e| AppError::wmi("list network adapters", e))
}

fn sockaddr_to_ip(addr: SOCKET_ADDRESS) -> Option<IpAddr> {
    let sa = addr.lpSockaddr;
    if sa.is_null()
        || addr.iSockaddrLength
            < std::mem::size_of::<windows::Win32::Networking::WinSock::SOCKADDR>() as i32
    {
        return None;
    }
    // SAFETY: pointer is non-null and length covers at least `SOCKADDR` (`sa_family`).
    let family = unsafe { std::ptr::read_unaligned(sa) }.sa_family;
    if family == AF_INET6 && addr.iSockaddrLength >= std::mem::size_of::<SOCKADDR_IN6>() as i32 {
        // SAFETY: length verified for `SOCKADDR_IN6` and read unaligned.
        let sin6 = unsafe { std::ptr::read_unaligned(sa.cast::<SOCKADDR_IN6>()) };
        let bytes = unsafe { sin6.sin6_addr.u.Byte };
        return Some(IpAddr::V6(Ipv6Addr::from(bytes)));
    }
    if family == AF_INET && addr.iSockaddrLength >= std::mem::size_of::<SOCKADDR_IN>() as i32 {
        // SAFETY: length verified for `SOCKADDR_IN` and read unaligned.
        let sin = unsafe { std::ptr::read_unaligned(sa.cast::<SOCKADDR_IN>()) };
        let b = unsafe { sin.sin_addr.S_un.S_un_b };
        return Some(IpAddr::V4(Ipv4Addr::new(b.s_b1, b.s_b2, b.s_b3, b.s_b4)));
    }
    None
}

fn extract_unicast(mut addr: *mut IP_ADAPTER_UNICAST_ADDRESS_LH, out: &mut AdapterNetDetails) {
    let mut link_local_v4 = None;
    let mut link_local_v6 = None;
    while !addr.is_null() {
        let item = unsafe { &*addr };
        match sockaddr_to_ip(item.Address) {
            Some(IpAddr::V4(ip)) => {
                if !ip.is_link_local() && out.ipv4.is_none() {
                    out.ipv4 = Some((ip, false));
                } else {
                    link_local_v4.get_or_insert((ip, true));
                }
            }
            Some(IpAddr::V6(ip)) => {
                let is_ll = (ip.segments()[0] & 0xffc0) == 0xfe80;
                if !is_ll && out.ipv6.is_none() {
                    out.ipv6 = Some(ip);
                } else if is_ll {
                    link_local_v6.get_or_insert(ip);
                }
            }
            None => {}
        }
        addr = item.Next;
    }
    if out.ipv4.is_none() {
        out.ipv4 = link_local_v4;
    }
    if out.ipv6.is_none() {
        out.ipv6 = link_local_v6;
    }
}

fn extract_gateway(mut gw: *mut IP_ADAPTER_GATEWAY_ADDRESS_LH) -> Option<String> {
    let mut fallback_v6 = None;
    while !gw.is_null() {
        let item = unsafe { &*gw };
        match sockaddr_to_ip(item.Address) {
            Some(IpAddr::V4(ip)) => return Some(ip.to_string()),
            Some(IpAddr::V6(ip)) => {
                fallback_v6.get_or_insert_with(|| ip.to_string());
            }
            None => {}
        }
        gw = item.Next;
    }
    fallback_v6
}

fn extract_dns(mut dns: *mut IP_ADAPTER_DNS_SERVER_ADDRESS_XP) -> Vec<String> {
    let mut out = Vec::new();
    while !dns.is_null() {
        let item = unsafe { &*dns };
        if let Some(ip) = sockaddr_to_ip(item.Address) {
            // Skip Windows' unconfigured fec0:0:0:ffff::* site-local DNS placeholder addresses.
            let is_win_placeholder = matches!(
                ip,
                IpAddr::V6(v6) if v6.segments()[..4] == [0xfec0, 0, 0, 0xffff]
            );
            if !is_win_placeholder {
                let s = ip.to_string();
                if !out.contains(&s) {
                    out.push(s);
                }
            }
        }
        dns = item.Next;
    }
    out
}

fn details_map() -> HashMap<String, AdapterNetDetails> {
    let flags = GAA_FLAG_INCLUDE_PREFIX | GAA_FLAG_INCLUDE_GATEWAYS;
    let mut size: u32 = 24 * 1024;
    let mut buf = vec![0u8; size as usize];
    for _ in 0..4 {
        let ptr = buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        let rc =
            unsafe { GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(ptr), &mut size) };
        if rc == NO_ERROR.0 {
            return parse_details_map(&buf);
        }
        if rc != ERROR_BUFFER_OVERFLOW.0 {
            return HashMap::new();
        }
        buf.resize(size as usize, 0);
    }
    HashMap::new()
}

fn parse_details_map(buf: &[u8]) -> HashMap<String, AdapterNetDetails> {
    let mut map = HashMap::new();
    let mut cur = buf.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    while !cur.is_null() {
        let entry = unsafe { &*cur };
        if !entry.AdapterName.0.is_null() {
            let raw_name = unsafe { CStr::from_ptr(entry.AdapterName.0.cast()) };
            if let Ok(guid) = normalize_guid(&raw_name.to_string_lossy()) {
                let mac_len =
                    (entry.PhysicalAddressLength as usize).min(entry.PhysicalAddress.len());
                let mut details = AdapterNetDetails {
                    gateway: extract_gateway(entry.FirstGatewayAddress),
                    dns_servers: extract_dns(entry.FirstDnsServerAddress),
                    mac_address: format_mac_bytes(&entry.PhysicalAddress[..mac_len]),
                    dhcp_enabled: unsafe { entry.Anonymous2.Flags & IP_ADAPTER_DHCP_ENABLED != 0 },
                    ..Default::default()
                };
                extract_unicast(entry.FirstUnicastAddress, &mut details);
                map.insert(guid, details);
            }
        }
        cur = entry.Next;
    }
    map
}

pub fn list_adapters_sync() -> Result<Vec<Adapter>, AppError> {
    let wmi_con = connect_wmi()?;
    let rows = query_wmi_adapters(&wmi_con)?;
    let mut details = details_map();
    let best_idx = best_interface_index_sync();

    let mut adapters = Vec::with_capacity(rows.len());
    for row in rows {
        if row.hidden == Some(true) {
            continue;
        }
        let Some(raw_guid) = row.interface_guid.as_deref() else {
            continue;
        };
        let Ok(guid) = normalize_guid(raw_guid) else {
            continue;
        };
        let name = row.name.unwrap_or_else(|| "Unnamed Adapter".to_owned());
        let description = row.interface_description.unwrap_or_default();
        let adapter_type = classify_adapter_type(&RawTypeHints {
            description: &description,
            pnp_device_id: row.pnp_device_id.as_deref().unwrap_or_default(),
            component_id: row.component_id.as_deref().unwrap_or_default(),
            driver_name: row.driver_name.as_deref().unwrap_or_default(),
            interface_type: row.interface_type,
            ndis_physical_medium: row.ndis_physical_medium,
            virtual_flag: row.virtual_flag,
            hardware_interface: row.hardware_interface,
            connector_present: row.connector_present,
        });
        let is_virtual = adapter_type == AdapterType::Virtual;
        let is_physical = !is_virtual && adapter_type != AdapterType::Vpn;
        let (enabled, connected, connection_state) = map_connection_state(
            row.interface_admin_status,
            row.interface_operational_status,
            row.media_connect_state,
        );
        let speed_bps = row
            .speed
            .or(row.transmit_link_speed)
            .or(row.receive_link_speed);
        let iface_idx = row.interface_index.unwrap_or(0);
        let net_luid = row.net_luid.unwrap_or(0);
        let is_active_route = enabled && connected && iface_idx > 1 && best_idx == Some(iface_idx);

        let net = details.remove(&guid).unwrap_or_default();
        let ipv4 = net.ipv4.and_then(|(ip, is_ll)| {
            if connected || !is_ll {
                Some(ip.to_string())
            } else {
                None
            }
        });
        let mac_address = net
            .mac_address
            .or_else(|| row.permanent_address.as_deref().and_then(format_mac_hex));
        let (automatic_metric, ipv4_metric) = if enabled && net_luid != 0 {
            read_ipv4_metric(net_luid).map_or((None, None), |(a, m)| (Some(a), Some(m)))
        } else {
            (None, None)
        };

        adapters.push(Adapter {
            guid,
            name,
            description,
            adapter_type,
            enabled,
            connected,
            connection_state,
            is_virtual,
            is_physical,
            is_active_route,
            link_speed_bps: speed_bps,
            link_speed_display: format_link_speed(speed_bps, enabled, connected),
            ipv4,
            ipv6: net.ipv6.map(|ip| ip.to_string()),
            gateway: net.gateway,
            dns_servers: net.dns_servers,
            mac_address,
            dhcp_enabled: net.dhcp_enabled,
            interface_index: iface_idx,
            net_luid,
            automatic_metric,
            ipv4_metric,
        });
    }

    adapters.sort_by(|a, b| {
        b.is_active_route
            .cmp(&a.is_active_route)
            .then(b.connected.cmp(&a.connected))
            .then(b.enabled.cmp(&a.enabled))
            .then(a.is_virtual.cmp(&b.is_virtual))
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
    });
    Ok(adapters)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Queries live Windows WMI and IP Helper state"]
    fn live_windows_adapter_enumeration() {
        let adapters = list_adapters_sync().expect("live adapter enumeration should succeed");
        assert!(!adapters.is_empty(), "expected at least one WMI adapter");
        for adapter in &adapters {
            assert!(adapter.guid.starts_with('{') && adapter.guid.ends_with('}'));
            println!("{adapter:?}");
        }
    }
}
