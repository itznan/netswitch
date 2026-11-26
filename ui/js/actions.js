// NetSwitch | Author: itznan | 2026

import { api } from "./api.js";
import { clearInputError, closeDialog, openDialog, triggerInputError } from "./transitions.js";

function openModal(backdrop, dialog, focusables, initialFocus, onEscape) {
  const prevFocus = document.activeElement;
  openDialog(backdrop, dialog);
  initialFocus.focus();

  const onKeyDown = (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onEscape();
    } else if (e.key === "Tab") {
      const idx = focusables.indexOf(document.activeElement);
      const nextIdx = e.shiftKey
        ? (idx <= 0 ? focusables.length - 1 : idx - 1)
        : (idx + 1) % focusables.length;
      e.preventDefault();
      focusables[nextIdx].focus();
    }
  };
  backdrop.addEventListener("keydown", onKeyDown);

  return () => {
    closeDialog(backdrop, dialog);
    backdrop.removeEventListener("keydown", onKeyDown);
    if (prevFocus instanceof HTMLElement) prevFocus.focus();
  };
}

function confirmLastAdapterDisable(adapterName) {
  const backdrop = document.getElementById("confirm-backdrop");
  const dialog = document.getElementById("confirm-dialog");
  const body = document.getElementById("confirm-body");
  const cancelBtn = document.getElementById("btn-confirm-cancel");
  const proceedBtn = document.getElementById("btn-confirm-proceed");

  body.textContent =
    `Turning off "${adapterName}" will disconnect the last active network adapter on this PC. ` +
    `If you are connected over Remote Desktop or SSH, your session may drop immediately. ` +
    `Disabled adapters stay off after NetSwitch closes or Windows restarts.`;

  return new Promise((resolve) => {
    const finish = (accepted) => {
      cancelBtn.removeEventListener("click", onCancel);
      proceedBtn.removeEventListener("click", onProceed);
      close();
      resolve(accepted);
    };
    const onCancel = () => finish(false);
    const onProceed = () => finish(true);
    const close = openModal(backdrop, dialog, [cancelBtn, proceedBtn], cancelBtn, onCancel);
    cancelBtn.addEventListener("click", onCancel);
    proceedBtn.addEventListener("click", onProceed);
  });
}

function validateNameInput(raw) {
  const name = raw.trim();
  if (!name) return "Adapter name cannot be empty.";
  if (name.length > 255) return "Adapter name cannot exceed 255 characters.";
  if (/[\\/:*?"<>|\u0000-\u001f\u007f]/.test(name)) {
    return 'Adapter name cannot contain \\ / : * ? " < > | or control characters.';
  }
  return null;
}

function promptRenameAdapter(currentName) {
  const backdrop = document.getElementById("rename-backdrop");
  const form = document.getElementById("rename-form");
  const input = document.getElementById("rename-input");
  const errEl = document.getElementById("rename-error");
  const cancelBtn = document.getElementById("btn-rename-cancel");
  const saveBtn = document.getElementById("btn-rename-save");

  input.value = currentName;
  errEl.textContent = "";
  clearInputError(form, input);

  return new Promise((resolve) => {
    const finish = (result) => {
      cancelBtn.removeEventListener("click", onCancel);
      form.removeEventListener("submit", onSubmit);
      input.removeEventListener("input", onInput);
      close();
      resolve(result);
    };
    const onCancel = () => finish(null);
    const onInput = () => {
      errEl.textContent = "";
      clearInputError(form, input);
    };
    const onSubmit = (e) => {
      e.preventDefault();
      const err = validateNameInput(input.value);
      if (err) {
        errEl.textContent = err;
        triggerInputError(form, input);
        input.focus();
        return;
      }
      finish(input.value.trim());
    };
    const close = openModal(backdrop, form, [input, cancelBtn, saveBtn], input, onCancel);
    input.select();
    cancelBtn.addEventListener("click", onCancel);
    input.addEventListener("input", onInput);
    form.addEventListener("submit", onSubmit);
  });
}

export function createActionHandlers(ctx) {
  async function runCardAction(guid, busyLabel, fn, announceDone) {
    if (ctx.state.busyGuids.has(guid)) return;
    ctx.state.busyGuids.set(guid, busyLabel);
    ctx.render();
    try {
      const adapters = await fn();
      ctx.state.generation += 1;
      ctx.clearError();
      ctx.applyAdapters(adapters);
      ctx.announce(announceDone);
    } catch (err) {
      ctx.showError(err.message);
    } finally {
      ctx.state.busyGuids.delete(guid);
      ctx.render();
    }
  }

  async function runGlobalAction(busyLabel, fn, announceDone) {
    ctx.closeMenus();
    ctx.state.globalBusyLabel = busyLabel;
    ctx.render();
    try {
      const result = await fn();
      ctx.clearError();
      if (Array.isArray(result)) {
        ctx.state.generation += 1;
        ctx.state.adapters = result;
        ctx.state.hasLoaded = true;
      }
      ctx.announce(announceDone);
    } catch (err) {
      ctx.showError(err.message);
    } finally {
      ctx.state.globalBusyLabel = "";
      ctx.render();
    }
  }

  async function handleCardClick(e) {
    const btn = e.target.closest("button[data-action]");
    if (!btn) return;
    const { action, guid } = btn.dataset;
    const adapter = ctx.state.adapters.find((a) => a.guid === guid);
    if (!adapter) return;

    if (action === "row-menu") {
      ctx.toggleRowMenu(guid, btn);
      return;
    }
    if (action !== "details") {
      ctx.closeMenus();
    }

    if (action === "toggle") {
      const nextEnabled = !adapter.enabled;
      const connectedCount = ctx.state.adapters.filter((a) => a.enabled && a.connected).length;
      if (!nextEnabled && adapter.connected && connectedCount <= 1) {
        const ok = await confirmLastAdapterDisable(adapter.name);
        if (!ok) return;
      }
      await runCardAction(
        guid,
        nextEnabled ? "Enabling..." : "Disabling...",
        () => api.toggleAdapter(guid, nextEnabled),
        `${adapter.name} ${nextEnabled ? "enabled" : "disabled"}.`
      );
    } else if (action === "use") {
      await runCardAction(
        guid,
        "Switching...",
        () => api.useAdapter(guid),
        `${adapter.name} set as active internet route.`
      );
    } else if (action === "use-only") {
      await runCardAction(
        guid,
        "Isolating...",
        () => api.useOnlyAdapter(guid),
        `Switched internet solely to ${adapter.name}.`
      );
    } else if (action === "rename") {
      const nextName = await promptRenameAdapter(adapter.name);
      if (!nextName || nextName === adapter.name) return;
      await runCardAction(
        guid,
        "Renaming...",
        () => api.renameAdapter(guid, nextName),
        `Renamed ${adapter.name} to ${nextName}.`
      );
    } else if (action === "renew-dhcp") {
      await runCardAction(
        guid,
        "Renewing IP...",
        () => api.renewDhcp(guid),
        `Renewed DHCP lease for ${adapter.name}.`
      );
    } else if (action === "details") {
      ctx.closeMenus();
      ctx.toggleExpanded(guid);
    } else if (action === "copy-val" && btn.dataset.copy) {
      try {
        if (!navigator.clipboard?.writeText) throw new Error("Clipboard unavailable");
        await navigator.clipboard.writeText(btn.dataset.copy);
        ctx.flashCopied(`${guid}:${btn.dataset.field}`, btn.dataset.copy);
      } catch {
        ctx.showError("Could not copy value to the clipboard.");
      }
    }
  }

  return { handleCardClick, runGlobalAction };
}
