// The note view's logic, shared by the standalone note window (main.js) and the main window app
// (web/app): a calm reading view (summary first, the conversation with clickable times) and a
// plain-text editor that never rewrites what it does not touch. No host messaging in here; the
// caller decides what a click on a time, a link or a change means.
import MarkdownIt from "markdown-it";
import { EditorView, basicSetup } from "codemirror";
import { markdown } from "@codemirror/lang-markdown";
import { oneDark } from "@codemirror/theme-one-dark";
import { Compartment, Prec } from "@codemirror/state";

const md = new MarkdownIt({ html: false, linkify: true, breaks: false });

const TIME_SPEAKER = /^\[(\d{1,2}):(\d{2}):(\d{2})\]\s+(.+?):$/;
const META = /^\[!(info|note|abstract|tip)\]\s*/i;
const RECORDED = /^(Recorded|Aufgenommen)\b/i;

/**
 * Renders a note body into `view`.
 * options: me (own speaker label), summaryHeadings (h2 texts that start the summary),
 * playFromHere (tooltip of a time), onSeek(segment, seconds), onLink(href).
 * Returns { hasSummary }.
 */
export function renderNote(view, body, { me, summaryHeadings = [], playFromHere = "", onSeek, onLink } = {}) {
  view.innerHTML = md.render(body);

  // "> [!info] Aufgenommen …" callouts become quiet meta lines; each one starts a recording segment.
  const walker = document.createTreeWalker(view, NodeFilter.SHOW_ELEMENT);
  const metas = [];
  const lines = [];
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node.tagName === "BLOCKQUOTE") metas.push(node);
    if (node.tagName === "P" && node.firstElementChild?.tagName === "STRONG" && node.firstChild === node.firstElementChild) lines.push(node);
  }

  for (const quote of metas) {
    const first = quote.querySelector("p");
    if (!first || !META.test(first.textContent)) continue;
    first.innerHTML = first.innerHTML.replace(/^\s*\[!\w+\]\s*/, "");
    quote.classList.add("meta");
  }

  // Number segments in document order so a time can be mapped to the audio of its segment.
  let segment = -1;
  for (const node of view.querySelectorAll("blockquote.meta, p")) {
    if (node.matches("blockquote.meta")) {
      if (RECORDED.test(node.textContent.trim())) segment++;
      continue;
    }
    if (!lines.includes(node)) continue;

    const strong = node.firstElementChild;
    const match = strong.textContent.match(TIME_SPEAKER);
    if (!match) continue;

    const [, h, m, s, speaker] = match;
    const seconds = Number(h) * 3600 + Number(m) * 60 + Number(s);
    const time = document.createElement("button");
    time.type = "button";
    time.className = "time";
    time.textContent = `${h === "0" || h === "00" ? "" : h + ":"}${m}:${s}`;
    time.title = playFromHere;
    const seg = Math.max(segment, 0);
    time.addEventListener("click", () => onSeek?.(seg, seconds));

    const who = document.createElement("span");
    who.className = "speaker" + (speaker === me ? " me" : "");
    who.textContent = speaker;

    // Everything after the speaker (text, links, bold, a line typed right below) is one block,
    // otherwise each piece becomes its own cell of the line's grid and wraps word by word.
    const text = document.createElement("span");
    text.className = "text";
    while (strong.nextSibling) text.append(strong.nextSibling);

    node.classList.add("line");
    // Where the line starts in the audio, so a player can mark the passage being played.
    node.dataset.segment = String(seg);
    node.dataset.seconds = String(seconds);
    strong.replaceWith(time, who, text);
  }

  // The summary section gets a card of its own, so it is the first thing you see.
  for (const heading of view.querySelectorAll("h2")) {
    if (!summaryHeadings.includes(heading.textContent.trim())) continue;
    const card = document.createElement("section");
    card.className = "summary";
    heading.before(card);
    let next = heading;
    while (next && !(next !== heading && next.tagName === "H2")) {
      const following = next.nextElementSibling;
      card.append(next);
      next = following;
    }
  }

  for (const link of view.querySelectorAll("a[href]")) {
    link.addEventListener("click", (e) => {
      e.preventDefault();
      onLink?.(link.getAttribute("href"));
    });
  }

  return { hasSummary: !!view.querySelector("section.summary") };
}

/** The rendered summary without its heading, as HTML (for Outlook and Teams) and plain text; null without one. */
export function summaryClip(view) {
  const card = view.querySelector("section.summary");
  if (!card) return null;
  const clone = card.cloneNode(true);
  clone.querySelector("h2")?.remove();
  // innerText needs layout, so measure the clone inside the page for a moment.
  clone.style.cssText = "position:fixed;left:-10000px;top:0;white-space:normal";
  document.body.append(clone);
  const text = clone.innerText.trim();
  clone.remove();
  clone.removeAttribute("style");
  return { html: `<div style="font-family:Segoe UI,Arial,sans-serif;font-size:11pt">${clone.innerHTML}</div>`, text };
}

/**
 * A Markdown editor in `parent`. Colours come from the page (CSS variables --text, --accent,
 * --accent-soft), syntax colours from One Dark when dark. onChange(text) runs on every edit.
 */
export function createEditor(parent, { doc = "", dark = false, onChange } = {}) {
  const themeSlot = new Compartment();
  const themeFor = (isDark) => [
    ...(isDark ? [oneDark] : []),
    // Highest precedence: the page's own colours win over One Dark's background.
    Prec.highest(EditorView.theme({
      "&": { height: "100%", fontSize: "14px", backgroundColor: "transparent", color: "var(--text, inherit)" },
      ".cm-scroller": { fontFamily: "'Cascadia Mono', Consolas, ui-monospace, Menlo, monospace", lineHeight: "1.6" },
      ".cm-content": { maxWidth: "760px", margin: "0 auto", padding: "24px 32px 120px", caretColor: "var(--accent, auto)" },
      ".cm-gutters": { display: "none" },
      ".cm-activeLine": { backgroundColor: "transparent" },
      "&.cm-focused": { outline: "none" },
      "&.cm-focused .cm-cursor": { borderLeftColor: "var(--accent, currentColor)" },
    }, { dark: isDark })),
  ];

  const view = new EditorView({
    doc,
    parent,
    extensions: [
      basicSetup,
      markdown(),
      EditorView.lineWrapping,
      themeSlot.of(themeFor(dark)),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) onChange?.(update.state.doc.toString());
      }),
    ],
  });

  return {
    view,
    text: () => view.state.doc.toString(),
    /** Replaces the whole text without reporting it as an edit. */
    setText(text) {
      const current = view.state.doc.toString();
      if (current === text) return;
      view.setState(view.state.update({ changes: { from: 0, to: current.length, insert: text } }).state);
    },
    setDark: (isDark) => view.dispatch({ effects: themeSlot.reconfigure(themeFor(isDark)) }),
    focus: () => view.focus(),
    destroy: () => view.destroy(),
  };
}
