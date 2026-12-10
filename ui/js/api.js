// NetSwitch | Author: itznan | 2026

function tauriInvoke() {
  const invoke = window.__TAURI__?.core?.invoke;
  if (typeof invoke !== "function") {
    throw new Error("Tauri runtime is not available.");
  }
  return invoke;
}

function formatError(err) {
  if (err && typeof err === "object" && typeof err.message === "string") {
    return err.message;
  }
  return String(err || "An unexpected error occurred.");
}

async function callCommand(name, args) {
  try {
    return await tauriInvoke()(name, args);
  } catch (err) {
    const error = new Error(formatError(err));
    if (err && typeof err === "object" && typeof err.code === "string") {
      error.code = err.code;
    }
    throw error;
  }
}

export const api = {
  listAdapters: () => callCommand("list_adapters"),
  toggleAdapter: (guid, enabled) => callCommand("toggle_adapter", { guid, enabled }),
  useAdapter: (guid) => callCommand("use_adapter", { guid }),
  useOnlyAdapter: (guid) => callCommand("use_only_adapter", { guid }),
  enableAllAdapters: () => callCommand("enable_all_adapters"),
  resetAutomaticPriority: () => callCommand("reset_automatic_priority"),
  renameAdapter: (guid, newName) => callCommand("rename_adapter", { guid, newName }),
  renewDhcp: (guid) => callCommand("renew_dhcp", { guid }),
  flushDns: () => callCommand("flush_dns"),
  forgetWifi: (profileName) => callCommand("forget_wifi", { profileName }),
  runSpeedtest: (ip = null) => callCommand("run_speedtest", { ip }),
  cancelSpeedtest: () => callCommand("cancel_speedtest"),
  installSpeedtestCli: () => callCommand("install_speedtest_cli"),
  getSystemAccent: () => callCommand("get_system_accent").catch(() => null),
};
