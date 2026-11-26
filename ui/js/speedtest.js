// NetSwitch | Author: itznan | 2026

import { api } from "./api.js";
import { cancelStream, populateMatrix, setPopDigits, streamText, swapText } from "./transitions.js";

export function createSpeedtestController({ showError, clearError, announce, getAdapters }) {
  const panel = document.getElementById("speedtest-panel");
  const loader = document.getElementById("speedtest-loader");
  const metaEl = document.getElementById("speedtest-meta");
  const progressFill = document.getElementById("speedtest-progress-fill");
  const pingEl = document.getElementById("speedtest-ping");
  const downloadEl = document.getElementById("speedtest-download");
  const uploadEl = document.getElementById("speedtest-upload");
  const extraEl = document.getElementById("speedtest-extra");
  const runToolbarBtn = document.getElementById("btn-speedtest");
  const stopBtn = document.getElementById("btn-speedtest-stop");
  const installBtn = document.getElementById("btn-speedtest-install");
  const installLabel = document.getElementById("speedtest-install-label");
  const closeBtn = document.getElementById("btn-speedtest-close");

  populateMatrix(loader);

  let running = false;
  let installing = false;
  let panelHideTimer = null;
  let metaText = "";
  let metaParts = { isp: null, serverLabel: null };
  let popped = { ping: false, download: false, upload: false };

  function setProgress(ratio) {
    const clamped = Math.max(0, Math.min(1, Number(ratio) || 0));
    progressFill.style.transform = `scaleX(${clamped})`;
  }

  function showMeta(text, animate = true) {
    if (text === metaText) return;
    metaText = text;
    streamText(metaEl, text, { animate });
  }

  function setControls({ isRunning, needsInstall = false }) {
    running = isRunning;
    runToolbarBtn.disabled = isRunning || installing;
    loader.hidden = !isRunning && !installing;
    stopBtn.hidden = !isRunning;
    stopBtn.disabled = !isRunning;
    installBtn.hidden = !needsInstall;
    closeBtn.hidden = isRunning;
  }

  function openPanel() {
    if (panelHideTimer) {
      window.clearTimeout(panelHideTimer);
      panelHideTimer = null;
    }
    if (panel.hidden) {
      panel.hidden = false;
      panel.dataset.open = "false";
      void panel.offsetHeight;
    }
    panel.dataset.open = "true";
  }

  function resetMetrics() {
    metaParts = { isp: null, serverLabel: null };
    metaText = "";
    popped = { ping: false, download: false, upload: false };
    setPopDigits(pingEl, null, "", { animate: false });
    setPopDigits(downloadEl, null, "", { animate: false });
    setPopDigits(uploadEl, null, "", { animate: false });
    cancelStream(extraEl);
    extraEl.textContent = "";
    extraEl.hidden = true;
    setProgress(0.03);
  }

  function handleProgress(evt) {
    if (!running || !evt) return;
    if (evt.isp) metaParts.isp = evt.isp;
    if (evt.serverLabel) metaParts.serverLabel = evt.serverLabel;
    if (metaParts.isp || metaParts.serverLabel) {
      showMeta([metaParts.isp, metaParts.serverLabel].filter(Boolean).join(" · "), true);
    }
    if (evt.internalIp && extraEl.hidden) {
      extraEl.hidden = false;
      streamText(extraEl, `IP ${evt.internalIp}`, { animate: true });
    }

    if (evt.phase === "starting") {
      setProgress(0.05);
    } else if (evt.phase === "ping") {
      setProgress(0.05 + evt.progress * 0.15);
      if (evt.pingMs != null) {
        setPopDigits(pingEl, evt.pingMs.toFixed(1), "ms", { animate: !popped.ping });
        popped.ping = true;
      }
    } else if (evt.phase === "download") {
      setProgress(0.2 + evt.progress * 0.4);
      if (evt.downloadMbps != null) {
        setPopDigits(downloadEl, evt.downloadMbps.toFixed(1), "Mbps", { animate: !popped.download });
        popped.download = true;
      }
    } else if (evt.phase === "upload") {
      setProgress(0.6 + evt.progress * 0.4);
      if (evt.uploadMbps != null) {
        setPopDigits(uploadEl, evt.uploadMbps.toFixed(1), "Mbps", { animate: !popped.upload });
        popped.upload = true;
      }
    }
  }

  async function start() {
    if (running || installing) return;
    clearError();
    openPanel();
    resetMetrics();
    setControls({ isRunning: true });

    const active = getAdapters().find((a) => a.isActiveRoute);
    showMeta(
      active
        ? `Testing via ${active.name}${active.ipv4 ? ` · ${active.ipv4}` : ""}...`
        : "Selecting nearest Speedtest server...",
      true
    );

    try {
      const res = await api.runSpeedtest(null);
      setProgress(1);
      showMeta([res.isp, res.serverLabel].filter(Boolean).join(" · "), true);
      setPopDigits(pingEl, res.pingMs.toFixed(1), "ms", { animate: true });
      setPopDigits(downloadEl, res.downloadMbps.toFixed(1), "Mbps", { animate: true });
      setPopDigits(uploadEl, res.uploadMbps.toFixed(1), "Mbps", { animate: true });

      const ipText = res.externalIp || res.internalIp;
      const lossText = `${(res.packetLoss ?? 0).toFixed(1)}% packet loss`;
      extraEl.hidden = false;
      streamText(extraEl, [ipText ? `IP ${ipText}` : null, lossText].filter(Boolean).join(" · "), {
        animate: true,
      });
      setControls({ isRunning: false });
      announce(
        `Speed test finished: ${res.downloadMbps.toFixed(1)} Mbps download, ${res.uploadMbps.toFixed(1)} Mbps upload, ping ${res.pingMs.toFixed(1)} ms.`
      );
    } catch (err) {
      if (err.code === "SPEEDTEST_NOT_FOUND") {
        showMeta("Ookla Speedtest CLI is not installed on this PC yet.", true);
        setProgress(0);
        setControls({ isRunning: false, needsInstall: true });
        return;
      }
      if (err.code === "CANCELLED") {
        showMeta("Speed test stopped", true);
        setProgress(0);
        setControls({ isRunning: false });
        return;
      }
      showMeta("Speed test could not complete", true);
      setProgress(0);
      setControls({ isRunning: false });
      showError(err.message);
    }
  }

  async function stop() {
    if (!running) return;
    stopBtn.disabled = true;
    showMeta("Stopping speed test...", false);
    await api.cancelSpeedtest().catch(() => {});
  }

  async function installCli() {
    if (installing || running) return;
    installing = true;
    installBtn.disabled = true;
    swapText(installLabel, "Installing...");
    showMeta("Installing Ookla.Speedtest.CLI via WinGet...", true);
    setControls({ isRunning: false, needsInstall: true });
    try {
      await api.installSpeedtestCli();
      installing = false;
      installBtn.disabled = false;
      swapText(installLabel, "Install Speedtest CLI", { animate: false });
      await start();
    } catch (err) {
      installing = false;
      installBtn.disabled = false;
      swapText(installLabel, "Install Speedtest CLI");
      showMeta("Speedtest CLI installation failed", true);
      setControls({ isRunning: false, needsInstall: true });
      showError(err.message);
    }
  }

  function close() {
    if (running) stop();
    panel.dataset.open = "false";
    panelHideTimer = window.setTimeout(() => {
      if (panel.dataset.open === "false") panel.hidden = true;
      panelHideTimer = null;
    }, 220);
  }

  const listen = window.__TAURI__?.event?.listen;
  if (typeof listen === "function") {
    listen("speedtest-progress", (e) => handleProgress(e.payload));
  }

  runToolbarBtn.addEventListener("click", start);
  stopBtn.addEventListener("click", stop);
  installBtn.addEventListener("click", installCli);
  closeBtn.addEventListener("click", close);

  return { start };
}
