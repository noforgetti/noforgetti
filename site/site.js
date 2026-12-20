// Noforgetti website: everything here is an addition. The pages read fine without it (all text is in the
// HTML); the script handles light/dark, the download buttons, the list of more apps, the phone menu, the
// help search and the imprint/privacy sheets.
// URL switches for screenshots: ?static=1 (every animation in its end state), ?os=mac|win.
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

  // ---- download buttons: the visitor's system first. Phones get the same buttons: one tap downloads. ----
  const ua = navigator.userAgent;
  const os = qs.get("os") || (/Macintosh|Mac OS/.test(ua) && !/iPhone|iPad/.test(ua) ? "mac" : "win");
  $$("[data-dl]").forEach((box) => {
    const win = box.querySelector('[data-os="win"]'), mac = box.querySelector('[data-os="mac"]');
    const set = (a, primary, full) => { a.classList.toggle("ghost", !primary); a.querySelector("span").textContent = full ? a.dataset.full : a.dataset.short; };
    navigator.userAgentData?.getHighEntropyValues?.(["architecture"]).then((h) => {
      if (os === "win" && h.architecture === "arm") win.href = win.dataset.arm;
    }).catch(() => {});
    if (os === "mac") {
      box.append(win); box.prepend(mac); set(mac, true, true); set(win, false, false);
      // Without a Mac build the Mac button is a mail to us, not a download: keep it quiet.
      if (mac.hasAttribute("data-u")) { mac.classList.add("ghost"); set(win, false, false); win.querySelector("span").textContent = win.dataset.full; }
    }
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
    // The three lines turn into an X while the menu is open ("Hamburgers" by Jonathan Suh, squeeze).
    menu.addEventListener("toggle", () => menu.querySelector(".hamburger")?.classList.toggle("is-active", menu.open));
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




  // ---- before, during, after: the list on the left follows the step being read ----
  // Lines of steps already read wipe away; a click on a list entry scrolls to its step.
  const hiw = document.querySelector(".hiw");
  if (hiw) {
    const btns = [...hiw.querySelectorAll(".hiw-btn")], steps = [...hiw.querySelectorAll(".hiw-step")];
    const fills = btns.map((b) => b.querySelector(".hiw-fill"));
    const mark = (i) => {
      btns.forEach((b, k) => b.classList.toggle("on", k === i));
      fills.forEach((f, k) => f.classList.toggle("passed", k < i));
    };
    // The step whose top has passed 30 % of the window is the one being read, where its line starts to fill.
    let at = -1, frame = 0;
    const follow = () => {
      const i = Math.max(0, steps.filter((st) => st.getBoundingClientRect().top < innerHeight * 0.3).length - 1);
      if (i !== at) { at = i; mark(i); }
    };
    addEventListener("scroll", () => { cancelAnimationFrame(frame); frame = requestAnimationFrame(follow); }, { passive: true });
    follow();
    btns.forEach((b, i) => b.addEventListener("click", () => steps[i].scrollIntoView({ behavior: "smooth", block: "center" })));
  }

  // ---- the note in the hero: points typed during the call, then the summary, as on Granola ----
  // The points appear letter by letter at a human pace. When the call ends "Summarizing" runs from the top down
  // over the points like a scan; what it has passed fades, and behind it the summary builds up line by line:
  // the own points in black, what the AI adds in grey.
  const win = document.querySelector(".win");
  if (win && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
    const wait = (ms) => new Promise((r) => setTimeout(r, ms));
    const rnd = (a, b) => a + Math.random() * (b - a);
    let seen = true;
    new IntersectionObserver(([e]) => { seen = e.isIntersecting; }).observe(win);
    const typed = win.querySelector(".typed"), body = win.querySelector(".win-body");
    const mine = [...win.querySelectorAll(".pt p:first-child")], ai = [...win.querySelectorAll(".pt .ai")];
    const mineText = mine.map((p) => p.textContent), aiText = ai.map((p) => p.textContent);
    const pill = win.querySelector(".win-pill"), gen = win.querySelector(".win-gen");
    const scan = document.createElement("i");
    scan.className = "scan";
    body.append(scan);
    const caretOn = (p) => mine.forEach((q) => q.classList.toggle("caret", q === p));
    const write = async (p, text) => {
      caretOn(p);
      for (const ch of text) { p.textContent += ch; await wait(ch === " " ? rnd(40, 90) : rnd(20, 48)); }
    };
    const SWEEP = 1700;
    (async () => {
      for (;;) {
        while (!seen || document.hidden) await wait(500);
        [...mine, ...ai].forEach((p) => { p.textContent = ""; p.classList.remove("gone", "in"); p.style.animationDelay = ""; });
        typed.classList.remove("out", "done"); pill.classList.remove("off"); gen.classList.remove("on", "ride"); gen.style.top = "";
        await wait(500);
        for (const [i, p] of mine.entries()) { await write(p, mineText[i]); await wait(rnd(350, 600)); }
        await wait(700);
        caretOn(null);
        pill.classList.add("off");
        // The pill rides down the body; it starts on the first line and ends under the last one.
        const top = body.offsetTop, h = body.offsetHeight, half = gen.offsetHeight / 2;
        gen.classList.add("ride");
        gen.style.top = `${top - half}px`;
        gen.classList.add("on");
        await wait(550);
        const ease = "cubic-bezier(.45, 0, .25, 1)";
        gen.animate([{ top: `${top - half}px` }, { top: `${top + h - half}px` }], { duration: SWEEP, easing: ease, fill: "forwards" });
        scan.animate([{ top: "-60px", opacity: 0 }, { opacity: 1, offset: 0.12 }, { opacity: 1, offset: 0.85 }, { top: `${h}px`, opacity: 0 }], { duration: SWEEP, easing: ease, fill: "forwards" });
        for (const p of mine) setTimeout(() => p.classList.add("gone"), SWEEP * Math.min(1, (p.offsetTop + p.offsetHeight / 2) / h));
        await wait(SWEEP);
        gen.classList.remove("on");
        await wait(250);
        // The summary: each point comes back with the AI's addition under it, one line after the other.
        typed.classList.add("done");
        ai.forEach((p, i) => { p.textContent = aiText[i]; });
        [...win.querySelectorAll(".pt p")].forEach((p, i) => { p.classList.remove("gone"); p.style.animationDelay = `${i * 110}ms`; p.classList.add("in"); });
        await wait(5200);
        typed.classList.add("out");
        await wait(700);
        gen.getAnimations().forEach((a) => a.cancel());
        scan.getAnimations().forEach((a) => a.cancel());
      }
    })();
  }

  // ---- people in the call: while Mia and Ben talk, the notes write themselves line by line ----
  // Without script (or with less motion) the finished notes simply stand there.
  const fen = document.querySelector(".fe-notes");
  if (fen && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
    const wait = (ms) => new Promise((r) => setTimeout(r, ms));
    const rnd = (a, b) => a + Math.random() * (b - a);
    let seen = false;
    new IntersectionObserver(([e]) => { seen = e.isIntersecting; }).observe(fen);
    const lines = [...fen.querySelectorAll("p, li")], text = lines.map((l) => l.textContent);
    (async () => {
      for (;;) {
        while (!seen || document.hidden) await wait(400);
        lines.forEach((l) => { l.textContent = ""; });
        await wait(700);
        for (const [i, l] of lines.entries()) {
          l.classList.add("caret");
          for (const ch of text[i]) { l.textContent += ch; await wait(ch === " " ? rnd(40, 90) : rnd(20, 48)); }
          l.classList.remove("caret");
          await wait(rnd(500, 900));
        }
        await wait(5000);
      }
    })();
  }

  // ---- ask: the question types itself, the answer follows with its sources, while the band is on screen ----
  const ask = document.querySelector(".askbox");
  if (ask && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
    const wait = (ms) => new Promise((r) => setTimeout(r, ms));
    const q = ask.querySelector(".q"), a = ask.querySelector(".a");
    const qt = q.textContent, at = a.textContent;
    let seen = false;
    new IntersectionObserver(([e]) => { seen = e.isIntersecting; }, { threshold: 0.4 }).observe(ask);
    (async () => {
      for (;;) {
        while (!seen || document.hidden) await wait(400);
        q.textContent = ""; a.textContent = ""; ask.classList.add("wait");
        q.classList.add("caret"); a.classList.remove("caret");
        await wait(400);
        for (const ch of qt) { q.textContent += ch; await wait(ch === " " ? 70 : 38); }
        q.classList.remove("caret"); a.classList.add("caret");
        await wait(700);
        for (const ch of at) { a.textContent += ch; await wait(9); }
        a.classList.remove("caret"); ask.classList.remove("wait");
        await wait(6000);
      }
    })();
  }

  // ---- the calls: Mia and Ben take turns, calmly ----
  // Short phrases with pauses; the mouth changes about three times a second between a resting smile and three
  // small shapes. Only while the hero is on screen, and not at all for people who asked for less motion.
  // The same pair also sits in the "during the call" picture further down; each call runs on its own.
  for (const call of matchMedia("(prefers-reduced-motion: reduce)").matches ? [] : document.querySelectorAll(".call")) {
    const wait = (ms) => new Promise((r) => setTimeout(r, ms));
    const rnd = (a, b) => a + Math.random() * (b - a);
    let seen = true;
    new IntersectionObserver(([e]) => { seen = e.isIntersecting; }).observe(call);
    const show = (t, i) => t.querySelectorAll("img").forEach((im, k) => im.classList.toggle("on", k === i));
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
    // Whoever listens nods now and then, slowly.
    call.querySelectorAll(".cv").forEach(async (t) => {
      for (;;) {
        await wait(rnd(3500, 7500));
        if (!seen || document.hidden || t.classList.contains("speaking")) continue;
        t.classList.add("nod");
        await wait(1900);
        t.classList.remove("nod");
      }
    });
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
