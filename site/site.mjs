// Shared by the build: constants, small helpers, the German/English switch of a page source and the
// tokens that depend on what can be downloaded today.
import { readFileSync } from "node:fs";

export const SITE = "https://noforgetti.com";
export const REPO = "https://github.com/noforgetti/noforgetti";
// Flip to true when the Mac build can be downloaded: the Mac button, titles, descriptions, the fact sheet
// and the structured data then say "Windows and Mac" instead of "Windows".
export const MAC_READY = false;
// The version in Cargo.toml: the release files are named Noforgetti-<version>-<arch>.exe. The site is built on
// every push to main and so is a release, so the two never point past each other.
export const APP_VERSION = readFileSync(new URL("../Cargo.toml", import.meta.url), "utf8").match(/\[workspace\.package\][^[]*?\nversion = "([^"]+)"/)[1];
// Content date shown on every page and in its structured data. Bump when the texts change.
export const UPDATED = "2026-12-19";

export const T = (lang, en, de) => (lang === "de" ? de : en);
export const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
export const unesc = (s) => s.replace(/&quot;/g, '"').replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");
export const stripTags = (s) => unesc(s.replace(/<[^>]+>/g, " ")).replace(/\s+/g, " ").trim();

// The apps Noforgetti notices by itself. Mirrors crates/core/src/detect/apps.rs, same order: change both together.
// The first four are named on the page; the count of the rest ("17 more") is computed from this list.
export const CALL_APPS = {
  featured: ["Teams", "Zoom", "Google Meet", "Webex"],
  meetings: ["Teams", "Google Meet", "Zoom", "Webex", "GoTo"],
  phone: ["3CX", ["Phone Link", "Smartphone-Link"], "WhatsApp", "Slack", "RingCentral", "Dialpad", "Aircall", "SwyxIt!", "NFON Cloudya", "Cisco Jabber", "Zoiper", "MicroSIP", "Linphone"],
  messengers: ["Signal", "Telegram", "Discord"],
  browser: ["Teams", "Google Meet", "Zoom", "Webex", "3CX", "WhatsApp"], // those with a browser_title in apps.rs
};
const appName = (a, lang) => (Array.isArray(a) ? T(lang, a[0], a[1]) : a);
const ALL = [...CALL_APPS.meetings, ...CALL_APPS.phone, ...CALL_APPS.messengers];
// Brand colours for the names on the start page, only where they are well known; the others use the ink colour.
const APP_COLOR = { Teams: "#5B5FC7", "Google Meet": "#00897B", Zoom: "#0B5CFF", WhatsApp: "#128C7E", Slack: "#4A154B", "Cisco Jabber": "#1BA0D7",
  Aircall: "#00B388", Linphone: "#FF5E00", Signal: "#3B45FD", Telegram: "#229ED9", Discord: "#5865F2" };
export const MORE_COUNT = ALL.length - CALL_APPS.featured.length;

// The "+17 more" button with its list. Opens on a click or tap and from the keyboard (site.js); Esc, a click
// elsewhere or a second click close it. Without scripts the list opens while the button has the focus.
function appsPopover(lang, n, label) {
  const id = `apps-${n}`;
  const rest = (list) => list.filter((a) => !CALL_APPS.featured.includes(appName(a, "en"))).map((a) => appName(a, lang)).join(", ");
  const b = CALL_APPS.browser;
  const browser = T(lang, `${b.slice(0, -1).join(", ")} and ${b.at(-1)} are also noticed in the browser.`, `${b.slice(0, -1).join(", ")} und ${b.at(-1)} erkennt Noforgetti auch im Browser.`);
  return `<span class="apps-more"><button type="button" class="apps-btn" aria-expanded="false" aria-controls="${id}">${label}</button>` +
    `<span class="apps-pop" id="${id}" role="group" aria-label="${T(lang, "More apps Noforgetti notices", "Weitere Apps, die Noforgetti erkennt")}">` +
    `<b>${T(lang, "More video call apps", "Weitere Videokonferenzen")}</b><span>${rest(CALL_APPS.meetings)}</span>` +
    `<b>${T(lang, "Phone systems", "Telefonie")}</b><span>${rest(CALL_APPS.phone)}</span>` +
    `<b>${T(lang, "Messengers", "Messenger")}</b><span>${rest(CALL_APPS.messengers)}</span>` +
    `<small>${browser}</small></span></span>`;
}

