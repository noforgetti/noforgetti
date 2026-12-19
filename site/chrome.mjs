// What every page shares: the head tags, header, footer, the imprint/privacy sheets and the scripts.
// Everything is rendered at build time, so the HTML a crawler gets is complete without JavaScript.
import { readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { SITE, REPO, MAC_READY, T, esc, only, expand } from "./site.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const SHEETS = readFileSync(join(here, "index.html"), "utf8").match(/<template id="sheets">([\s\S]*?)<\/template>/)[1];

export const LOGO = `<svg viewBox="0 0 512 512" aria-hidden="true"><path d="M256 16C440 16 496 72 496 256C496 440 440 496 256 496C72 496 16 440 16 256C16 72 72 16 256 16Z" fill="#362344"/><rect x="149" y="194" width="38" height="124" rx="19" fill="#D7F477"/><rect x="207" y="148" width="38" height="216" rx="19" fill="#D7F477"/><rect x="267" y="118" width="38" height="276" rx="19" fill="#D7F477"/><rect x="325" y="194" width="38" height="124" rx="19" fill="#D7F477"/></svg>`;

// On the dark header: the app icon's colours (lime square, aubergine bars), as in the taskbar.
export const LOGO_LIME = `<svg viewBox="0 0 512 512" aria-hidden="true"><rect x="8" y="8" width="496" height="496" rx="118" fill="#D7F477"/><rect x="149" y="194" width="38" height="124" rx="19" fill="#362344"/><rect x="207" y="148" width="38" height="216" rx="19" fill="#362344"/><rect x="267" y="118" width="38" height="276" rx="19" fill="#362344"/><rect x="325" y="194" width="38" height="124" rx="19" fill="#362344"/></svg>`;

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

  function header({ lang, current, alternates }) {
    const other = lang === "de" ? "en" : "de";
    const cur = (id) => (id === current ? ' aria-current="page"' : "");
    const switchTo = alternates[other] ?? home(other);
    return `<a class="skip" href="#main">${T(lang, "Skip to content", "Zum Inhalt springen")}</a>
<header class="top" id="top"><div class="wrap">
  <a class="brand" href="${home(lang)}">${LOGO_LIME}Noforgetti</a>
  <nav aria-label="${T(lang, "Main", "Hauptnavigation")}">
    <a href="${home(lang)}#pricing">${T(lang, "Pricing", "Preise")}</a>
    <a href="${at("business", lang)}"${cur("business")}>${T(lang, "For companies", "Für Firmen")}</a>
    <a href="${at("help", lang)}"${cur("help")}>${T(lang, "Help", "Hilfe")}</a>
  </nav>
  <div class="switches">
    <a class="chip-btn js-lang" href="${switchTo}" hreflang="${other}" lang="${other}" data-lang="${other}" aria-label="${T(lang, "Auf Deutsch lesen", "Switch to English")}">${other.toUpperCase()}</a>
    <a class="btn small" href="${home(lang)}#download">${T(lang, "Download", "Laden")}</a>
    <details class="mnav"><summary class="chip-btn" aria-label="${T(lang, "Menu", "Menü")}"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M4 8h16M4 16h16"/></svg></summary>
      <div class="mnav-list"><a href="${home(lang)}#pricing">${T(lang, "Pricing", "Preise")}</a><a href="${at("business", lang)}">${T(lang, "For companies", "Für Firmen")}</a><a href="${at("help", lang)}">${T(lang, "Help", "Hilfe")}</a></div></details>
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
    <div><a class="brand" href="${home(lang)}">${LOGO}Noforgetti</a><div>${T(lang, "Free for you.<br>The source code is public.", "Kostenlos für dich.<br>Der Quellcode ist öffentlich.")}</div></div>
    ${col(T(lang, "Solutions", "Lösungen"), [
      [at("solutions", lang), T(lang, "All solutions", "Alle Lösungen")], [at("teams-meeting-notes", lang), T(lang, "Teams meeting notes", "Teams-Meetings")],
      [at("google-meet-transcription", lang), T(lang, "Google Meet", "Google Meet")], [at("transcribe-interviews", lang), T(lang, "Interviews", "Interviews")],
      [at("transcribe-audio-files", lang), T(lang, "Audio files", "Audiodateien")], [at("gdpr-transcription", lang), T(lang, "GDPR", "DSGVO")]])}
    ${col(T(lang, "Professions", "Berufe"), [
      [at("practice", lang), T(lang, "Practice and therapy", "Praxis und Therapie")], [at("law-firm", lang), T(lang, "Law firm", "Kanzlei")],
      [at("tax-advice", lang), T(lang, "Tax advice", "Steuerberatung")], [at("consulting", lang), T(lang, "Consulting", "Beratung")]])}
    ${col(T(lang, "Compare", "Vergleiche"), [
      [at("ai-note-taker-without-bot", lang), T(lang, "Without a bot: all tools", "Ohne Bot: alle Werkzeuge")],
      [at("otter-alternative", lang), T(lang, "Otter alternative", "Otter-Alternative")], [at("granola-alternative", lang), T(lang, "Granola alternative", "Granola-Alternative")],
      [at("fireflies-alternative", lang), T(lang, "Fireflies alternative", "Fireflies-Alternative")], [at("jamie-alternative", lang), T(lang, "Jamie alternative", "Jamie-Alternative")]])}
    ${col(T(lang, "Companies", "Firmen"), [
      [at("business", lang), T(lang, "For companies", "Für Firmen")], [at("deploy", lang), T(lang, "Deploy in a company", "Im Unternehmen verteilen")],
      [at("privacy-pack", lang), T(lang, "Privacy documents", "Datenschutz-Unterlagen")]])}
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
  <p class="disclaimer">${T(lang, "Noforgetti is independent and not affiliated with Microsoft, Zoom, Google, Cisco or the other providers named. The names are trademarks of their owners.", "Noforgetti ist unabhängig und nicht mit Microsoft, Zoom, Google, Cisco oder den anderen genannten Anbietern verbunden. Die Namen sind Marken ihrer Inhaber.")}</p></div></footer>`;
  }

  // The imprint and privacy sheets are on every page (opened by their address, :target), so nobody leaves the page.
  const sheets = (lang) => only(SHEETS, lang).replace(/\saria-label="Close"/g, ` aria-label="${T(lang, "Close", "Schließen")}"`);

  // For German browsers on the English page: a small line instead of an automatic redirect (it is shown by site.js).
  const langHint = (lang, alternates) => lang === "en" && alternates.de
    ? `<div class="langhint" hidden lang="de"><span>Diese Seite gibt es auch auf Deutsch.</span> <a href="${alternates.de}" hreflang="de" data-lang="de">Auf Deutsch lesen</a><button type="button" aria-label="Schließen">×</button></div>`
    : "";

  // <div class="cta" data-dl></div> becomes the download buttons. Windows first and the Mac button beside it;
// site.js puts the visitor's own system first and, on a phone, offers to mail the link. While there is no
// Mac build the Mac button says "soon" and opens a mail to us, so people can ask to be told.
function downloads(html, lang) {
  const win = `<a class="btn" data-os="win" href="${REPO}/releases/latest" data-full="${T(lang, "Download for Windows", "Für Windows laden")}" data-short="${T(lang, "For Windows", "Für Windows")}">${T(lang, "Download for Windows", "Für Windows laden")}</a>`;
  const mac = MAC_READY
    ? `<a class="btn ghost" data-os="mac" href="${REPO}/releases/latest" data-full="${T(lang, "Download for Mac", "Für Mac laden")}" data-short="${T(lang, "For Mac", "Für Mac")}">${T(lang, "For Mac", "Für Mac")}</a>`
    : `<a class="btn ghost" data-os="mac" data-u="hello" data-d="noforgetti.com" data-q="?subject=${encodeURIComponent(T(lang, "Noforgetti for Mac: tell me when it is ready", "Noforgetti für Mac: Bescheid sagen, wenn es so weit ist"))}" data-full="${T(lang, "For Mac: soon", "Für Mac: bald")}" data-short="${T(lang, "For Mac: soon", "Für Mac: bald")}">${T(lang, "For Mac: soon", "Für Mac: bald")}</a>`;
  return html.replace(/<div class="cta"([^>]*?)\sdata-dl([^>]*)><\/div>/g,
    (all, a, b) => `<div class="cta"${a} data-dl${b} data-phone="${T(lang, "Send me the link", "Link an mich schicken")}">${win}${mac}</div>`);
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
    return downloads(expand(html, lang), lang);
  }

  return { page, head, header, footer, sheets, langHint, at };
}
