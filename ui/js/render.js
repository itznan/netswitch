// NetSwitch | Author: itznan | 2026

import {
  closeDropdown,
  hideStagger,
  openDropdown,
  populateMatrix,
  reorderChildren,
  revealSkeleton,
  revealStagger,
  swapText,
} from "./transitions.js";

const TYPE_SVG = {
  Ethernet: `<rect x="3" y="4" width="14" height="10" rx="2" stroke="currentColor" stroke-width="1.5"/><path d="M7 14v3M13 14v3M5.5 17h9" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>`,
  "Wi-Fi": `<path d="M3.5 8.5a9.5 9.5 0 0 1 13 0M6.2 11.4a5.7 5.7 0 0 1 7.6 0M9 14.3a1.5 1.5 0 0 1 2 0" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/><circle cx="10" cy="16.4" r="1" fill="currentColor"/>`,
  USB: `<path d="M10 3v12M10 3l-2 2.5M10 3l2 2.5M6.5 9.5v2L10 14M13.5 8.5v3L10 14" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/><circle cx="10" cy="16.5" r="1.4" fill="currentColor"/>`,
  Bluetooth: `<path d="M6.5 6.5 13.5 13.5 10 17V3l3.5 3.5-7 7" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>`,
  VPN: `<path d="M10 2.5 16 5v4.8c0 3.8-2.5 6.6-6 7.7-3.5-1.1-6-3.9-6-7.7V5l6-2.5Z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/><path d="M8 10.2 9.5 11.7 12.5 8.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>`,
  Virtual: `<rect x="3" y="4" width="9" height="8" rx="1.5" stroke="currentColor" stroke-width="1.5"/><rect x="8" y="8" width="9" height="8" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.5"/>`,
};

const CHEVRON_SVG = `<path d="M4 6.5L8 10.5L12 6.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>`;
const DOTS_SVG = `<circle cx="4.5" cy="10" r="1.35" fill="currentColor"/><circle cx="10" cy="10" r="1.35" fill="currentColor"/><circle cx="15.5" cy="10" r="1.35" fill="currentColor"/>`;

const DETAIL_FIELDS = [
  ["gw", "Gateway"],
  ["dns", "DNS"],
  ["ip4", "IPv4"],
  ["ip6", "IPv6"],
  ["mac", "MAC"],
  ["dhcp", "IP assignment"],
  ["prio", "Priority"],
];

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function makeSvg(inner, size = 18, viewBox = "0 0 20 20") {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("width", String(size));
  svg.setAttribute("height", String(size));
  svg.setAttribute("viewBox", viewBox);
  svg.setAttribute("fill", "none");
  svg.setAttribute("aria-hidden", "true");
  svg.innerHTML = inner;
  return svg;
}

function formatMetaLine(adapter) {
  if (!adapter.enabled) return `${adapter.adapterType} · Disabled`;
  if (!adapter.connected) return `${adapter.adapterType} · Disconnected`;
  const speed = adapter.linkSpeedDisplay && adapter.linkSpeedDisplay !== "0 bps"
    ? adapter.linkSpeedDisplay
    : null;
  return [adapter.adapterType, speed, adapter.ipv4].filter(Boolean).join(" · ");
}

function formatPriority(adapter) {
  if (!adapter.enabled) return "Inactive";
  if (adapter.ipv4Metric == null) return "Auto";
  return adapter.automaticMetric
    ? `${adapter.ipv4Metric} (Auto)`
    : `${adapter.ipv4Metric} (Preferred)`;
}

function makeMenuItem(label, action, guid) {
  const item = el("button", "menu-item", label);
  item.type = "button";
  item.setAttribute("role", "menuitem");
  item.dataset.action = action;
  item.dataset.guid = guid;
  return item;
}