const TOKENS = {
  more: () => MORE_COUNT,
  // Every app Noforgetti notices, as chips for the features picture (no logos: the names are trademarks).
  // Two lanes of app names that drift past each other; the row is written twice so the loop has no seam.
  applanes: (l) => [0, 1].map((k) => {
    const row = ALL.filter((_, i) => i % 2 === k).map((a) => {
      const en = appName(a, "en"), c = APP_COLOR[en];
      return `<span${CALL_APPS.featured.includes(en) ? ' class="big"' : ""}${c ? ` style="color:${c}"` : ""}>${appName(a, l)}</span>`;
    }).join("");
    return `<div class="lane"><div class="track">${row}${row}</div></div>`;
  }).join(""),
  appsrow: (l, n) => appsPopover(l, n, T(l, `${MORE_COUNT} more apps`, `${MORE_COUNT} weiteren Apps`)),
  os: (l) => (MAC_READY ? T(l, "Windows and Mac", "Windows und Mac") : "Windows"),
  sys: (l) => (MAC_READY ? T(l, "Windows 10 and 11 · macOS 14.4 or later", "Windows 10 und 11 · macOS 14.4 oder neuer") : T(l, "Windows 10 and 11 · Mac is coming", "Windows 10 und 11 · Mac folgt")),
  osApp: () => (MAC_READY ? "Windows, macOS" : "Windows"),
  osLd: () => (MAC_READY ? "Windows 10, Windows 11, macOS 14.4" : "Windows 10, Windows 11"),
};
// {{os}} and friends in any text; <!-- mac -->…<!-- /mac --> blocks only while the Mac build is not ready.
export function expand(html, lang) {
  let n = 0;
  return html
    .replace(/<!-- mac -->([\s\S]*?)<!-- \/mac -->/g, MAC_READY ? "$1" : "")
    .replace(/\{\{(\w+)\}\}/g, (all, key) => {
      if (!(key in TOKENS)) throw new Error(`Unknown token ${all}`);
      return TOKENS[key](lang, ++n);
    });
}

export const dateLong = (lang, iso = UPDATED) =>
  new Date(iso + "T12:00:00Z").toLocaleDateString(lang === "de" ? "de-DE" : "en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });

// ---- Page sources: English markup with data-i18n keys, German texts as JSON ------------------------------
// data-i18n="key": the element's text. data-i18n-html="key": its inner HTML. data-i18n-<attr>="key": that
// attribute. A key without German text stops the build, so nothing ships half translated.
const DE_BLOCK = /\s*(?:<!--[^>]*-->\s*)?<script type="application\/json" id="de">([\s\S]*?)<\/script>/;

export function readSource(text, file) {
  const m = text.match(DE_BLOCK);
  if (!m) throw new Error(`${file} has no German text block (<script type="application/json" id="de">).`);
  return { en: text.replace(DE_BLOCK, ""), de: JSON.parse(m[1]) };
}

export function localize(en, DE, lang, file) {
  if (lang === "en") return clean(en);
  const used = new Set();
  const german = (key) => {
    if (!(key in DE)) throw new Error(`No German text for "${key}" in ${file}.`);
    used.add(key);
    return DE[key];
  };
  let html = en.replace('<html lang="en">', '<html lang="de">');
  html = html.replace(/(<(\w+)[^>]*\sdata-i18n-html="([\w-]+)"[^>]*>)[\s\S]*?(?=<\/\2>)/g, (_, open, tag, key) => open + german(key));
  html = html.replace(/(<[^>]*\sdata-i18n="([\w-]+)"[^>]*>)[^<]*(?=<)/g, (_, open, key) => open + esc(german(key)));
  html = html.replace(/<[^>]*\sdata-i18n-[\w-]+="[^"]*"[^>]*>/g, (tag) => {
    for (const [, attribute, key] of tag.matchAll(/\sdata-i18n-([\w-]+)="([\w-]+)"/g)) {
      if (attribute === "html") continue;
      if (!new RegExp(`\\s${attribute}="[^"]*"`).test(tag)) throw new Error(`${file}: ${tag} has no ${attribute} attribute to translate.`);
      tag = tag.replace(new RegExp(`(\\s${attribute})="[^"]*"`), () => ` ${attribute}="${esc(german(key))}"`);
    }
    return tag;
  });
  const unusedKeys = Object.keys(DE).filter((k) => !used.has(k));
  if (unusedKeys.length) throw new Error(`${file}: German texts nobody uses: ${unusedKeys.join(", ")}`);
  return clean(html);
}
const clean = (html) => html.replace(/\sdata-i18n(?:-[\w-]+)?="[\w-]+"/g, "");

// Text that differs as a whole by language sits between <!-- en --> and <!-- de --> markers; each page keeps only its own.
export const only = (html, lang) => html
  .replace(new RegExp(`\\s*<!-- ${lang === "en" ? "de" : "en"} -->[\\s\\S]*?<!-- /${lang === "en" ? "de" : "en"} -->`, "g"), "")
  .replace(/\s*<!-- \/?(en|de) -->/g, "");
