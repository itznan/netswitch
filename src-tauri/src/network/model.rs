// NetSwitch | Author: itznan | 2026

use crate::error::AppError;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AdapterType {
    Ethernet,
    #[serde(rename = "Wi-Fi")]
    Wifi,
    #[serde(rename = "USB")]
    Usb,
    Bluetooth,
    #[serde(rename = "VPN")]
    Vpn,
    Virtual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ConnectionState {
    Connected,
    Disconnected,
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Adapter {
    pub guid: String,
    pub name: String,
    pub description: String,
    pub adapter_type: AdapterType,
    pub enabled: bool,
    pub connected: bool,
    pub connection_state: ConnectionState,
    pub is_virtual: bool,
    pub is_physical: bool,
    pub is_active_route: bool,
    pub link_speed_bps: Option<u64>,
    pub link_speed_display: String,
    pub ipv4: Option<String>,
    pub ipv6: Option<String>,
    pub gateway: Option<String>,
    pub dns_servers: Vec<String>,
    pub mac_address: Option<String>,
    pub dhcp_enabled: bool,
    pub interface_index: u32,
    pub net_luid: u64,
    pub automatic_metric: Option<bool>,
    pub ipv4_metric: Option<u32>,
}

pub struct RawTypeHints<'a> {
    pub description: &'a str,
    pub pnp_device_id: &'a str,
    pub component_id: &'a str,
    pub driver_name: &'a str,
    pub interface_type: Option<u32>,
    pub ndis_physical_medium: Option<u32>,
    pub virtual_flag: Option<bool>,
    pub hardware_interface: Option<bool>,
    pub connector_present: Option<bool>,
}

pub fn normalize_guid(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .unwrap_or(trimmed);
    let parts: Vec<&str> = inner.split('-').collect();
    let expected = [8, 4, 4, 4, 12];
    let valid = parts.len() == 5
        && parts
            .iter()
            .zip(expected)
            .all(|(p, len)| p.len() == len && p.bytes().all(|b| b.is_ascii_hexdigit()));
    if !valid {
        return Err(AppError::invalid_guid(raw));
    }
    Ok(format!("{{{}}}", inner.to_ascii_uppercase()))
}

pub fn validate_adapter_name(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::invalid_name("Adapter name cannot be empty."));
    }
    if trimmed.chars().count() > 255 {
        return Err(AppError::invalid_name(
            "Adapter name cannot exceed 255 characters.",
        ));
    }
    if trimmed.chars().any(|c| {
        c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    }) {
        return Err(AppError::invalid_name(
            "Adapter name cannot contain \\ / : * ? \" < > | or control characters.",
        ));
    }
    Ok(trimmed.to_owned())
}

pub fn classify_adapter_type(h: &RawTypeHints<'_>) -> AdapterType {
    let desc = h.description.to_ascii_lowercase();
    let pnp = h.pnp_device_id.to_ascii_lowercase();
    let comp = h.component_id.to_ascii_lowercase();
    let drv = h.driver_name.to_ascii_lowercase();

    let vpn_markers = [
        "wireguard",
        "wintun",
        "tailscale",
        "zerotier",
        "openvpn",
        "tap-windows",
        "anyconnect",
        "fortinet",
        "mullvad",
        "nordlynx",
        "protonvpn",
        "cloudflare warp",
        "vpn",
    ];
    if h.interface_type == Some(131)
        || vpn_markers
            .iter()
            .any(|m| desc.contains(m) || comp.contains(m) || drv.contains(m))
    {
        return AdapterType::Vpn;
    }

    let virt_markers = [
        "hyper-v",
        "vethernet",
        "virtualbox",
        "vmware",
        "loopback",
        "npcap",
        "wsl",
    ];
    let non_hw = h.hardware_interface == Some(false) && h.connector_present == Some(false);
    if h.virtual_flag == Some(true)
        || matches!(h.interface_type, Some(24) | Some(53))
        || non_hw
        || virt_markers.iter().any(|m| desc.contains(m))
    {
        return AdapterType::Virtual;
    }

    if h.ndis_physical_medium == Some(10) || desc.contains("bluetooth") || comp.contains("bthpan") {
        return AdapterType::Bluetooth;
    }
    if h.interface_type == Some(71) || matches!(h.ndis_physical_medium, Some(1) | Some(9)) {
        return AdapterType::Wifi;
    }
    if pnp.starts_with("usb\\")
        || comp.starts_with("usb\\")
        || desc.contains("remote ndis")
        || desc.contains("rndis")
    {
        return AdapterType::Usb;
    }
    AdapterType::Ethernet
}

pub fn map_connection_state(
    admin_status: Option<u32>,
    oper_status: Option<u32>,
    media_state: Option<u32>,
) -> (bool, bool, ConnectionState) {
    if admin_status == Some(2) {
        return (false, false, ConnectionState::Disabled);
    }
    let connected = oper_status == Some(1) && media_state != Some(2);
    if connected {
        (true, true, ConnectionState::Connected)
    } else {
        (true, false, ConnectionState::Disconnected)
    }
}

fn format_scaled_speed(value: f64, unit: &str) -> String {
    if (value - value.round()).abs() < 0.05 {
        format!("{} {unit}", value.round() as u64)
    } else {
        format!("{value:.1} {unit}")
    }
}

pub fn format_link_speed(bps: Option<u64>, enabled: bool, connected: bool) -> String {
    let speed = if enabled && connected {
        bps.unwrap_or(0)
    } else {
        0
    };
    if speed >= 1_000_000_000 {
        format_scaled_speed(speed as f64 / 1_000_000_000.0, "Gbps")
    } else if speed >= 1_000_000 {
        format_scaled_speed(speed as f64 / 1_000_000.0, "Mbps")
    } else if speed >= 1_000 {
        format!("{} Kbps", speed / 1_000)
    } else {
        format!("{speed} bps")
    }
}

