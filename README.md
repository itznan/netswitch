# NetSwitch

A minimal Windows 11 desktop utility built with **Rust**, **Tauri v2**, and **vanilla ES modules** to inspect network adapters, toggle them on or off, switch which interface carries your internet route, and run live internet speed tests.

Author: **itznan** · Year: **2026** · License: [MIT](LICENSE)

---

## Features

- **Hardware-Stable Adapter Discovery** — Enumerates all non-hidden network adapters via WMI (`root\StandardCimv2`, `MSFT_NetAdapter`) plus Win32 IP Helper (`GetAdaptersAddresses`), keeping disabled adapters visible and keyed strictly by `InterfaceGuid`.
- **Instant Active Route View** — Highlights the interface carrying default traffic (`GetBestInterfaceEx`) with a left accent indicator and **Active** label, showing type, link speed, and IPv4 address on one clean row.
- **One-Click Route Switching** — **Use this** sets `SetIpInterfaceEntry` on IPv4 and IPv6 (`UseAutomaticMetric = false`, `Metric = 1`) and returns other interfaces to automatic metric.
- **Per-Adapter Overflow Actions (`⋯`)**:
  - **Use only this** — Enables the target adapter, waits for connectivity, promotes its route metric, then disables other physical adapters (rolling back nothing if connection fails).
  - **Renew IP** — Releases and renews DHCP lease (`IpReleaseAddress` / `IpRenewAddress`).
  - **Rename** — Updates the Windows connection name via `MSFT_NetAdapter.Rename` with inline validation.
- **On/Off Toggle** — Persists adapter enable/disable state at the Windows OS level, with a safety confirmation dialog before disabling the last connected adapter.
- **Expandable Two-Column Details** — Click any adapter row to inspect and click-to-copy Gateway, DNS, IPv4, IPv6, MAC, IP assignment, and priority metric.
- **Integrated Speed Test CLI** — Streams live **Ookla Speedtest CLI** (`speedtest.exe -f jsonl`) ping/jitter, download, upload, packet loss, and IP results with cancellation support and one-click WinGet installation fallback (`Ookla.Speedtest.CLI`).
- **System Tray Quick-Switcher** — Switch active routes, enable all adapters, reset metrics, flush DNS, or hide/reopen the window right from the tray.
- **Overflow Utilities (`⋯`)** — Toggle virtual adapter visibility, **Enable all**, **Reset to automatic priority**, and **Flush DNS** (`DnsFlushResolverCache`).
- **Windows 11 Fluent Dark UI** — Flat `#11171B` / `#242A2E` OKLCH dark palette, WebView2 GPU rasterization (`--enable-gpu-rasterization`), reduced-motion-safe CSS transitions, zero remote runtime dependencies, and embedded `requireAdministrator` + Common Controls v6 manifest.

---

## Prerequisites

- **Windows 11 (x64)** with Microsoft Edge WebView2 Runtime (preinstalled on Windows 11).
- **Rust** (stable MSVC toolchain) & **Visual Studio Build Tools** (Desktop development with C++ + Windows SDK).
- **Tauri CLI v2**:
  ```powershell
  cargo install tauri-cli --version "^2" --locked
  ```
- **Optional — Ookla Speedtest CLI** (required only for the **Speed test** panel; can also be installed directly from inside NetSwitch):
  ```powershell
  winget install -e --id Ookla.Speedtest.CLI
  ```
- **Administrator privileges** when running NetSwitch (required by WMI `Enable`/`Disable`/`Rename`, `SetIpInterfaceEntry`, DHCP renew, and DNS flush; embedded in [src-tauri/app.manifest](src-tauri/app.manifest)).

---

## Development & Verification

Run from an **elevated (Administrator)** terminal so privileged Windows networking calls succeed:

```powershell
# UI JavaScript syntax checks (requires Node.js)
Get-ChildItem ui\js\*.js | ForEach-Object { node --check $_.FullName }

# Rust formatting, linting, and unit tests
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --lib

# Launch in dev mode
cargo tauri dev
```

*(Optionally run `cargo test --lib -- --ignored --nocapture` to verify live local WMI enumeration and `speedtest.exe` detection.)*

---

## Build & Installer

```powershell
cd src-tauri
cargo tauri build
```

Release artifacts:
- Standalone executable: `src-tauri/target/release/netswitch.exe`
- NSIS Installer: `src-tauri/target/release/bundle/nsis/NetSwitch_<version>_x64-setup.exe`

---

## Persistence & Recovery

- **Adapter On/Off state:** Disabled adapters stay off after NetSwitch exits and across Windows restarts.
- **Interface metrics (`SetIpInterfaceEntry`):** Written to the Windows persistent NSI store unless overridden later by VPN software or driver/hardware re-enumeration.
- **If all adapters were disabled:** Open the **`⋯`** menu → **Enable all** (and **Reset to automatic priority** if needed), or re-enable via Windows `ncpa.cpl` / Settings, or run in an elevated PowerShell:
  ```powershell
  Get-NetAdapter | Where-Object Status -eq 'Disabled' | Enable-NetAdapter -Confirm:$false
  Set-NetIPInterface -AutomaticMetric Enabled
  ```