function createRow(guid) {
  const row = el("div", "adapter-row t-acc");
  row.dataset.guid = guid;
  row.dataset.open = "false";

  const bar = el("div", "row-bar");

  const trigger = el("button", "row-trigger t-acc-head");
  trigger.type = "button";
  trigger.dataset.action = "details";
  trigger.dataset.guid = guid;
  trigger.setAttribute("aria-expanded", "false");

  const chevron = el("span", "row-chevron t-acc-chevron");
  chevron.append(makeSvg(CHEVRON_SVG, 16, "0 0 16 16"));

  const iconWrap = el("span", "type-icon");
  const summary = el("span", "row-summary");
  const titleLine = el("span", "row-title-line");
  const nameEl = el("span", "adapter-name t-text-swap");
  const activeLabel = el("span", "active-label", "Active");
  activeLabel.hidden = true;

  const busyEl = el("span", "busy-label");
  busyEl.hidden = true;
  const matrix = el("span", "t-matrix");
  matrix.setAttribute("data-variant", "scan");
  matrix.setAttribute("aria-hidden", "true");
  populateMatrix(matrix);
  const busyText = el("span", "t-shimmer");
  busyEl.append(matrix, busyText);

  titleLine.append(nameEl, activeLabel, busyEl);
  const metaEl = el("span", "adapter-meta t-text-swap");
  summary.append(titleLine, metaEl);
  trigger.append(chevron, iconWrap, summary);

  const controls = el("div", "row-controls");

  const useBtn = el("button", "btn btn-outline-accent", "Use this");
  useBtn.type = "button";
  useBtn.dataset.action = "use";
  useBtn.dataset.guid = guid;

  const toggle = el("button", "switch t-toggle");
  toggle.type = "button";
  toggle.setAttribute("role", "switch");
  toggle.dataset.action = "toggle";
  toggle.dataset.guid = guid;
  toggle.append(el("span", "switch-thumb t-toggle-thumb"));

  const menuWrap = el("div", "menu-wrap");
  const menuBtn = el("button", "btn-icon");
  menuBtn.type = "button";
  menuBtn.dataset.action = "row-menu";
  menuBtn.dataset.guid = guid;
  menuBtn.title = "More adapter actions";
  menuBtn.setAttribute("aria-haspopup", "menu");
  menuBtn.setAttribute("aria-expanded", "false");
  menuBtn.append(makeSvg(DOTS_SVG, 16));

  const menu = el("div", "menu-popover t-dropdown");
  menu.setAttribute("role", "menu");
  menu.dataset.origin = "top-right";

  const useOnlyItem = makeMenuItem("Use only this", "use-only", guid);
  const renewItem = makeMenuItem("Renew IP", "renew-dhcp", guid);
  const renameItem = makeMenuItem("Rename", "rename", guid);
  menu.append(useOnlyItem, renewItem, renameItem);
  menuWrap.append(menuBtn, menu);

  controls.append(useBtn, toggle, menuWrap);
  bar.append(trigger, controls);

  const accPanel = el("div", "t-acc-panel");
  const accInner = el("div", "t-acc-panel-inner");
  const drawer = el("div", "details-drawer");

  const detailRefs = {};
  for (const [field, label] of DETAIL_FIELDS) {
    const cell = el("div", "detail-row");
    const keyEl = el("span", "detail-key", label);
    const copyBtn = el("button", "detail-copy");
    copyBtn.type = "button";
    copyBtn.dataset.action = "copy-val";
    copyBtn.dataset.guid = guid;
    copyBtn.dataset.field = field;
    const copyText = el("span", "t-text-swap");
    copyBtn.append(copyText);
    const staticVal = el("span", "detail-value");
    cell.append(keyEl, copyBtn, staticVal);
    drawer.append(cell);
    detailRefs[field] = { label, copyBtn, copyText, staticVal };
  }

  accInner.append(drawer);
  accPanel.append(accInner);
  row.append(bar, accPanel);

  row._refs = {
    trigger,
    iconWrap,
    nameEl,
    activeLabel,
    busyEl,
    busyText,
    metaEl,
    useBtn,
    toggle,
    menuBtn,
    menu,
    useOnlyItem,
    renewItem,
    renameItem,
    accPanel,
    detailRefs,
    adapterType: null,
  };
  return row;
}

