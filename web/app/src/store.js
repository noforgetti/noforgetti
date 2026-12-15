// The window's state: the host's snapshot (read-only here, changed through bridge.set) plus what
// only the UI knows (page, open note, search, toasts). One store, one subscription at the root.
import { useLayoutEffect, useReducer } from "preact/hooks";
import { bridge } from "./bridge.js";

let data = {
  host: null, // the host's state, see src/Noforgetti.Core/Ui/UiBridge.cs
  page: "history",
  noteId: null,
  query: "",
  toast: null, // { text, id }
};
const subscribers = new Set();

export const store = {
  get: () => data,
  set(patch) {
    data = { ...data, ...patch };
    subscribers.forEach((fn) => fn());
  },
};

/** Re-renders the calling component whenever the store changes (also a change between render and subscribe). */
export function useStore() {
  const [, tick] = useReducer((n) => n + 1, 0);
  const rendered = data;
  useLayoutEffect(() => {
    subscribers.add(tick);
    if (data !== rendered) tick();
    return () => subscribers.delete(tick);
  }, []);
  return data;
}

/** The host's state (never null after the first snapshot). */
export const S = () => data.host;

// ---- Settings ------------------------------------------------------------------------------------

/** Changes one setting: shown at once, then confirmed (or corrected) by the host's next state. */
export function setSetting(key, value) {
  const host = structuredClone(data.host);
  const path = key.split(".");
  let node = host;
  for (const part of path.slice(0, -1)) node = node[part] ??= {};
  node[path.at(-1)] = value;
  store.set({ host });
  bridge.set(key, value);
}

let toastTimer = 0;
export function toast(text) {
  clearTimeout(toastTimer);
  store.set({ toast: { text, id: Date.now() } });
  toastTimer = setTimeout(() => store.set({ toast: null }), 4500);
}

/** Runs an action and shows its message when it fails. Resolves with the result. */
export async function run(name, args, onProgress) {
  const result = await bridge.action(name, args, onProgress);
  if (!result.ok && result.message) toast(result.message);
  return result;
}

export function navigate(page, noteId = null) {
  store.set({ page, noteId });
}

// ---- Language --------------------------------------------------------------------------------------

/** English or German, like L.T in the app: T("Open", "Öffnen"). */
export const T = (en, de) => (data.host?.app.language === "en" ? en : de);
export const locale = () => (data.host?.app.language === "en" ? "en-US" : "de-DE");
export const platform = () => data.host?.app.platform ?? "windows";

// ---- Formatting ----------------------------------------------------------------------------------

const day = (date) => new Date(date.getFullYear(), date.getMonth(), date.getDate());

/** "Heute", "Gestern", "Montag" (this week), "Freitag, 5. Dezember", "14. Nov. 2025". */
export function dayLabel(date, now = new Date()) {
  const days = Math.round((day(now) - day(date)) / 86400000);
  if (days === 0) return T("Today", "Heute");
  if (days === 1) return T("Yesterday", "Gestern");
  if (days > 1 && days < 7) return date.toLocaleDateString(locale(), { weekday: "long" });
  if (date.getFullYear() === now.getFullYear())
    return date.toLocaleDateString(locale(), { weekday: "long", day: "numeric", month: "long" });
  return date.toLocaleDateString(locale(), { day: "numeric", month: "short", year: "numeric" });
}

export const clockTime = (date) => date.toLocaleTimeString(locale(), { hour: "numeric", minute: "2-digit" });

/** "vor 25 Min." within the last hours of today, otherwise the time of day. */
export function relativeTime(date, now = new Date()) {
  const minutes = Math.round((now - date) / 60000);
  if (minutes < 0 || day(now) - day(date) !== 0 || minutes >= 6 * 60) return clockTime(date);
  if (minutes < 1) return T("Just now", "Gerade eben");
  const format = new Intl.RelativeTimeFormat(locale(), { style: "short" });
  return minutes < 60 ? format.format(-minutes, "minute") : format.format(-Math.round(minutes / 60), "hour");
}

/** "48 min", "1 h 12 min" (as in the app). */
export function minutes(seconds) {
  const h = Math.floor(seconds / 3600);
  const m = Math.round((seconds % 3600) / 60);
  return h > 0 ? `${h} h ${m} min` : `${Math.max(1, Math.round(seconds / 60))} min`;
}

/** "3:07", "1:02:45". */
export function clock(seconds) {
  const s = Math.max(0, Math.floor(seconds || 0));
  const pad = (n) => String(n).padStart(2, "0");
  const h = Math.floor(s / 3600);
  return h > 0 ? `${h}:${pad(Math.floor((s % 3600) / 60))}:${pad(s % 60)}` : `${Math.floor(s / 60)}:${pad(s % 60)}`;
}
