// Talks to the host window with JSON messages (core side: src/Noforgetti.Core/Ui/UiBridge.cs): WebView2 on Windows,
// Photino on macOS and Linux, or the fake host of the browser preview (dev/mock-host.js).
const listeners = {};
const pending = new Map();
let nextId = 1;

function receive(message) {
  if (!message || typeof message !== "object") return;
  if (message.type === "result" || message.type === "progress") {
    const call = pending.get(message.id);
    if (!call) return;
    if (message.type === "progress") return call.onProgress?.(message);
    pending.delete(message.id);
    return call.resolve(message);
  }
  for (const fn of listeners[message.type] ?? []) fn(message);
}

const webview = window.chrome?.webview;
let post;
if (webview) {
  post = (message) => webview.postMessage(message);
  webview.addEventListener("message", (e) => receive(e.data));
} else if (typeof window.external?.sendMessage === "function") {
  post = (message) => window.external.sendMessage(JSON.stringify(message));
  window.external.receiveMessage((text) => receive(JSON.parse(text)));
} else if (window.noforgettiMock) {
  post = window.noforgettiMock.install(receive);
} else {
  post = () => {};
  console.warn("Noforgetti: no host found; nothing will load.");
}

export const bridge = {
  /** Listens for host messages of one type (state, navigate, historyChanged). */
  on(type, fn) {
    (listeners[type] ??= new Set()).add(fn);
    return () => listeners[type].delete(fn);
  },
  ready: () => post({ type: "ready" }),
  set: (key, value) => post({ type: "set", key, value }),
  /** Runs a host action; resolves with { ok, message?, data? }. onProgress gets { text, percent? }. */
  action(name, args = {}, onProgress) {
    const id = String(nextId++);
    return new Promise((resolve) => {
      pending.set(id, { resolve, onProgress });
      post({ type: "action", id, name, args });
    });
  },
};