function syncRow(row, adapter, { busyLabel, copiedHere, isExpanded, isMenuOpen, menuUp }) {
  const r = row._refs;
  const sig = JSON.stringify([adapter, busyLabel, copiedHere, isExpanded, isMenuOpen, menuUp]);
  if (row.dataset.sig === sig) return;
  const animateText = Boolean(row.dataset.sig);

  row.className = `adapter-row t-acc${adapter.isActiveRoute ? " is-active" : ""}${!adapter.enabled ? " is-disabled" : ""}`;
  row.dataset.open = String(isExpanded);
  r.accPanel.inert = !isExpanded;
  r.trigger.setAttribute("aria-expanded", String(isExpanded));
  r.trigger.setAttribute("aria-label", `Toggle details for ${adapter.name}`);
  r.trigger.title = isExpanded ? "Hide adapter details" : "Show adapter details";

  if (r.adapterType !== adapter.adapterType) {
    r.adapterType = adapter.adapterType;
    r.iconWrap.replaceChildren(makeSvg(TYPE_SVG[adapter.adapterType] ?? TYPE_SVG.Ethernet, 18));
  }

  swapText(r.nameEl, adapter.name, { animate: animateText });
  r.nameEl.title = adapter.name;
  r.activeLabel.hidden = !adapter.isActiveRoute;
  r.busyEl.hidden = !busyLabel;
  r.busyText.textContent = busyLabel;
  r.busyText.dataset.text = busyLabel;

  const metaText = formatMetaLine(adapter);
  swapText(r.metaEl, metaText, { animate: animateText });
  r.metaEl.title = metaText;

  const showUse = adapter.enabled && adapter.connected && !adapter.isActiveRoute;
  r.useBtn.hidden = !showUse;
  r.useBtn.disabled = Boolean(busyLabel);
  r.useBtn.title = `Route internet traffic through ${adapter.name}`;
  r.useBtn.setAttribute("aria-label", `Use ${adapter.name} for internet`);

  const nextOn = String(adapter.enabled);
  const prevOn = r.toggle.dataset.on;
  if (prevOn && prevOn !== nextOn) {
    r.toggle.classList.add("is-init");
  }
  r.toggle.dataset.on = nextOn;
  r.toggle.setAttribute("aria-checked", nextOn);
  r.toggle.setAttribute("aria-label", `${adapter.enabled ? "Disable" : "Enable"} ${adapter.name}`);
  r.toggle.title = adapter.enabled ? `Disable ${adapter.name}` : `Enable ${adapter.name}`;
  r.toggle.disabled = Boolean(busyLabel);

  r.menuBtn.setAttribute("aria-label", `More actions for ${adapter.name}`);
  r.menuBtn.setAttribute("aria-expanded", String(isMenuOpen));
  r.menu.setAttribute("aria-label", `Actions for ${adapter.name}`);
  r.menu.classList.toggle("is-up", menuUp);
  r.menu.dataset.origin = menuUp ? "bottom-right" : "top-right";

  if (isMenuOpen && !r.menu.classList.contains("is-open")) {
    openDropdown(r.menu);
  } else if (!isMenuOpen && r.menu.classList.contains("is-open")) {
    closeDropdown(r.menu);
  }

  r.useOnlyItem.disabled = Boolean(busyLabel);
  r.useOnlyItem.title = "Switch internet solely to this adapter and disable other physical adapters";
  r.renewItem.disabled = Boolean(busyLabel) || !adapter.enabled || !adapter.dhcpEnabled;
  r.renewItem.title = !adapter.enabled
    ? "Adapter is disabled"
    : adapter.dhcpEnabled
      ? "Release and renew DHCP lease"
      : "Static IP configured (DHCP disabled)";
  r.renameItem.disabled = Boolean(busyLabel);
  r.renameItem.title = "Rename adapter connection in Windows";

  const detailValues = {
    gw: adapter.gateway ?? "None",
    dns: adapter.dnsServers.length ? adapter.dnsServers.join(", ") : "None",
    ip4: adapter.ipv4 ?? "None",
    ip6: adapter.ipv6 ?? "None",
    mac: adapter.macAddress ?? "Unavailable",
    dhcp: adapter.dhcpEnabled ? "DHCP (Automatic)" : "Static / Unbound",
    prio: formatPriority(adapter),
  };

  for (const [field, value] of Object.entries(detailValues)) {
    const ref = r.detailRefs[field];
    const copyable = value !== "None" && value !== "Unavailable";
    const isCopied = copiedHere === `${adapter.guid}:${field}`;
    const wasCopyHidden = ref.copyBtn.hidden;
    ref.copyBtn.hidden = !copyable;
    ref.staticVal.hidden = copyable;
    if (copyable) {
      swapText(ref.copyText, isCopied ? "Copied" : value, {
        animate: animateText && isExpanded && !wasCopyHidden,
      });
      ref.copyBtn.className = `detail-copy${isCopied ? " is-copied" : ""}`;
      ref.copyBtn.dataset.copy = value;
      ref.copyBtn.title = `Copy ${ref.label}: ${value}`;
      ref.copyBtn.setAttribute("aria-label", `Copy ${ref.label}: ${value}`);
    } else {
      ref.staticVal.textContent = value;
    }
  }

  row.dataset.sig = sig;
}

