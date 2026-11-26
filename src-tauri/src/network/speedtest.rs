// NetSwitch | Author: itznan | 2026

use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::env;
use std::io::{BufRead, BufReader};
use std::net::IpAddr;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static SPEEDTEST_RUNNING: AtomicBool = AtomicBool::new(false);
static SPEEDTEST_CANCELLED: AtomicBool = AtomicBool::new(false);
static ACTIVE_CHILD: Mutex<Option<Child>> = Mutex::new(None);

struct RunGuard;
impl Drop for RunGuard {
    fn drop(&mut self) {
        if let Ok(mut slot) = ACTIVE_CHILD.lock() {
            if let Some(mut child) = slot.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        SPEEDTEST_CANCELLED.store(false, Ordering::SeqCst);
        SPEEDTEST_RUNNING.store(false, Ordering::SeqCst);
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedtestProgress {
    pub phase: String,
    pub progress: f64,
    pub ping_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub download_mbps: Option<f64>,
    pub upload_mbps: Option<f64>,
    pub isp: Option<String>,
    pub server_label: Option<String>,
    pub internal_ip: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedtestResult {
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub packet_loss: Option<f64>,
    pub isp: String,
    pub server_label: String,
    pub internal_ip: Option<String>,
    pub external_ip: Option<String>,
    pub result_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CliLine {
    #[serde(rename = "type")]
    kind: String,
    level: Option<String>,
    message: Option<String>,
    isp: Option<String>,
    #[serde(rename = "packetLoss")]
    packet_loss: Option<f64>,
    ping: Option<CliPing>,
    download: Option<CliTransfer>,
    upload: Option<CliTransfer>,
    interface: Option<CliInterface>,
    server: Option<CliServer>,
    result: Option<CliResultUrl>,
}

#[derive(Debug, Deserialize)]
struct CliPing {
    latency: Option<f64>,
    jitter: Option<f64>,
    progress: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct CliTransfer {
    bandwidth: Option<u64>,
    progress: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CliInterface {
    internal_ip: Option<String>,
    external_ip: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CliServer {
    name: Option<String>,
    location: Option<String>,
    country: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CliResultUrl {
    url: Option<String>,
}

#[derive(Debug)]
enum ParsedLine {
    Progress(SpeedtestProgress),
    Result(SpeedtestResult),
    ErrorLog(String),
    Ignore,
}

fn bps_to_mbps(bytes_per_sec: u64) -> f64 {
    (bytes_per_sec as f64 * 8.0) / 1_000_000.0
}

fn format_server(server: Option<&CliServer>) -> Option<String> {
    let s = server?;
    let parts: Vec<&str> = [
        s.name.as_deref(),
        s.location.as_deref(),
        s.country.as_deref(),
    ]
    .into_iter()
    .flatten()
    .map(str::trim)
    .filter(|p| !p.is_empty())
    .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

fn validate_bind_ip(ip: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(raw) = ip.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let parsed: IpAddr = raw
        .parse()
        .map_err(|_| AppError::invalid_operation(format!("Invalid source IP address: {raw}")))?;
    Ok(Some(parsed.to_string()))
}

fn parse_speedtest_line(line: &str) -> ParsedLine {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return ParsedLine::Ignore;
    }
    let Ok(evt) = serde_json::from_str::<CliLine>(trimmed) else {
        return ParsedLine::Ignore;
    };
    match evt.kind.as_str() {
        "testStart" => ParsedLine::Progress(SpeedtestProgress {
            phase: "starting".into(),
            progress: 0.05,
            ping_ms: None,
            jitter_ms: None,
            download_mbps: None,
            upload_mbps: None,
            isp: evt.isp,
            server_label: format_server(evt.server.as_ref()),
            internal_ip: evt.interface.and_then(|i| i.internal_ip),
        }),
        "ping" => {
            let p = evt.ping.unwrap_or(CliPing {
                latency: None,
                jitter: None,
                progress: None,
            });
            ParsedLine::Progress(SpeedtestProgress {
                phase: "ping".into(),
                progress: p.progress.unwrap_or(0.0).clamp(0.0, 1.0),
                ping_ms: p.latency,
                jitter_ms: p.jitter,
                download_mbps: None,
                upload_mbps: None,
                isp: None,
                server_label: None,
                internal_ip: None,
            })
        }
        "download" => {
            let d = evt.download.unwrap_or(CliTransfer {
                bandwidth: None,
                progress: None,
            });
            ParsedLine::Progress(SpeedtestProgress {
                phase: "download".into(),
                progress: d.progress.unwrap_or(0.0).clamp(0.0, 1.0),
                ping_ms: None,
                jitter_ms: None,
                download_mbps: d.bandwidth.map(bps_to_mbps),
                upload_mbps: None,
                isp: None,
                server_label: None,
                internal_ip: None,
            })
        }
        "upload" => {
            let u = evt.upload.unwrap_or(CliTransfer {
                bandwidth: None,
                progress: None,
            });
            ParsedLine::Progress(SpeedtestProgress {
                phase: "upload".into(),
                progress: u.progress.unwrap_or(0.0).clamp(0.0, 1.0),
                ping_ms: None,
                jitter_ms: None,
                download_mbps: None,
                upload_mbps: u.bandwidth.map(bps_to_mbps),
                isp: None,
                server_label: None,
                internal_ip: None,
            })
        }
        "result" => {
            let ping = evt.ping.as_ref();
            let dl = evt.download.as_ref().and_then(|d| d.bandwidth).unwrap_or(0);
            let ul = evt.upload.as_ref().and_then(|u| u.bandwidth).unwrap_or(0);
            ParsedLine::Result(SpeedtestResult {
                ping_ms: ping.and_then(|p| p.latency).unwrap_or(0.0),
                jitter_ms: ping.and_then(|p| p.jitter).unwrap_or(0.0),
                download_mbps: bps_to_mbps(dl),
                upload_mbps: bps_to_mbps(ul),
                packet_loss: evt.packet_loss,
                isp: evt.isp.unwrap_or_else(|| "Unknown ISP".into()),
                server_label: format_server(evt.server.as_ref())
                    .unwrap_or_else(|| "Speedtest server".into()),
                internal_ip: evt.interface.as_ref().and_then(|i| i.internal_ip.clone()),
                external_ip: evt.interface.and_then(|i| i.external_ip),
                result_url: evt.result.and_then(|r| r.url),
            })
        }
        "log" if evt.level.as_deref() == Some("error") => {
            ParsedLine::ErrorLog(evt.message.unwrap_or_default())
        }
        _ => ParsedLine::Ignore,
    }
}

fn find_in_dir(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("speedtest.exe");
    if direct.is_file() {
        return Some(direct);
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let nested = path.join("speedtest.exe");
            if nested.is_file() {
                return Some(nested);
            }
        }
    }
    None
}

pub fn find_speedtest_exe() -> Option<PathBuf> {
    if let Ok(exe) = env::current_exe() {
        if let Some(sibling) = exe.parent().map(|d| d.join("speedtest.exe")) {
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }
    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            let candidate = dir.join("speedtest.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Some(local_app) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let link = local_app
            .join("Microsoft")
            .join("WinGet")
            .join("Links")
            .join("speedtest.exe");
        if link.is_file() {
            return Some(link);
        }
        let pkgs = local_app.join("Microsoft").join("WinGet").join("Packages");
        if let Ok(entries) = std::fs::read_dir(&pkgs) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if name.starts_with("ookla.speedtest.cli") {
                    if let Some(found) = find_in_dir(&entry.path()) {
                        return Some(found);
                    }
                }
            }
        }
    }
    if let Some(profile) = env::var_os("USERPROFILE").map(PathBuf::from) {
        let scoop = profile.join("scoop").join("shims").join("speedtest.exe");
        if scoop.is_file() {
            return Some(scoop);
        }
    }
    let choco = PathBuf::from(r"C:\ProgramData\chocolatey\bin\speedtest.exe");
    choco.is_file().then_some(choco)
}

fn build_args(bind_ip: Option<&str>) -> Vec<String> {
    let mut args = vec![
        "-f".into(),
        "jsonl".into(),
        "--progress-update-interval=250".into(),
        "--accept-license".into(),
        "--accept-gdpr".into(),
    ];
    if let Some(ip) = bind_ip {
        args.push("--ip".into());
        args.push(ip.into());
    }
    args
}

pub fn run_speedtest_sync(
    app: &AppHandle,
    ip: Option<String>,
) -> Result<SpeedtestResult, AppError> {
    let bind_ip = validate_bind_ip(ip.as_deref())?;
    let exe = find_speedtest_exe().ok_or_else(|| AppError {
        code: "SPEEDTEST_NOT_FOUND",
        message: "Ookla Speedtest CLI (speedtest.exe) was not found on this PC.".into(),
    })?;

    if SPEEDTEST_RUNNING.swap(true, Ordering::SeqCst) {
        return Err(AppError::invalid_operation(
            "A speed test is already in progress.",
        ));
    }
    let _guard = RunGuard;
    SPEEDTEST_CANCELLED.store(false, Ordering::SeqCst);

    let mut cmd = Command::new(&exe);
    cmd.args(build_args(bind_ip.as_deref()))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().map_err(|err| {
        AppError::invalid_operation(format!("Failed to launch Speedtest CLI: {err}"))
    })?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| AppError::invalid_operation("Failed to capture Speedtest CLI output."))?;
    let stderr = child.stderr.take();

    *ACTIVE_CHILD.lock().unwrap_or_else(|p| p.into_inner()) = Some(child);

    let stderr_handle = stderr.map(|err_pipe| {
        std::thread::spawn(move || {
            let mut text = String::new();
            let mut reader = BufReader::new(err_pipe);
            let _ = std::io::Read::read_to_string(&mut reader, &mut text);
            text
        })
    });

    let mut final_result = None;
    let mut last_error_log = None;
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        match parse_speedtest_line(&line) {
            ParsedLine::Progress(progress) => {
                let _ = app.emit("speedtest-progress", &progress);
            }
            ParsedLine::Result(res) => final_result = Some(res),
            ParsedLine::ErrorLog(msg) => {
                if !msg.trim().is_empty() {
                    last_error_log = Some(msg);
                }
            }
            ParsedLine::Ignore => {}
        }
    }

    let status = ACTIVE_CHILD
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .take()
        .map(|mut c| c.wait())
        .transpose()
        .map_err(|err| {
            AppError::invalid_operation(format!("Speedtest process wait failed: {err}"))
        })?;
    let stderr_text = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    if SPEEDTEST_CANCELLED.load(Ordering::SeqCst) {
        return Err(AppError {
            code: "CANCELLED",
            message: "Speed test stopped.".into(),
        });
    }

    if let Some(res) = final_result {
        if status.is_some_and(|s| s.success()) {
            return Ok(res);
        }
    }

    let detail = last_error_log
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            let s = stderr_text.trim();
            (!s.is_empty()).then(|| s.to_owned())
        })
        .unwrap_or_else(|| "Check your internet connection and try again.".into());
    Err(AppError::invalid_operation(format!(
        "Speed test failed: {detail}"
    )))
}

pub fn cancel_speedtest_sync() -> Result<(), AppError> {
    if !SPEEDTEST_RUNNING.load(Ordering::SeqCst) {
        return Ok(());
    }
    SPEEDTEST_CANCELLED.store(true, Ordering::SeqCst);
    if let Some(child) = ACTIVE_CHILD
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_mut()
    {
        let _ = child.kill();
    }
    Ok(())
}

pub fn install_speedtest_cli_sync() -> Result<(), AppError> {
    if find_speedtest_exe().is_some() {
        return Ok(());
    }
    let output = Command::new("winget")
        .args([
            "install",
            "-e",
            "--id",
            "Ookla.Speedtest.CLI",
            "--silent",
            "--accept-package-agreements",
            "--accept-source-agreements",
        ])
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|err| {
            AppError::invalid_operation(format!(
                "Could not launch winget to install Ookla Speedtest CLI: {err}"
            ))
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let msg = if !stderr.trim().is_empty() {
            stderr.trim().to_owned()
        } else {
            stdout.trim().to_owned()
        };
        return Err(AppError::invalid_operation(format!(
            "Failed to install Ookla Speedtest CLI: {msg}"
        )));
    }
    if find_speedtest_exe().is_none() {
        return Err(AppError::invalid_operation(
            "Ookla Speedtest CLI installer finished, but speedtest.exe was not found.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_bytes_per_sec_to_mbps() {
        assert!((bps_to_mbps(125_000) - 1.0).abs() < 1e-9);
        assert!((bps_to_mbps(23_687_705) - 189.50164).abs() < 1e-6);
    }

    #[test]
    fn validates_optional_bind_ip() {
        assert_eq!(validate_bind_ip(None).ok(), Some(None));
        assert_eq!(validate_bind_ip(Some("  ")).ok(), Some(None));
        assert_eq!(
            validate_bind_ip(Some("10.77.234.62")).ok(),
            Some(Some("10.77.234.62".into()))
        );
        assert!(validate_bind_ip(Some("not-an-ip --flag")).is_err());
    }

    #[test]
    fn parses_real_ookla_jsonl_events() {
        let dl = r#"{"type":"download","download":{"bandwidth":25000000,"bytes":5000000,"elapsed":1000,"progress":0.5}}"#;
        match parse_speedtest_line(dl) {
            ParsedLine::Progress(p) => {
                assert_eq!(p.phase, "download");
                assert!((p.progress - 0.5).abs() < 1e-6);
                assert!((p.download_mbps.unwrap_or(0.0) - 200.0).abs() < 1e-6);
            }
            _ => panic!("expected download progress"),
        }

        let err_log = r#"{"type":"log","message":"Error: [0] Unknown error","level":"error"}"#;
        match parse_speedtest_line(err_log) {
            ParsedLine::ErrorLog(msg) => assert!(msg.contains("Unknown error")),
            _ => panic!("expected error log"),
        }

        let final_json = r#"{"type":"result","ping":{"jitter":4.5,"latency":32.1},"download":{"bandwidth":23687705},"upload":{"bandwidth":497669},"packetLoss":0,"isp":"Airtel","interface":{"internalIp":"10.77.234.62","externalIp":"223.191.73.222"},"server":{"name":"Bharti Airtel","location":"Rajkot","country":"India"},"result":{"url":"https://www.speedtest.net/result/c/abc"}}"#;
        match parse_speedtest_line(final_json) {
            ParsedLine::Result(r) => {
                assert_eq!(r.isp, "Airtel");
                assert_eq!(r.server_label, "Bharti Airtel · Rajkot · India");
                assert!((r.ping_ms - 32.1).abs() < 1e-6);
                assert!((r.upload_mbps - 3.981352).abs() < 1e-6);
                assert_eq!(r.internal_ip.as_deref(), Some("10.77.234.62"));
                assert_eq!(
                    r.result_url.as_deref(),
                    Some("https://www.speedtest.net/result/c/abc")
                );
            }
            _ => panic!("expected final result"),
        }
    }

    #[test]
    #[ignore = "Requires Ookla Speedtest CLI installed on this machine"]
    fn live_finds_installed_speedtest_cli() {
        let found = find_speedtest_exe();
        println!("Detected speedtest CLI: {found:?}");
        assert!(found.is_some());
    }
}
