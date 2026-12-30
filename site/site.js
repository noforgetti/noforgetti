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

  // ---- download buttons: the visitor's system first. An installer is no use on a phone, so there the main button
  // sends the address to the computer. ----
  const ua = navigator.userAgent;
  const phone = qs.get("os") === "phone" || /Android|iPhone|iPad|iPod/.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1);
  const os = qs.get("os") || (/Macintosh|Mac OS/.test(ua) && !/iPhone|iPad/.test(ua) ? "mac" : "win");
  $$("[data-dl]").forEach((box) => {
    const win = box.querySelector('[data-os="win"]'), mac = box.querySelector('[data-os="mac"]');
    const mail = (b) => b.hasAttribute("data-u"); // nothing to download yet: the button writes to us
    navigator.userAgentData?.getHighEntropyValues?.(["architecture"]).then((h) => {
      if (os === "win" && !mail(win) && h.architecture === "arm") win.href = win.dataset.arm;
    }).catch(() => {});
    if (phone && !mail(win)) {
      const url = `${location.origin}${de ? "/de/" : "/"}`;
      const send = Object.assign(document.createElement("a"), { className: "btn", textContent: L("Send it to my computer", "An meinen Rechner schicken"),
        href: `mailto:?subject=Noforgetti&body=${encodeURIComponent(url)}` });
      send.addEventListener("click", (e) => { if (navigator.share) { e.preventDefault(); navigator.share({ title: "Noforgetti", url }).catch(() => {}); } });
      win.replaceWith(send);
      mac.remove();
    } else if (os === "mac") {
      box.prepend(mac);
      // A mail to us is not a download: the button that downloads stays the strong one.
      if (!mail(mac) || mail(win)) { mac.classList.remove("ghost"); win.classList.add("ghost"); }
    }
  });
  // No lookup of the newest release here: asking api.github.com when the page loads would send every
  // visitor's IP address to GitHub before they clicked anything. The buttons point at the release page
  // (releases/latest) and GitHub serves the files only after the click.

  // ---- The list of further apps: a click or tap opens the list, a second click, Esc or a click elsewhere closes it ----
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

  // ---- the hero picture lets go of the screen when "Notes without the effort" reaches it ----
  // The note stays in view while the page scrolls; it should start moving up with the list exactly when the list's
  // heading arrives, with the top of the note a few pixels above the heading. A sticky element lets go where its
  // box ends, so the box ends at that point: heading top, less the gap, plus the screen height, less where the note
  // sits on the screen. Measured from the layout (the landing animation has finished by then) and again on resize.
  const pile = document.querySelector(".pile"), cols = pile?.querySelector(".pile-cols");
  const stick = cols?.querySelector(".pile-stick"), note = stick?.querySelector(".win"), list = pile?.querySelector(".rows-sec h2");
  if (cols && stick && note && list) {
    const wide = matchMedia("(min-width: 1024px)");
    const GAP = 10;
    // When that point lies past the end of the hero block, the block grows by the difference, so the picture never
    // reaches into the next section.
    const anchor = () => {
      cols.style.height = "";
      pile.style.paddingBottom = "";
      pile.style.marginBottom = "";
      if (!wide.matches) return;
      const art = note.offsetParent;
      const noteTop = art.offsetTop + note.offsetTop;
      const top = (el) => el.getBoundingClientRect().top + scrollY;
      const end = top(list) - GAP + stick.offsetHeight - noteTop - top(cols);
      const room = cols.offsetHeight;
      if (end > room) pile.style.paddingBottom = `${end - room}px`;
      cols.style.height = `${end}px`;
      // Below the note the sticky box is empty once the coloured pieces have faded, so the next section may start
      // right under the note (or under the list, whichever is lower) instead of under that empty box.
      const shown = top(cols) + end - stick.offsetHeight + noteTop + note.offsetHeight;
      const last = list.closest(".rows-sec").lastElementChild.getBoundingClientRect().bottom + scrollY;
      const cut = top(pile) + pile.offsetHeight - (Math.max(shown, last) + 64);
      if (cut > 0) pile.style.marginBottom = `${-cut}px`;
    };
    anchor();
    document.fonts?.ready.then(anchor);
    new ResizeObserver(anchor).observe(pile);
  }

  // ---- the hero note and the live page tell the story of one call ----
  // Mia and Ben talk; what each says appears word by word while that person's mouth moves (the call card offers
  // say()). In the hero the call then ends: a fine bar reads down the conversation and marks each line for a
  // moment, and the long talk gives way to a much shorter summary with the tasks. On the live page further down
  // your own points get typed beside the conversation. Without script, or with less motion, the end state stands.
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const pause = (ms) => new Promise((r) => setTimeout(r, ms));
  const rand = (a, b) => a + Math.random() * (b - a);
  const watch = (el) => { const o = { seen: false }; new IntersectionObserver(([e]) => { o.seen = e.isIntersecting; }).observe(el); return o; };
  const idle = async (o) => { while (!o.seen || document.hidden) await pause(400); };
  const shown = (el) => getComputedStyle(el).display !== "none";
  const speak = async (call, p, text) => {
    const words = text.split(" "), span = p.querySelector("span");
    span.textContent = "";
    p.classList.remove("wait");
    const talk = call?.say?.(+p.dataset.who, words.length * 180 + 300);
    for (const [i, w] of words.entries()) { span.textContent += (i ? " " : "") + w; await pause(rand(120, 220)); }
    await talk;
  };
  const type = async (el, text) => {
    el.classList.add("caret");
    for (const ch of text) { el.textContent += ch; await pause(ch === " " ? rand(40, 90) : rand(22, 50)); }
    el.classList.remove("caret");
  };

  const win = document.querySelector(".win");
  if (win && !calm) {
    const o = watch(win);
    const call = win.closest(".art").querySelector(".call");
    const body = win.querySelector(".win-body"), tx = win.querySelector(".tx"), bar = win.querySelector(".bar");
    const lines = [...tx.querySelectorAll("p")], said = lines.map((p) => p.querySelector("span").textContent);
    const pill = win.querySelector(".win-pill"), gen = win.querySelector(".win-gen");
    const SWEEP = 2800;
    (async () => {
      for (;;) {
        await idle(o);
        win.classList.remove("sum-on");
        tx.classList.remove("out");
        lines.forEach((p) => { p.className = "wait"; });
        pill.classList.remove("off");
        body.classList.remove("fade");
        await pause(600);
        for (const [i, p] of lines.entries()) {
          if (!shown(p)) continue;
          await speak(call, p, said[i]);
          await pause(rand(250, 500));
        }
        await pause(900);
        pill.classList.add("off");
        gen.classList.add("on");
        await pause(500);
        const top = tx.offsetTop, h = tx.offsetHeight;
        bar.animate([{ top: `${top}px`, opacity: 0 }, { opacity: 1, offset: 0.06 }, { opacity: 1, offset: 0.94 }, { top: `${top + h}px`, opacity: 0 }], { duration: SWEEP });
        for (const p of lines.filter(shown)) {
          const at = SWEEP * ((p.offsetTop - top + p.offsetHeight / 2) / h);
          setTimeout(() => p.classList.add("hit"), at);
          setTimeout(() => p.classList.add("gone"), at + 550);
        }
        await pause(SWEEP + 500);
        tx.classList.add("out");
        await pause(500);
        gen.classList.remove("on");
        win.classList.add("sum-on");
        win.querySelectorAll(".sum > *").forEach((el, i) => { el.style.animation = "none"; void el.offsetWidth; el.style.animation = ""; el.style.animationDelay = `${i * 140}ms`; });
        await pause(6500);
        body.classList.add("fade");
        await pause(700);
      }
    })();
  }

  const live = document.querySelector(".lv");
  if (live && !calm) {
    const o = watch(live);
    const call = live.closest(".stage").querySelector(".call");
    const lines = [...live.querySelectorAll(".lv-tx p")], said = lines.map((p) => p.querySelector("span").textContent);
    const own = [...live.querySelectorAll(".lv-own li")], mine = own.map((li) => li.textContent);
    (async () => {
      for (;;) {
        await idle(o);
        lines.forEach((p) => p.classList.add("wait"));
        own.forEach((li) => { li.textContent = ""; });
        await pause(700);
        // They talk; you note a point while they go on, then a second one.
        await speak(call, lines[0], said[0]); await pause(300);
        await speak(call, lines[1], said[1]); await pause(400);
        await Promise.all([type(own[0], mine[0]), speak(call, lines[2], said[2])]); await pause(400);
        await type(own[1], mine[1]);
        await pause(5000);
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
        // Hold the box at its finished size, so it does not grow while the text types itself.
        q.style.minHeight = a.style.minHeight = "";
        q.style.minHeight = `${q.getBoundingClientRect().height}px`; a.style.minHeight = `${a.getBoundingClientRect().height}px`;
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
    const phrase = async (t, ms = rnd(1400, 2800)) => {
      const end = performance.now() + ms;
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
    // In the hero and on the live page the story decides who talks: the call only moves the mouth it is told to.
    if (call.matches(".art .call, .st-call")) {
      const cv = call.querySelectorAll(".cv");
      cv.forEach((t) => t.classList.remove("speaking"));
      call.say = async (i, ms) => { cv[i].classList.add("speaking"); await phrase(cv[i], ms); cv[i].classList.remove("speaking"); };
      continue;
    }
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
