// NetSwitch | Author: itznan | 2026

import { api } from "./api.js";
import { renderAdapters } from "./render.js";
import { createActionHandlers } from "./actions.js";
import { createSpeedtestController } from "./speedtest.js";
import { closeDropdown, initAllMatrices, openDropdown } from "./transitions.js";

const state = {
  adapters: [],
  showVirtual: false,
  busyGuids: new Map(),
  expandedGuids: new Set(),
  openMenu: null,
  globalBusyLabel: "",
  loadFailed: false,
  refreshInFlight: false,
  generation: 0,
  copiedKey: null,
};

const listEl = document.getElementById("adapter-list");
const mainEl = document.querySelector(".app-main");
const emptyEl = document.getElementById("empty-state");
const headerLoader = document.getElementById("header-loader");
const summaryEl = document.getElementById("adapter-summary");
const footerEl = document.getElementById("disabled-footer");
const errorBanner = document.getElementById("error-banner");
const errorMessage = document.getElementById("error-message");
const refreshIcon = document.getElementById("refresh-icon");
const headerMenuBtn = document.getElementById("btn-header-menu");
const headerMenu = document.getElementById("header-menu");
const menuVirtualBtn = document.getElementById("menu-toggle-virtual");
const menuVirtualCheck = document.getElementById("menu-virtual-check");
const announcer = document.getElementById("live-announcer");
let copyTimer = null;

initAllMatrices();

function render() {
  const headerOpen = state.openMenu?.id === "header";
  if (headerOpen && !headerMenu.classList.contains("is-open")) {
    openDropdown(headerMenu);
  } else if (!headerOpen && headerMenu.classList.contains("is-open")) {
    closeDropdown(headerMenu);
  }
  headerMenuBtn.setAttribute("aria-expanded", String(headerOpen));
  menuVirtualBtn.setAttribute("aria-checked", String(state.showVirtual));
  menuVirtualCheck.textContent = state.showVirtual ? "✓" : "";
  headerLoader.hidden = !state.globalBusyLabel && (state.adapters.length > 0 || state.loadFailed);
  renderAdapters(listEl, emptyEl, summaryEl, footerEl, state);
}

function closeMenus(restoreFocus = false) {
  if (!state.openMenu) return;
  const openId = state.openMenu.id;
  state.openMenu = null;
  render();
  if (restoreFocus) {
    if (openId === "header") {
      headerMenuBtn.focus();
    } else {
      listEl.querySelector(`button[data-action="row-menu"][data-guid="${openId}"]`)?.focus();
    }
  }
}

function toggleRowMenu(guid, triggerBtn) {
  if (state.openMenu?.id === guid) {
    state.openMenu = null;
    render();
    return;
  }
  const btnRect = triggerBtn.getBoundingClientRect();
  const mainRect = mainEl.getBoundingClientRect();
  const up = btnRect.bottom + 132 > mainRect.bottom;
  state.openMenu = { id: guid, up };
  render();
  const menu = listEl.querySelector(`.adapter-row[data-guid="${guid}"] .menu-popover`);
  menu?.querySelector(".menu-item:not(:disabled)")?.focus();
}

function toggleHeaderMenu() {
  if (state.openMenu?.id === "header") {
    closeMenus();
    return;
  }
  state.openMenu = { id: "header", up: false };
  render();
  headerMenu.querySelector(".menu-item:not(:disabled)")?.focus();
}

function showError(msg) {
  errorMessage.textContent = msg;
  errorBanner.hidden = false;
  announcer.textContent = msg;
}

function clearError() {
  errorBanner.hidden = true;
  state.loadFailed = false;
}

function applyAdapters(adapters) {
  state.adapters = adapters;
  state.loadFailed = false;
  render();
}

function setShowVirtual(enabled) {
  state.showVirtual = enabled;
  render();
}

function toggleExpanded(guid) {
  if (state.expandedGuids.has(guid)) {
    state.expandedGuids.delete(guid);
  } else {
    state.expandedGuids.add(guid);
  }
  render();
}

