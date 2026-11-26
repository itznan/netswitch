// NetSwitch | Author: itznan | 2026

const CORNERS = [0, 3, 12, 15];
const RING = [1, 2, 7, 11, 14, 13, 8, 4];
const INNER = [5, 6, 9, 10];
const TWINKLE = [7, 2, 11, 5, 14, 9, 0, 12, 3, 15, 6, 10, 13, 1, 8, 4];

const streamTimers = new WeakMap();
const closeTimers = new WeakMap();
const revertTimers = new WeakMap();

function readCssMs(varName, fallback) {
  const val = parseFloat(
    getComputedStyle(document.documentElement).getPropertyValue(varName)
  );
  return Number.isFinite(val) ? val : fallback;
}

function prefersReducedMotion() {
  return window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
}

export function populateMatrix(loader) {
  if (!loader || loader.childElementCount > 0) return;
  const cycle = readCssMs("--matrix-cycle", 1200);
  const variant = loader.getAttribute("data-variant") || "scan";
  const rounded = loader.getAttribute("data-rounded") === "true";

  for (let idx = 0; idx < 16; idx += 1) {
    const dot = document.createElement("i");
    const col = idx % 4;
    if (rounded && CORNERS.includes(idx)) {
      dot.className = "is-gap";
    } else if (variant === "scan") {
      dot.style.setProperty("--d", String(Math.round(col * (cycle / 10))));
    } else if (variant === "twinkle") {
      dot.style.setProperty("--d", String(Math.round(TWINKLE[idx] * (cycle / 16))));
    } else if (variant === "orbit") {
      const k = RING.indexOf(idx);
      if (k !== -1) {
        dot.style.setProperty("--d", String(Math.round(k * (cycle / 8))));
      } else {
        dot.style.animation = "none";
      }
    } else if (variant === "pulse") {
      const ring = INNER.includes(idx) ? 0 : 1;
      dot.style.setProperty("--d", String(Math.round(ring * (cycle * 0.16))));
    }
    loader.appendChild(dot);
  }
}

export function initAllMatrices(root = document) {
  root.querySelectorAll(".t-matrix").forEach(populateMatrix);
}

export function setPopDigits(groupEl, str, unit = "", { animate = true } = {}) {
  groupEl.classList.remove("is-animating");
  groupEl.replaceChildren();

  if (str == null) {
    groupEl.textContent = "—";
    return;
  }

  const chars = String(str).split("");
  chars.forEach((ch, i) => {
    const span = document.createElement("span");
    span.className = "t-digit";
    span.textContent = ch;
    if (i === chars.length - 2) span.dataset.stagger = "1";
    else if (i === chars.length - 1) span.dataset.stagger = "2";
    groupEl.appendChild(span);
  });

  if (unit) {
    const unitSpan = document.createElement("span");
    unitSpan.className = "speed-unit";
    unitSpan.textContent = unit;
    groupEl.appendChild(unitSpan);
  }

  if (animate && !prefersReducedMotion()) {
    void groupEl.offsetHeight;
    groupEl.classList.add("is-animating");
  }
}

export function cancelStream(el) {
  const timer = streamTimers.get(el);
  if (timer) {
    window.clearTimeout(timer);
    streamTimers.delete(el);
  }
}

export function streamText(el, text, { animate = true } = {}) {
  cancelStream(el);
  const words = String(text ?? "").trim().split(/\s+/).filter(Boolean);
  el.replaceChildren();
  if (words.length === 0) return;

  if (!animate || prefersReducedMotion()) {
    el.textContent = words.join(" ");
    return;
  }

  const spans = words.map((word, idx) => {
    const span = document.createElement("span");
    span.className = "t-stream-w";
    span.textContent = word;
    el.appendChild(span);
    if (idx < words.length - 1) el.appendChild(document.createTextNode(" "));
    return span;
  });

  void el.offsetWidth;
  const gap = readCssMs("--stream-gap", 45);
  let i = 0;
  function step() {
    if (i >= spans.length) {
      streamTimers.delete(el);
      return;
    }
    spans[i].classList.add("is-in");
    i += 1;
    streamTimers.set(el, window.setTimeout(step, gap));
  }
  step();
}

export function openDropdown(el) {
  const prev = closeTimers.get(el);
  if (prev) {
    window.clearTimeout(prev);
    closeTimers.delete(el);
  }
  el.classList.remove("is-closing");
  void el.offsetWidth;
  el.classList.add("is-open");
}

export function closeDropdown(el) {
  if (!el.classList.contains("is-open")) return;
  const prev = closeTimers.get(el);
  if (prev) window.clearTimeout(prev);
  el.classList.remove("is-open");
  el.classList.add("is-closing");
  const dur = readCssMs("--dropdown-close-dur", 140);
  closeTimers.set(
    el,
    window.setTimeout(() => {
      el.classList.remove("is-closing");
      closeTimers.delete(el);
    }, dur)
  );
}

export function openDialog(backdrop, dialog) {
  const prev = closeTimers.get(backdrop);
  if (prev) {
    window.clearTimeout(prev);
    closeTimers.delete(backdrop);
  }
  backdrop.hidden = false;
  dialog.classList.remove("is-closing", "is-open");
  void dialog.offsetWidth;
  dialog.classList.add("is-open");
}

export function closeDialog(backdrop, dialog) {
  const prev = closeTimers.get(backdrop);
  if (prev) window.clearTimeout(prev);
  dialog.classList.remove("is-open");
  if (prefersReducedMotion()) {
    backdrop.hidden = true;
    return;
  }
  dialog.classList.add("is-closing");
  const dur = readCssMs("--modal-close-dur", 140);
  closeTimers.set(
    backdrop,
    window.setTimeout(() => {
      dialog.classList.remove("is-closing");
      backdrop.hidden = true;
      closeTimers.delete(backdrop);
    }, dur)
  );
}

export function triggerInputError(wrap, input) {
  const prev = revertTimers.get(wrap);
  if (prev) window.clearTimeout(prev);

  wrap.classList.add("is-error");
  input.classList.add("is-error");
  input.classList.remove("is-shaking");
  void input.offsetWidth;
  input.classList.add("is-shaking");

  const shakeMs = readCssMs("--shake-dur-a", 80) * 2 + readCssMs("--shake-dur-b", 60) * 2;
  window.setTimeout(() => input.classList.remove("is-shaking"), shakeMs + 20);
}

export function clearInputError(wrap, input) {
  const prev = revertTimers.get(wrap);
  if (prev) {
    window.clearTimeout(prev);
    revertTimers.delete(wrap);
  }
  wrap.classList.remove("is-error");
  input.classList.remove("is-error", "is-shaking");
}