export function renderAdapters(listEl, emptyEl, summaryEl, footerEl, state) {
  const stageEl = document.getElementById("adapter-stage");
  const skeletonEl = document.getElementById("adapter-skeleton");

  if (state.hasLoaded === false && !state.loadFailed) {
    swapText(summaryEl, state.globalBusyLabel || "Scanning...");
    footerEl.hidden = true;
    emptyEl.hidden = true;
    if (stageEl) {
      stageEl.hidden = false;
      stageEl.classList.remove("is-revealed");
    }
    listEl.hidden = false;
    if (skeletonEl) skeletonEl.hidden = false;
    return;
  }

  const visible = state.showVirtual ? state.adapters : state.adapters.filter((a) => !a.isVirtual);
  const connected = visible.filter((a) => a.enabled && a.connected).length;
  const nextSummary = state.globalBusyLabel
    ? state.globalBusyLabel
    : state.loadFailed
      ? "Unavailable"
      : `${connected} of ${visible.length} connected`;
  swapText(summaryEl, nextSummary);

  footerEl.hidden = !visible.some((a) => !a.enabled);

  if (visible.length === 0 && !state.loadFailed) {
    listEl.replaceChildren();
    listEl.hidden = true;
    if (stageEl) stageEl.hidden = true;
    revealSkeleton(stageEl, skeletonEl, { animate: false });
    const wasEmptyHidden = emptyEl.hidden;
    emptyEl.hidden = false;
    const onlyVirtualHidden = !state.showVirtual && state.adapters.some((a) => a.isVirtual);
    document.getElementById("empty-title").textContent = onlyVirtualHidden
      ? "No physical network adapters found"
      : "No network adapters detected";
    document.getElementById("empty-desc").textContent = onlyVirtualHidden
      ? "Only virtual adapters exist right now. You can show them from the ⋯ menu."
      : "Windows did not report any active or disabled adapters. Click Refresh to scan again.";
    document.getElementById("btn-empty-show-virtual").hidden = !onlyVirtualHidden;
    if (wasEmptyHidden) revealStagger(emptyEl);
    return;
  }

  listEl.hidden = state.loadFailed && visible.length === 0;
  if (stageEl) stageEl.hidden = listEl.hidden;
  hideStagger(emptyEl);
  emptyEl.hidden = true;
  const existing = new Map([...listEl.children].map((node) => [node.dataset.guid, node]));
  const nextNodes = [];

  for (const adapter of visible) {
    const row = existing.get(adapter.guid) ?? createRow(adapter.guid);
    const isMenuOpen = state.openMenu?.id === adapter.guid;
    syncRow(row, adapter, {
      busyLabel: state.busyGuids.get(adapter.guid) ?? "",
      copiedHere: state.copiedKey?.startsWith(`${adapter.guid}:`) ? state.copiedKey : null,
      isExpanded: state.expandedGuids.has(adapter.guid),
      isMenuOpen,
      menuUp: Boolean(isMenuOpen && state.openMenu?.up),
    });
    nextNodes.push(row);
  }

  for (const [guid, node] of existing) {
    if (!visible.some((a) => a.guid === guid)) node.remove();
  }
  reorderChildren(listEl, nextNodes);
  revealSkeleton(stageEl, skeletonEl, { animate: !listEl.hidden });
}