function flashCopied(key, value) {
  state.copiedKey = key;
  announcer.textContent = `Copied ${value}`;
  render();
  if (copyTimer) window.clearTimeout(copyTimer);
  copyTimer = window.setTimeout(() => {
    state.copiedKey = null;
    render();
  }, 1400);
}

refreshIcon.addEventListener("animationend", () => refreshIcon.classList.remove("is-spinning"));

async function refreshAdapters(manual = false) {
  if (manual) {
    refreshIcon.classList.remove("is-spinning");
    refreshIcon.getBoundingClientRect();
    refreshIcon.classList.add("is-spinning");
  }
  if (state.refreshInFlight) return;
  state.refreshInFlight = true;
  const gen = state.generation;
  try {
    const adapters = await api.listAdapters();
    if (state.generation !== gen) return;
    clearError();
    applyAdapters(adapters);
  } catch (err) {
    if (state.generation !== gen) return;
    if (state.adapters.length === 0) state.loadFailed = true;
    showError(err.message);
    render();
  } finally {
    state.refreshInFlight = false;
  }
}

const { handleCardClick, runGlobalAction } = createActionHandlers({
  state,
  render,
  showError,
  clearError,
  applyAdapters,
  toggleExpanded,
  toggleRowMenu,
  closeMenus,
  flashCopied,
  announce: (msg) => {
    announcer.textContent = msg;
  },
});

createSpeedtestController({
  showError,
  clearError,
  announce: (msg) => {
    announcer.textContent = msg;
  },
  getAdapters: () => state.adapters,
});

listEl.addEventListener("click", handleCardClick);
headerMenuBtn.addEventListener("click", toggleHeaderMenu);
menuVirtualBtn.addEventListener("click", () => {
  setShowVirtual(!state.showVirtual);
  closeMenus(true);
});

document.getElementById("btn-empty-show-virtual").addEventListener("click", () => setShowVirtual(true));
document.getElementById("btn-refresh").addEventListener("click", () => refreshAdapters(true));
document.getElementById("btn-empty-refresh").addEventListener("click", () => refreshAdapters(true));
document.getElementById("btn-retry").addEventListener("click", () => refreshAdapters(true));
document.getElementById("btn-dismiss-error").addEventListener("click", clearError);

document.getElementById("btn-enable-all").addEventListener("click", () =>
  runGlobalAction("Enabling all...", api.enableAllAdapters, "Enabled all adapters.")
);
document.getElementById("btn-reset-priority").addEventListener("click", () =>
  runGlobalAction("Resetting priority...", api.resetAutomaticPriority, "Reset adapters to automatic metric priority.")
);
document.getElementById("btn-flush-dns").addEventListener("click", () =>
  runGlobalAction("Flushing DNS...", api.flushDns, "Flushed Windows DNS resolver cache.")
);

document.addEventListener("pointerdown", (e) => {
  if (state.openMenu && !e.target.closest(".menu-wrap")) {
    closeMenus();
  }
});

document.addEventListener("focusin", (e) => {
  if (state.openMenu && !e.target.closest(".menu-wrap")) {
    closeMenus();
  }
});

document.addEventListener("keydown", (e) => {
  if (!state.openMenu) return;
  if (e.key === "Escape") {
    e.preventDefault();
    closeMenus(true);
    return;
  }
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    const activeMenu = e.target.closest('[role="menu"]');
    if (!activeMenu) return;
    const items = [...activeMenu.querySelectorAll(".menu-item:not(:disabled)")];
    if (!items.length) return;
    e.preventDefault();
    const idx = items.indexOf(document.activeElement);
    const nextIdx = e.key === "ArrowDown"
      ? (idx + 1) % items.length
      : (idx <= 0 ? items.length - 1 : idx - 1);
    items[nextIdx].focus();
  }
});

async function init() {
  render();
  await refreshAdapters();
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) refreshAdapters(false);
  });
  window.setInterval(() => {
    if (!document.hidden && !state.openMenu) refreshAdapters(false);
  }, 3000);
}

init();
