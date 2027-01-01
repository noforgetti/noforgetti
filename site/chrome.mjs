// What every page shares: the head tags, header, footer, the imprint/privacy sheets and the scripts.
// Everything is rendered at build time, so the HTML a crawler gets is complete without JavaScript.
import { readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { SITE, REPO, MAC_DOWNLOAD, RELEASED, T, esc, only, expand } from "./site.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const SHEETS = readFileSync(join(here, "index.html"), "utf8").match(/<template id="sheets">([\s\S]*?)<\/template>/)[1];

export const LOGO = `<svg viewBox="0 0 512 512" aria-hidden="true"><path d="M256 16C440 16 496 72 496 256C496 440 440 496 256 496C72 496 16 440 16 256C16 72 72 16 256 16Z" fill="#362344"/><rect x="149" y="194" width="38" height="124" rx="19" fill="#D7F477"/><rect x="207" y="148" width="38" height="216" rx="19" fill="#D7F477"/><rect x="267" y="118" width="38" height="276" rx="19" fill="#D7F477"/><rect x="325" y="194" width="38" height="124" rx="19" fill="#D7F477"/></svg>`;

// On the dark header: the app icon's colours (lime square, aubergine bars), as in the taskbar.
export const LOGO_LIME = `<svg viewBox="0 0 512 512" aria-hidden="true"><rect x="8" y="8" width="496" height="496" rx="118" fill="#D7F477"/><rect x="149" y="194" width="38" height="124" rx="19" fill="#362344"/><rect x="207" y="148" width="38" height="216" rx="19" fill="#362344"/><rect x="267" y="118" width="38" height="276" rx="19" fill="#362344"/><rect x="325" y="194" width="38" height="124" rx="19" fill="#362344"/></svg>`;
// One colour, bars cut out, so the large footer mark works on light and dark pages.
const logoMono = (id) => `<svg viewBox="0 0 512 512" aria-hidden="true"><mask id="${id}"><rect width="512" height="512" fill="#fff"/><g fill="#000"><rect x="149" y="194" width="38" height="124" rx="19"/><rect x="207" y="148" width="38" height="216" rx="19"/><rect x="267" y="118" width="38" height="276" rx="19"/><rect x="325" y="194" width="38" height="124" rx="19"/></g></mask><path d="M256 16C440 16 496 72 496 256C496 440 440 496 256 496C72 496 16 440 16 256C16 72 72 16 256 16Z" fill="currentColor" mask="url(#${id})"/></svg>`;

const home = (lang) => (lang === "de" ? "/de/" : "/");

// `pages` maps a page id to its address per language; `at(id)` is the address in this language.
export function makeChrome(pages) {
  const at = (id, lang) => {
    if (!pages.has(id)) throw new Error(`chrome: no page "${id}"`);
    return pages.get(id)[lang];
  };

  function head({ lang, path, alternates, ogType = "website", schema, noindex }) {
    const alt = Object.entries(alternates).map(([l, p]) => `<link rel="alternate" hreflang="${l}" href="${SITE}${p}">`).join("\n");
    return `<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light">
<meta name="referrer" content="strict-origin-when-cross-origin">
${noindex ? '<meta name="robots" content="noindex">\n' : ""}<script>try{var t=localStorage.getItem("theme");document.documentElement.dataset.theme=t==="dark"?"dark":t==="system"&&matchMedia("(prefers-color-scheme: dark)").matches?"dark":"light";document.documentElement.classList.add("js")}catch(e){document.documentElement.classList.add("js")}</script>
<meta name="theme-color" content="#f6f5ef">
<link rel="icon" href="/favicon.ico" sizes="32x32">
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<link rel="manifest" href="/manifest.webmanifest">
<link rel="canonical" href="${SITE}${path}">
${alt}
<link rel="alternate" hreflang="x-default" href="${SITE}${alternates.en ?? path}">
<meta property="og:type" content="${ogType}">
<meta property="og:site_name" content="Noforgetti">
<meta property="og:url" content="${SITE}${path}">
<meta property="og:locale" content="${lang === "de" ? "de_DE" : "en_US"}">
<meta property="og:image" content="${SITE}/images/social-preview.png">
<meta name="twitter:card" content="summary_large_image">
<link rel="stylesheet" href="/site.css">
<noscript><link rel="stylesheet" href="/site-nojs.css"></noscript>
${schema ? `<script type="application/ld+json">\n${JSON.stringify(schema, null, 2)}\n</script>` : ""}`;
  }

  // Phosphor "coffee" (duotone), the same icon set as the rest of the site.
  const COFFEE = '<svg aria-hidden="true" viewBox="0 0 256 256" fill="currentColor"><path d="M208,88v48a88,88,0,0,1-51.3,80H83.3A88,88,0,0,1,32,136V88Z" opacity="0.2"/><path d="M80,56V24a8,8,0,0,1,16,0V56a8,8,0,0,1-16,0Zm40,8a8,8,0,0,0,8-8V24a8,8,0,0,0-16,0V56A8,8,0,0,0,120,64Zm32,0a8,8,0,0,0,8-8V24a8,8,0,0,0-16,0V56A8,8,0,0,0,152,64Zm96,56v8a40,40,0,0,1-37.51,39.91,96.59,96.59,0,0,1-27,40.09H208a8,8,0,0,1,0,16H32a8,8,0,0,1,0-16H56.54A96.3,96.3,0,0,1,24,136V88a8,8,0,0,1,8-8H208A40,40,0,0,1,248,120ZM200,96H40v40a80.27,80.27,0,0,0,45.12,72h69.76A80.27,80.27,0,0,0,200,136Zm32,24a24,24,0,0,0-16-22.62V136a95.78,95.78,0,0,1-1.2,15A24,24,0,0,0,232,128Z"/></svg>';

  function header({ lang, current, alternates }) {
    const other = lang === "de" ? "en" : "de";
    const cur = (id) => (id === current ? ' aria-current="page"' : "");
    const switchTo = alternates[other] ?? home(other);
    return `<a class="skip" href="#main">${T(lang, "Skip to content", "Zum Inhalt springen")}</a>
<header class="top" id="top"><div class="wrap">
  <a class="brand" href="${home(lang)}">${LOGO_LIME}noforgetti</a>
  <nav aria-label="${T(lang, "Main", "Hauptnavigation")}">
    <a href="${home(lang)}#pricing">${T(lang, "Pricing", "Preise")}</a>
    <a href="${at("business", lang)}"${cur("business")}>${T(lang, "For companies", "Für Firmen")}</a>
    <a href="${at("help", lang)}"${cur("help")}>${T(lang, "Help", "Hilfe")}</a>
    <a class="nav-sup" href="${home(lang)}#support">${COFFEE}${T(lang, "Support", "Unterstützen")}</a>
  </nav>
  <div class="switches">
    <a class="btn small" href="${home(lang)}#download">${T(lang, "Download", "Laden")}</a>
    <details class="mnav"><summary class="chip-btn" aria-label="${T(lang, "Menu", "Menü")}"><span class="hamburger hamburger--squeeze" aria-hidden="true"><span class="hamburger-box"><span class="hamburger-inner"></span></span></span></summary>
      <div class="mnav-list"><a href="${home(lang)}#pricing">${T(lang, "Pricing", "Preise")}</a><a href="${at("business", lang)}">${T(lang, "For companies", "Für Firmen")}</a><a href="${at("help", lang)}">${T(lang, "Help", "Hilfe")}</a><a class="nav-sup" href="${home(lang)}#support">${COFFEE}${T(lang, "Support", "Unterstützen")}</a></div></details>
  </div></div></header>`;
  }

  function footer({ lang, alternates }) {
    const col = (title, links) => `<div><h4>${title}</h4>${links.map(([href, text]) => `<a href="${href}">${text}</a>`).join("")}</div>`;
    const other = lang === "de" ? "en" : "de";
    const langLink = (l, label) => `<a href="${l === lang ? "#" : alternates[l] ?? home(l)}" hreflang="${l}" lang="${l}" data-lang="${l}"${l === lang ? ' aria-current="true"' : ""}>${label}</a>`;
    const ICON = {
      light: '<path d="M12 4V2M12 22v-2M4.9 4.9 3.5 3.5M20.5 20.5l-1.4-1.4M4 12H2M22 12h-2M4.9 19.1l-1.4 1.4M20.5 3.5l-1.4 1.4"/><circle cx="12" cy="12" r="4"/>',
      dark: '<path d="M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5z"/>',
      system: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>',
    };
    const theme = (v, en, de) => `<button type="button" aria-pressed="false" data-theme-set="${v}" aria-label="${T(lang, en, de)}" title="${T(lang, en, de)}"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICON[v]}</svg></button>`;
    return `<footer id="foot"><div class="wrap">
  <div class="foot">
    <div><a class="brand" href="${home(lang)}">${logoMono("fm-bars")}noforgetti</a><div>${T(lang, "Free for everyone.<br>Open source under the GPL 3.0.", "Kostenlos für alle.<br>Open Source unter der GPL 3.0.")}</div></div>
    ${col(T(lang, "Solutions", "Lösungen"), [
      [at("solutions", lang), T(lang, "All solutions", "Alle Lösungen")], [at("teams-meeting-notes", lang), T(lang, "Teams meeting notes", "Teams-Gespräche")],
      [at("google-meet-transcription", lang), T(lang, "Google Meet", "Google Meet")], [at("transcribe-interviews", lang), T(lang, "Interviews", "Interviews")],
      [at("transcribe-audio-files", lang), T(lang, "Audio files", "Audiodateien")], [at("gdpr-transcription", lang), T(lang, "GDPR", "DSGVO")]])}
    ${col(T(lang, "Professions", "Berufe"), [
      [at("practice", lang), T(lang, "Practice and therapy", "Praxis und Therapie")], [at("law-firm", lang), T(lang, "Law firm", "Kanzlei")],
      [at("tax-advice", lang), T(lang, "Tax advice", "Steuerberatung")], [at("consulting", lang), T(lang, "Consulting", "Beratung")]])}
    ${col(T(lang, "Compare", "Vergleiche"), [
      [at("ai-note-taker-without-bot", lang), T(lang, "Without a bot: all tools", "Ohne Bot: alle Werkzeuge")],
      [at("otter-alternative", lang), T(lang, "Otter alternative", "Otter-Alternative")], [at("granola-alternative", lang), T(lang, "Granola alternative", "Granola-Alternative")],
      [at("fireflies-alternative", lang), T(lang, "Fireflies alternative", "Fireflies-Alternative")], [at("jamie-alternative", lang), T(lang, "Jamie alternative", "Jamie-Alternative")], [at("local-note-takers", lang), T(lang, "Local note takers", "Lokale Notetaker")]])}
    ${col(T(lang, "Companies", "Firmen"), [
      [at("business", lang), T(lang, "For companies", "Für Firmen")], [at("deploy", lang), T(lang, "Deploy in a company", "Im Unternehmen verteilen")],
      [at("privacy-pack", lang), T(lang, "Privacy documents", "Datenschutz-Unterlagen")], [at("works-council", lang), T(lang, "Works council", "Betriebsrat")]])}
    ${col(T(lang, "Help", "Hilfe"), [
      [at("help", lang), T(lang, "Guide", "Anleitung")], [at("help-connections", lang), T(lang, "What goes online", "Was ins Internet geht")],
      ["mailto:hello@noforgetti.com", "hello@noforgetti.com"], [REPO, "GitHub"]])}
  </div>
  <div class="foot-b">
    <span>© 2026 Noforgetti</span><a href="#imprint">${T(lang, "Legal notice", "Impressum")}</a><a href="#privacy">${T(lang, "Privacy", "Datenschutz")}</a>
    <span class="sp"></span>
    <span class="seg" role="group" aria-label="${T(lang, "Language", "Sprache")}">${langLink("de", "Deutsch")}${langLink("en", "English")}</span>
    <span class="theme js-only" role="group" aria-label="${T(lang, "Appearance", "Darstellung")}">${theme("light", "Light", "Hell")}${theme("dark", "Dark", "Dunkel")}${theme("system", "Like the system", "Wie das System")}</span>
  </div>
  <p class="disclaimer">${T(lang, "Noforgetti is independent and not affiliated with Microsoft, Zoom, Google, Cisco or the other providers named. The names are trademarks of their owners.", "Noforgetti ist unabhängig und nicht mit Microsoft, Zoom, Google, Cisco oder den anderen genannten Anbietern verbunden. Die Namen sind Marken ihrer Inhaber.")}</p>
  <div class="foot-mark" aria-hidden="true">${logoMono("fm-bars-2")}<span>noforgetti</span></div></div></footer>`;
  }

  // The imprint and privacy sheets are on every page (opened by their address, :target), so nobody leaves the page.
  const sheets = (lang) => only(SHEETS, lang).replace(/\saria-label="Close"/g, ` aria-label="${T(lang, "Close", "Schließen")}"`);

  // For German browsers on the English page: a small line instead of an automatic redirect (it is shown by site.js).
  const langHint = (lang, alternates) => lang === "en" && alternates.de
    ? `<div class="langhint" hidden lang="de"><span>Diese Seite gibt es auch auf Deutsch.</span> <a href="${alternates.de}" hreflang="de" data-lang="de">Auf Deutsch lesen</a><button type="button" aria-label="Schließen">×</button></div>`
    : "";

  // The system logos on the download buttons, from Phosphor Icons (https://phosphoricons.com, "fill" weight).
// MIT License, Copyright (c) 2023 Phosphor Icons. Permission is hereby granted, free of charge, to any person
// obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software
// without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute,
// sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do
// so, subject to the following conditions: The above copyright notice and this permission notice shall be
// included in all copies or substantial portions of the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT
// WARRANTY OF ANY KIND, EXPRESS OR IMPLIED.
const WIN_LOGO = `<svg class="os" aria-hidden="true" viewBox="0 0 256 256" fill="currentColor"><path d="M104,144v51.64a8,8,0,0,1-8,8,8.54,8.54,0,0,1-1.43-.13l-64-11.64A8,8,0,0,1,24,184V144a8,8,0,0,1,8-8H96A8,8,0,0,1,104,144Zm-2.87-89.78a8,8,0,0,0-6.56-1.73l-64,11.64A8,8,0,0,0,24,72v40a8,8,0,0,0,8,8H96a8,8,0,0,0,8-8V60.36A8,8,0,0,0,101.13,54.22ZM208,136H128a8,8,0,0,0-8,8v57.45a8,8,0,0,0,6.57,7.88l80,14.54A7.61,7.61,0,0,0,208,224a8,8,0,0,0,8-8V144A8,8,0,0,0,208,136Zm5.13-102.14a8,8,0,0,0-6.56-1.73l-80,14.55A8,8,0,0,0,120,54.55V112a8,8,0,0,0,8,8h80a8,8,0,0,0,8-8V40A8,8,0,0,0,213.13,33.86Z"/></svg>`;
const APPLE_LOGO = `<svg class="os" aria-hidden="true" viewBox="0 0 256 256" fill="currentColor"><path d="M128.23,30A40,40,0,0,1,167,0h1a8,8,0,0,1,0,16h-1a24,24,0,0,0-23.24,18,8,8,0,1,1-15.5-4ZM223.3,169.59a8.07,8.07,0,0,0-2.8-3.4C203.53,154.53,200,134.64,200,120c0-17.67,13.47-33.06,21.5-40.67a8,8,0,0,0,0-11.62C208.82,55.74,187.82,48,168,48a72.23,72.23,0,0,0-40,12.13,71.56,71.56,0,0,0-90.71,9.09A74.63,74.63,0,0,0,16,123.4a127,127,0,0,0,40.14,89.73A39.8,39.8,0,0,0,83.59,224h87.68a39.84,39.84,0,0,0,29.12-12.57,125,125,0,0,0,17.82-24.6C225.23,174,224.33,172,223.3,169.59Z"/></svg>`;

// <div class="cta" data-dl></div> becomes the download buttons: Windows and Mac side by side, "Other versions" to
// their right; site.js puts the visitor's own system first. Each button carries its full label and a short one for
// phones. What cannot be downloaded yet says "soon" and opens a mail to us, so people can ask to be told.
function downloads(html, lang) {
  // Without a version in the name, so that the buttons go on working when a new one comes out.
  const file = (arch) => `${REPO}/releases/latest/download/Noforgetti-${arch}.exe`;
  const dmg = `${REPO}/releases/latest/download/Noforgetti-mac.dmg`;
  const label = (full, short) => `<span class="l-full">${full}</span><span class="l-short">${short}</span>`;
  const soon = (os, name, cls, logo, subject) => `<a class="btn${cls}" data-os="${os}" data-u="hello" data-d="noforgetti.com" data-q="?subject=${encodeURIComponent(subject)}">${logo}${label(T(lang, `For ${name}: soon`, `Für ${name}: bald`), T(lang, `${name}: soon`, `${name}: bald`))}</a>`;
  const win = RELEASED
    ? `<a class="btn" data-os="win" href="${file("x64")}" data-arm="${file("arm64")}">${WIN_LOGO}${label(T(lang, "Download for Windows", "Für Windows laden"), "Windows")}</a>`
    : soon("win", "Windows", "", WIN_LOGO, T(lang, "Noforgetti for Windows: tell me when it is ready", "Noforgetti für Windows: Bescheid sagen, wenn es so weit ist"));
  const mac = RELEASED && MAC_DOWNLOAD
    ? `<a class="btn ghost" data-os="mac" href="${dmg}">${APPLE_LOGO}${label(T(lang, "Download for Mac", "Für Mac laden"), "Mac")}</a>`
    : soon("mac", "Mac", " ghost", APPLE_LOGO, T(lang, "Noforgetti for Mac: tell me when it is ready", "Noforgetti für Mac: Bescheid sagen, wenn es so weit ist"));
  const macItem = MAC_DOWNLOAD
    ? `<a href="${dmg}">${APPLE_LOGO}<span><b>Mac</b><small>${T(lang, "Apple silicon, M1 or newer", "Apple-Chip, M1 oder neuer")}</small></span></a>`
    : `<span class="off">${APPLE_LOGO}<span><b>Mac</b><small>${T(lang, "Coming soon", "Kommt bald")}</small></span></span>`;
  const other = !RELEASED ? "" : `<span class="dl-other"><button type="button" class="dl-other-btn" aria-label="${T(lang, "Other versions", "Andere Versionen")}"><span>${T(lang, "Other versions", "Andere Versionen")}</span><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg></button>` +
    `<span class="dl-pop">` +
    `<a href="${file("x64")}">${WIN_LOGO}<span><b>Windows</b><small>${T(lang, "x64, for most computers", "x64, für die meisten Rechner")}</small></span></a>` +
    `<a href="${file("arm64")}">${WIN_LOGO}<span><b>Windows ARM64</b><small>${T(lang, "Snapdragon and other ARM computers", "Snapdragon und andere ARM-Rechner")}</small></span></a>` +
    macItem +
    `<a class="all" href="${REPO}/releases/latest">${T(lang, "All versions on GitHub", "Alle Versionen auf GitHub")}</a>` +
    `</span></span>`;
  return html.replace(/<div class="cta"([^>]*?)\sdata-dl([^>]*)><\/div>/g,
    (all, a, b) => `<div class="cta"${a} data-dl${b}>${win}${mac}${other}</div>`);
}

// Our address is not shipped as a mailto link or plain text (outside the imprint, which keeps it readable):
// it becomes an element that site.js turns into a link. Without scripts it reads "hello (at) noforgetti.com".
const MAIL = "hello@noforgetti.com", MAIL_AT = "hello (at) noforgetti.com";
function hideAddress(html) {
  const anchor = new RegExp(`<a ([^>]*?)href="mailto:${MAIL.replace(".", "\\.")}(\\?[^"]*)?"([^>]*)>([\\s\\S]*?)</a>`, "g");
  html = html.replace(anchor, (all, a, q, b, inner) => `<a ${a}data-u="hello" data-d="noforgetti.com"${q ? ` data-q="${q}"` : ""}${b}>${inner.split(MAIL).join(MAIL_AT)}</a>`);
  return html.split(/(<[^>]*>)/).map((part) => (part.startsWith("<") ? part : part.split(MAIL).join(`<span data-u="hello" data-d="noforgetti.com">${MAIL_AT}</span>`))).join("");
}

// One full page around the main content.
  function page({ lang, title, description, path, alternates, current, main, schema, ogType, noindex }) {
    const html = `<!doctype html>
<html lang="${lang}">
<head>
${head({ lang, path, alternates, ogType, schema, noindex })}
<title>${esc(title)}</title>
<meta name="description" content="${esc(description)}">
<meta property="og:title" content="${esc(title)}">
<meta property="og:description" content="${esc(description)}">
</head>
<body>
${hideAddress(`${header({ lang, current, alternates })}\n${main}\n${footer({ lang, alternates })}`)}
${sheets(lang)}
${langHint(lang, alternates)}
<script src="/site.js" defer></script>
</body>
</html>
`;
    return downloads(expand(html, lang).replaceAll('href="https://license.noforgetti.com/support"', `href="https://license.noforgetti.com/support?lang=${lang}"`), lang);
  }

  return { page, head, header, footer, sheets, langHint, at };
}
