// Noforgetti note view: a calm reading view (summary first, the conversation with clickable
// times) and a plain-text editor that never rewrites what it does not touch. Talks to the app
// through WebView2 messages; the app owns the file, the audio and the summary.
import { renderNote, summaryClip, createEditor } from "./note.js";

const host = window.chrome?.webview;
const post = (message) => host?.postMessage(message);

const state = { body: "", mode: "read", labels: {}, dark: false, editor: null, dirty: false };
const $ = (id) => document.getElementById(id);

// ---- Reading view ------------------------------------------------------------------------------

function renderReading() {
  const { hasSummary } = renderNote($("read"), state.body, {
    me: state.labels.me,
    summaryHeadings: state.labels.summaryHeadings,
    playFromHere: state.labels.playFromHere ?? "",
    onSeek: (segment, seconds) => post({ type: "seek", segment, seconds }),
    onLink: (href) => post({ type: "link", href }),
  });
  $("copySummary").hidden = !hasSummary;
}

async function copySummary() {
  const clip = summaryClip($("read"));
  if (!clip) return;
  try {
    await navigator.clipboard.write([
      new ClipboardItem({
        "text/html": new Blob([clip.html], { type: "text/html" }),
        "text/plain": new Blob([clip.text], { type: "text/plain" }),
      }),
    ]);
  } catch {
    post({ type: "copyText", text: clip.text, html: clip.html });
  }
  flash($("copySummary"), state.labels.copied);
}

function flash(button, text) {
  const original = button.textContent;
  button.textContent = text;
  setTimeout(() => (button.textContent = original), 1500);
}

// ---- Editing ------------------------------------------------------------------------------------

let saveTimer = 0;

function ensureEditor() {
  if (state.editor) return;
  state.editor = createEditor($("edit"), {
    doc: state.body,
    dark: state.dark,
    onChange: () => {
      state.dirty = true;
      $("status").textContent = state.labels.unsaved ?? "";
      clearTimeout(saveTimer);
      // Autosave shortly after typing stops, like Notes on a Mac.
      saveTimer = setTimeout(save, 800);
    },
  });
}

function save() {
  if (!state.editor || !state.dirty) return;
  state.body = state.editor.text();
  state.dirty = false;
  post({ type: "changed", body: state.body });
}

function setMode(mode) {
  if (state.mode === "edit" && mode === "read") save();
  state.mode = mode;
  document.body.dataset.mode = mode;
  $("modeRead").classList.toggle("active", mode === "read");
  $("modeEdit").classList.toggle("active", mode === "edit");

  if (mode === "edit") {
    ensureEditor();
    state.editor.setText(state.body);
    state.dirty = false;
    state.editor.focus();
  } else {
    renderReading();
  }
}

// ---- Player -------------------------------------------------------------------------------------

function clock(seconds) {
  const s = Math.max(0, Math.floor(seconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const pad = (n) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`;
}

function showPlayer(player) {
  $("player").hidden = !player.available;
  if (!player.available) return;
  $("play").textContent = player.playing ? "❚❚" : "▶";
  $("play").title = player.playing ? state.labels.pause : state.labels.play;
  $("position").textContent = `${clock(player.position)} / ${clock(player.duration)}`;
  $("progress").style.width = `${player.duration > 0 ? (100 * player.position) / player.duration : 0}%`;
}

// ---- Messages from the app ----------------------------------------------------------------------

host?.addEventListener("message", (event) => {
  const message = event.data;
  switch (message.type) {
    case "load": {
      state.body = message.body;
      state.labels = message.labels;
      if (state.dark !== message.dark) {
        document.documentElement.classList.toggle("dark", message.dark);
        state.editor?.setDark(message.dark);
      }
      state.dark = message.dark;
      for (const [key, value] of Object.entries(message.labels)) {
        for (const node of document.querySelectorAll(`[data-label="${key}"]`)) node.textContent = value;
      }
      $("status").textContent = "";
      setMode(message.mode ?? state.mode);
      break;
    }
    case "player":
      showPlayer(message);
      break;
    case "saved":
      if (!state.dirty) $("status").textContent = state.labels.saved ?? "";
      break;
    case "busy":
      $("status").textContent = message.text ?? "";
      break;
    case "flush":
      save();
      post({ type: "flushed" });
      break;
  }
});

$("modeRead").addEventListener("click", () => setMode("read"));
$("modeEdit").addEventListener("click", () => setMode("edit"));
$("copySummary").addEventListener("click", copySummary);
$("openFile").addEventListener("click", () => post({ type: "openFile" }));
$("summarize").addEventListener("click", () => post({ type: "summarize" }));
$("play").addEventListener("click", () => post({ type: "toggle" }));
$("bar").addEventListener("click", (e) => {
  const rect = e.currentTarget.getBoundingClientRect();
  post({ type: "seekFraction", fraction: (e.clientX - rect.left) / rect.width });
});
document.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
    e.preventDefault();
    save();
  }
});
window.addEventListener("beforeunload", save);

post({ type: "ready" });
