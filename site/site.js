// Noforgetti website: everything here is an addition. The pages read fine without it (all text is in the
// HTML); the script handles light/dark, the download buttons, the list of more apps, the phone menu, the
// help search and the imprint/privacy sheets.
// URL switches for screenshots: ?static=1 (every animation in its end state), ?os=mac|win|phone.
(() => {
  const qs = new URLSearchParams(location.search);
  const root = document.documentElement;
  const de = root.lang === "de";
  const L = (en, deText) => (de ? deText : en);
  const store = (k, v) => { try { if (v === undefined) return localStorage.getItem(k); if (v === null) localStorage.removeItem(k); else localStorage.setItem(k, v); } catch { /* storage blocked */ } return null; };
  const $$ = (s, el = document) => [...el.querySelectorAll(s)];

  // ---- appearance: light unless Dark (or System on a dark computer) was chosen on this device ----
  const media = matchMedia("(prefers-color-scheme: dark)");
  const chosen = () => { const t = store("theme"); return t === "dark" || t === "system" ? t : "light"; };
  function applyTheme() {
    const c = chosen();
    root.dataset.theme = c === "system" ? (media.matches ? "dark" : "light") : c;
    $$("[data-theme-set]").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.themeSet === c)));
  }
  media.addEventListener("change", applyTheme);
  document.addEventListener("click", (e) => {
    const b = e.target.closest("[data-theme-set]");
    if (!b) return;
    store("theme", b.dataset.themeSet === "light" ? null : b.dataset.themeSet);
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

  // ---- "+17 more": a click or tap opens the list, a second click, Esc or a click elsewhere closes it ----
  const closeApps = (except) => $$(".apps-more[data-open]").forEach((w) => { if (w !== except) { w.toggleAttribute("data-open", false); w.querySelector("button").setAttribute("aria-expanded", "false"); } });
  $$(".apps-more").forEach((w) => {
    const b = w.querySelector("button");
    b.addEventListener("click", () => {
      const on = !w.hasAttribute("data-open");
      closeApps(w);
      w.toggleAttribute("data-open", on);
      b.setAttribute("aria-expanded", String(on));
    });
  });
  document.addEventListener("keydown", (e) => { if (e.key === "Escape") closeApps(null); });
  document.addEventListener("click", (e) => { if (!e.target.closest(".apps-more")) closeApps(null); });

  // ---- the small menu on phones closes after a choice, Esc or a tap elsewhere ----
  const menu = document.querySelector(".mnav");
  if (menu) {
    menu.addEventListener("click", (e) => { if (e.target.closest("a")) menu.open = false; });
    document.addEventListener("click", (e) => { if (menu.open && !menu.contains(e.target)) menu.open = false; });
    document.addEventListener("keydown", (e) => { if (e.key === "Escape") menu.open = false; });
  }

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




  // ---- before, during, after: tabs that move on by themselves until someone picks one ----
  const steps = document.querySelector(".steps3");
  if (steps) {
    const tabs = [...steps.querySelectorAll(".st-tab")], panes = [...steps.querySelectorAll(".st-pane")];
    let at = 0;
    const pick = (i, focus) => {
      at = i;
      tabs.forEach((t, k) => { t.setAttribute("aria-selected", String(k === i)); t.tabIndex = k === i ? 0 : -1; });
      panes.forEach((p, k) => p.classList.toggle("on", k === i));
      if (focus) tabs[i].focus();
    };
    const manual = () => steps.classList.remove("auto");
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) steps.classList.add("auto");
    tabs.forEach((t, k) => {
      t.addEventListener("click", () => { manual(); pick(k); });
      t.querySelector(".st-bar").addEventListener("animationend", () => {
        if (steps.classList.contains("auto") && k === at) pick((at + 1) % tabs.length);
      });
    });
    steps.querySelector(".st-tabs").addEventListener("keydown", (e) => {
      const d = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
      if (!d) return;
      e.preventDefault(); manual(); pick((at + d + tabs.length) % tabs.length, true);
    });
    new IntersectionObserver(([e]) => steps.classList.toggle("paused", !e.isIntersecting)).observe(steps);
    steps.addEventListener("mouseenter", () => steps.classList.add("hold"));
    steps.addEventListener("mouseleave", () => steps.classList.remove("hold"));
  }

  // ---- the note in the hero: points typed during the call, then the summary when it ends ----
  // Typed letter by letter at a human pace; after the last point the "listening" pill turns into
  // "Summarizing", the typed points give way to the summary and the tasks, line by line. Then again.
  const win = document.querySelector(".win");
  if (win && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
    const wait = (ms) => new Promise((r) => setTimeout(r, ms));
    const rnd = (a, b) => a + Math.random() * (b - a);
    let seen = true;
    new IntersectionObserver(([e]) => { seen = e.isIntersecting; }).observe(win);
    const typed = win.querySelector(".typed"), lines = [...typed.querySelectorAll("p")];
    const texts = lines.map((p) => p.textContent);
    const made = [...win.querySelectorAll(".made .x")];
    const pill = win.querySelector(".win-pill"), gen = win.querySelector(".win-gen");
    const caretOn = (p) => lines.forEach((q) => q.classList.toggle("caret", q === p));
    (async () => {
      for (;;) {
        while (!seen || document.hidden) await wait(500);
        lines.forEach((p) => { p.textContent = ""; });
        typed.classList.remove("out"); pill.classList.remove("off"); gen.classList.remove("on");
        made.forEach((x) => x.classList.remove("on"));
        await wait(900);
        for (const [i, p] of lines.entries()) {
          caretOn(p);
          for (const ch of texts[i]) { p.textContent += ch; await wait(ch === " " ? rnd(60, 140) : rnd(35, 95)); }
          await wait(rnd(700, 1100));
        }
        await wait(1400);
        caretOn(null);
        pill.classList.add("off"); gen.classList.add("on");
        await wait(1900);
        typed.classList.add("out");
        await wait(350);
        for (const x of made) { x.classList.add("on"); await wait(260); }
        gen.classList.remove("on");
        await wait(5200);
        made.forEach((x) => x.classList.remove("on"));
        await wait(700);
      }
    })();
  }

  // ---- the call in the hero: Mia and Ben take turns, calmly ----
  // Short phrases with pauses; the mouth changes about three times a second between a resting smile and three
  // small shapes. Only while the hero is on screen, and not at all for people who asked for less motion.
  const call = document.querySelector(".call");
  if (call && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
    const wait = (ms) => new Promise((r) => setTimeout(r, ms));
    const rnd = (a, b) => a + Math.random() * (b - a);
    let seen = true;
    new IntersectionObserver(([e]) => { seen = e.isIntersecting; }).observe(call);
    const show = (t, i) => t.querySelectorAll("img").forEach((im, k) => im.classList.toggle("on", k === i && i > 0));
    const phrase = async (t) => {
      const end = performance.now() + rnd(1400, 2800);
      let last = 0;
      while (performance.now() < end) {
        let i = 1 + Math.floor(Math.random() * 3);
        if (i === last) i = 1 + (i % 3);
        if (Math.random() < 0.22) i = 0;
        show(t, i); last = i;
        await wait(rnd(240, 380));
      }
      show(t, 0);
    };
    (async () => {
      const [mia, ben] = call.querySelectorAll(".cv");
      let who = mia;
      await wait(900);
      for (;;) {
        while (!seen || document.hidden) await wait(500);
        mia.classList.toggle("speaking", who === mia);
        ben.classList.toggle("speaking", who === ben);
        await phrase(who);
        if (Math.random() < 0.5) { await wait(rnd(450, 800)); await phrase(who); }
        await wait(rnd(500, 900));
        who.classList.remove("speaking");
        await wait(rnd(300, 600));
        who = who === mia ? ben : mia;
      }
    })();
  }

})();
