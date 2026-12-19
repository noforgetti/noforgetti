// Noforgetti website: everything here is an addition. The pages read fine without it (all text is in the
// HTML); the script handles light/dark, the download buttons, the hero scene, the small tile animations,
// the question "what applies to me?", the help search and the imprint/privacy sheets.
// URL switches for screenshots: ?static=1 (every animation in its end state), ?os=mac|win|phone.
(() => {
  const qs = new URLSearchParams(location.search);
  const root = document.documentElement;
  const de = root.lang === "de";
  const L = (en, deText) => (de ? deText : en);
  const store = (k, v) => { try { if (v === undefined) return localStorage.getItem(k); if (v === null) localStorage.removeItem(k); else localStorage.setItem(k, v); } catch { /* storage blocked */ } return null; };
  const $$ = (s, el = document) => [...el.querySelectorAll(s)];

  // ---- appearance: System follows the computer; Light and Dark are remembered on this device ----
  const media = matchMedia("(prefers-color-scheme: dark)");
  const chosen = () => { const t = store("theme"); return t === "light" || t === "dark" ? t : "system"; };
  function applyTheme() {
    const c = chosen();
    root.dataset.theme = c === "system" ? (media.matches ? "dark" : "light") : c;
    $$("[data-theme-set]").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.themeSet === c)));
  }
  media.addEventListener("change", applyTheme);
  document.addEventListener("click", (e) => {
    const b = e.target.closest("[data-theme-set]");
    if (!b) return;
    store("theme", b.dataset.themeSet === "system" ? null : b.dataset.themeSet);
    applyTheme();
  });
  if (qs.get("theme") === "dark" || qs.get("theme") === "light") root.dataset.theme = qs.get("theme"); else applyTheme();

  // ---- our address: built here, so it is not in the page as a link or as plain text ----
  $$("[data-u]").forEach((e) => {
    const addr = `${e.dataset.u}@${e.dataset.d}`;
    if (e.tagName === "A") { e.href = `mailto:${addr}${e.dataset.q || ""}`; if (e.textContent.includes("(at)")) e.textContent = e.textContent.replace("hello (at) noforgetti.com", addr); }
    else e.replaceWith(Object.assign(document.createElement("a"), { href: `mailto:${addr}`, textContent: addr }));
  });

  // ---- language: the switch remembers the choice; German browsers get a line, never a redirect ----
  document.addEventListener("click", (e) => {
    const a = e.target.closest("a[data-lang]");
    if (a) store("lang", a.dataset.lang);
  });
  const hint = document.querySelector(".langhint");
  if (hint && (navigator.language || "").toLowerCase().startsWith("de") && !store("lang") && !store("lang-hint")) {
    hint.hidden = false;
    hint.querySelector("button").addEventListener("click", () => { hint.hidden = true; store("lang-hint", "closed"); });
  }

  // ---- download buttons: the visitor's system first; on a phone, offer to send the link ----
  const ua = navigator.userAgent;
  const os = qs.get("os") || (/Android|iPhone|iPad/.test(ua) ? "phone" : /Macintosh|Mac OS/.test(ua) ? "mac" : "win");
  $$("[data-dl]").forEach((box) => {
    const win = box.querySelector('[data-os="win"]'), mac = box.querySelector('[data-os="mac"]');
    const set = (a, primary, full) => { a.classList.toggle("ghost", !primary); a.textContent = full ? a.dataset.full : a.dataset.short; };
    if (os === "phone") {
      box.replaceChildren(Object.assign(document.createElement("a"), { className: "btn", href: "mailto:?subject=Noforgetti&body=" + encodeURIComponent("https://noforgetti.com"), textContent: box.dataset.phone }));
    } else if (os === "mac") {
      box.append(win); box.prepend(mac); set(mac, true, true); set(win, false, false);
      // Without a Mac build the Mac button is a mail to us, not a download: keep it quiet.
      if (mac.hasAttribute("data-u")) { mac.classList.add("ghost"); set(win, false, false); win.textContent = win.dataset.full; }
    }
    const sys = box.parentElement.querySelector(".cta-sys");
    if (sys && os === "phone") sys.textContent = L("Noforgetti runs on Windows and Mac. Open on your computer: noforgetti.com", "Noforgetti läuft auf Windows und Mac. Am Rechner öffnen: noforgetti.com");
  });
  // No lookup of the newest release here: asking api.github.com when the page loads would send every
  // visitor's IP address to GitHub before they clicked anything. The buttons point at the release page
  // (releases/latest) and GitHub serves the files only after the click.

  // ---- the app window in the hero is drawn at its own size and scaled to the width it gets ----
  $$(".nfwin").forEach((w) => {
    const fit = () => w.style.setProperty("--k", String(w.clientWidth / w.firstElementChild.offsetWidth));
    new ResizeObserver(fit).observe(w);
    fit();
  });

  // ---- "and 17 more": opens on hover, keyboard focus or tap; Esc and a click elsewhere close it ----
  $$(".apps-more").forEach((w) => {
    const b = w.querySelector("button");
    let pinned = false;
    const set = (on) => { w.toggleAttribute("data-open", on); b.setAttribute("aria-expanded", String(on)); };
    w.addEventListener("pointerenter", (e) => { if (e.pointerType === "mouse") set(true); });
    w.addEventListener("pointerleave", (e) => { if (e.pointerType === "mouse" && !pinned) set(false); });
    b.addEventListener("focus", () => { if (b.matches(":focus-visible")) set(true); });
    b.addEventListener("blur", () => { if (!pinned) set(false); });
    b.addEventListener("click", () => { pinned = !pinned; set(pinned); });
    w.addEventListener("close", () => { pinned = false; set(false); });
  });
  document.addEventListener("keydown", (e) => { if (e.key === "Escape") $$(".apps-more[data-open]").forEach((w) => w.dispatchEvent(new Event("close"))); });
  document.addEventListener("click", (e) => $$(".apps-more[data-open]").forEach((w) => { if (!w.contains(e.target)) w.dispatchEvent(new Event("close")); }));

  // ---- forward a page, copy a link ----
  document.addEventListener("click", (e) => {
    const b = e.target.closest("[data-copy]");
    if (!b) return;
    navigator.clipboard?.writeText(b.dataset.copy);
    const old = b.textContent; b.textContent = L("Copied", "Kopiert"); setTimeout(() => (b.textContent = old), 1400);
  });

  // ---- help search: one small index per language, built with the site ----
  const search = document.querySelector("[data-search]");
  if (search) {
    let index;
    const box = document.querySelector("[data-results]"), topics = $$(".topic");
    const run = async () => {
      const q = search.value.trim().toLowerCase();
      topics.forEach((t) => (t.hidden = !!q && !t.textContent.toLowerCase().includes(q)));
      if (!q) { box.hidden = true; box.replaceChildren(); return; }
      index ??= await fetch(`/help-search-${de ? "de" : "en"}.json`).then((r) => r.json()).catch(() => []);
      const words = q.split(/\s+/);
      const hits = index.filter((p) => words.every((w) => (p.t + " " + p.x).toLowerCase().includes(w))).slice(0, 8);
      box.replaceChildren(...(hits.length ? hits.map((p) => {
        const at = Math.max(0, p.x.toLowerCase().indexOf(words[0]));
        const a = Object.assign(document.createElement("a"), { href: p.u, className: "result" });
        a.append(Object.assign(document.createElement("b"), { textContent: p.t }), Object.assign(document.createElement("span"), { textContent: "… " + p.x.slice(Math.max(0, at - 40), at + 120) + " …" }));
        return a;
      }) : [Object.assign(document.createElement("p"), { textContent: L("Nothing found. Try another word, or write to us.", "Nichts gefunden. Versuch ein anderes Wort oder schreib uns.") })]));
      box.hidden = false;
    };
    search.addEventListener("input", run);
  }

  // ---- imprint and privacy: they open over the page, so nobody leaves it ----
  // Each has its own address (#imprint, #privacy) for links from the app, the README or a letter; it works
  // without JavaScript (:target). Escape and the close button close them; opened from this page, closing goes
  // Back (so Back and close agree), otherwise to #_, which matches nothing; the URL is cleaned after.
  let sheetFromPage = false;
  const openSheet = () => document.querySelector(".sheet:target");
  const closeSheet = () => { if (sheetFromPage) history.back(); else location.hash = "_"; sheetFromPage = false; };
  $$('a[href="#imprint"], a[href="#privacy"]').forEach((a) => a.addEventListener("click", () => { sheetFromPage = true; }));
  $$(".js-close").forEach((a) => a.addEventListener("click", (e) => { e.preventDefault(); closeSheet(); }));
  document.addEventListener("keydown", (e) => { if (e.key === "Escape" && openSheet()) closeSheet(); });
  const onHash = () => {
    if (location.hash === "#_") history.replaceState(null, "", location.pathname + location.search);
    openSheet()?.querySelector(".sheet-body").focus();
  };
  addEventListener("hashchange", onHash);
  onHash();

})();
