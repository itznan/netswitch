// NetSwitch | Author: itznan | 2026

use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: &'static str,
    pub message: String,
}

impl AppError {
    pub fn access_denied(action: &str) -> Self {
        Self {
            code: "ACCESS_DENIED",
            message: format!(
                "Administrator rights are required to {action}. Please relaunch NetSwitch as Administrator."
            ),
        }
    }

    pub fn invalid_guid(guid: &str) -> Self {
        Self {
            code: "INVALID_GUID",
            message: format!("Invalid network adapter identifier: {guid}"),
        }
    }

    pub fn invalid_name(reason: &str) -> Self {
        Self {
            code: "INVALID_NAME",
            message: reason.to_owned(),
        }
    }

    pub fn duplicate_name(name: &str) -> Self {
        Self {
            code: "DUPLICATE_NAME",
            message: format!("Another adapter is already named \"{name}\"."),
        }
    }

    pub fn invalid_operation(message: impl Into<String>) -> Self {
        Self {
            code: "INVALID_OPERATION",
            message: message.into(),
        }
    }

    pub fn not_found(guid: &str) -> Self {
        Self {
            code: "NOT_FOUND",
            message: format!("Network adapter {guid} is no longer present."),
        }
    }

    pub fn not_connected(name: &str) -> Self {
        Self {
            code: "NOT_CONNECTED",
            message: format!(
                "\"{name}\" did not connect in time, so no other adapters were disabled."
            ),
        }
    }

    pub fn wmi(context: &str, err: wmi::WMIError) -> Self {
        let text = err.to_string();
        if text.contains("0x80041003") || text.to_ascii_lowercase().contains("access denied") {
            return Self::access_denied(context);
        }
        Self {
            code: "WMI_ERROR",
            message: format!("Failed to {context} via WMI: {text}"),
        }
    }

    pub fn win32(context: &str, code: u32) -> Self {
        if code == 5 {
            return Self::access_denied(context);
        }
        Self {
            code: "WIN32_ERROR",
            message: format!("Failed to {context} (Windows error {code})."),
        }
    }

    pub fn method_failed(method: &str, name: &str, code: u32) -> Self {
        if code == 5 {
            return Self::access_denied(&format!("{method} \"{name}\""));
        }
        Self {
            code: "METHOD_FAILED",
            message: format!("Windows refused to {method} \"{name}\" (code {code})."),
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