pub fn format_mac_bytes(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    Some(
        bytes
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join("-"),
    )
}

pub fn format_mac_hex(raw: &str) -> Option<String> {
    let hex: String = raw.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if hex.len() != 12 {
        return None;
    }
    let upper = hex.to_ascii_uppercase();
    Some(
        (0..12)
            .step_by(2)
            .map(|i| &upper[i..i + 2])
            .collect::<Vec<_>>()
            .join("-"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_adapter_types_and_states() {
        let usb = RawTypeHints {
            description: "Remote NDIS based Internet Sharing Device",
            pnp_device_id: "USB\\VID_22B8&PID_2E24\\0000",
            component_id: "USB\\Class_e0",
            driver_name: "usb80236.sys",
            interface_type: Some(6),
            ndis_physical_medium: Some(0),
            virtual_flag: Some(false),
            hardware_interface: Some(true),
            connector_present: Some(true),
        };
        assert_eq!(classify_adapter_type(&usb), AdapterType::Usb);

        let vpn = RawTypeHints {
            description: "Tailscale Tunnel",
            pnp_device_id: "SWD\\WINTUN",
            component_id: "wintun",
            driver_name: "wintun.sys",
            interface_type: Some(53),
            ndis_physical_medium: Some(0),
            virtual_flag: Some(true),
            hardware_interface: Some(false),
            connector_present: Some(false),
        };
        assert_eq!(classify_adapter_type(&vpn), AdapterType::Vpn);
        let wifi = RawTypeHints {
            description: "Intel(R) Wi-Fi 6E AX211",
            pnp_device_id: "PCI\\VEN_8086",
            component_id: "pci\\ven_8086",
            driver_name: "netwtw12.sys",
            interface_type: Some(71),
            ndis_physical_medium: Some(9),
            virtual_flag: Some(false),
            hardware_interface: Some(true),
            connector_present: Some(true),
        };
        assert_eq!(classify_adapter_type(&wifi), AdapterType::Wifi);
        let bt = RawTypeHints {
            description: "Bluetooth Device (Personal Area Network)",
            pnp_device_id: "BTH\\MS_BTHPAN",
            component_id: "ms_bthpan",
            driver_name: "bthpan.sys",
            interface_type: Some(6),
            ndis_physical_medium: Some(10),
            virtual_flag: Some(false),
            hardware_interface: Some(true),
            connector_present: Some(true),
        };
        assert_eq!(classify_adapter_type(&bt), AdapterType::Bluetooth);
        let eth = RawTypeHints {
            description: "Realtek PCIe GbE Family Controller",
            pnp_device_id: "PCI\\VEN_10EC",
            component_id: "pci\\ven_10ec",
            driver_name: "rt640x64.sys",
            interface_type: Some(6),
            ndis_physical_medium: Some(14),
            virtual_flag: Some(false),
            hardware_interface: Some(true),
            connector_present: Some(true),
        };
        assert_eq!(classify_adapter_type(&eth), AdapterType::Ethernet);
        let virt = RawTypeHints {
            description: "vEthernet (WSL)",
            pnp_device_id: "ROOT\\VMS_MP",
            component_id: "vms_mp",
            driver_name: "vmswitch.sys",
            interface_type: Some(6),
            ndis_physical_medium: Some(14),
            virtual_flag: Some(true),
            hardware_interface: Some(false),
            connector_present: Some(false),
        };
        assert_eq!(classify_adapter_type(&virt), AdapterType::Virtual);
        assert_eq!(format_link_speed(Some(100_000), true, true), "100 Kbps");
        assert_eq!(format_link_speed(Some(500), true, true), "500 bps");
        assert_eq!(
            map_connection_state(Some(2), Some(2), Some(2)),
            (false, false, ConnectionState::Disabled)
        );
        assert_eq!(
            map_connection_state(Some(1), Some(1), Some(1)),
            (true, true, ConnectionState::Connected)
        );
        assert_eq!(
            map_connection_state(Some(1), Some(2), Some(2)),
            (true, false, ConnectionState::Disconnected)
        );
        assert_eq!(
            normalize_guid("d3505a73-e1e0-46a1-aa2b-06fab2ea384e"),
            Ok("{D3505A73-E1E0-46A1-AA2B-06FAB2EA384E}".to_owned())
        );
        assert!(normalize_guid("bad-guid' OR 1=1").is_err());
        assert_eq!(
            format_link_speed(Some(2_500_000_000), true, true),
            "2.5 Gbps"
        );
        assert_eq!(format_link_speed(Some(425_984_000), true, true), "426 Mbps");
        assert_eq!(
            format_link_speed(Some(1_000_000_000), false, false),
            "0 bps"
        );
        assert_eq!(
            validate_adapter_name("  Home LAN  "),
            Ok("Home LAN".to_owned())
        );
        assert!(validate_adapter_name("   ").is_err());
        assert!(validate_adapter_name("Bad/Name").is_err());
        assert!(validate_adapter_name("Bad\x00Name").is_err());
        assert!(validate_adapter_name(&"a".repeat(256)).is_err());
        assert_eq!(
            format_mac_hex("2cf05de450cd").as_deref(),
            Some("2C-F0-5D-E4-50-CD")
        );
        assert_eq!(
            format_mac_bytes(&[0xbe, 0xb9, 0x86, 0x02, 0x88, 0xb7]).as_deref(),
            Some("BE-B9-86-02-88-B7")
        );
    }
}
