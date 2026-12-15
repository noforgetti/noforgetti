// One meeting's note inside the window: the reading view (summary first, times that play the
// recording from there) and the editor, both from the shared note module of web/editor.
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { renderNote, summaryClip, createEditor } from "../../../editor/src/note.js";
import { bridge } from "../bridge.js";
import { useStore, T, run, dayLabel, clockTime, minutes } from "../store.js";
import { playerFor } from "../player.js";
import { Button, IconButton, Segmented } from "../ui.jsx";
import { MiniPlayer } from "./history.jsx";

const SUMMARY_HEADINGS = ["Summary", "Zusammenfassung"];

/** Copies formatted text (for Outlook and Teams) with plain text beside it. */
async function copyRich({ html, text }) {
  try {
    await navigator.clipboard.write([new ClipboardItem({
      "text/html": new Blob([html], { type: "text/html" }),
      "text/plain": new Blob([text], { type: "text/plain" }),
    })]);
    return true;
  } catch {
    // Older webviews: copy a selection of the formatted text instead.
    const holder = document.createElement("div");
    holder.innerHTML = html;
    holder.style.cssText = "position:fixed;left:-10000px;top:0";
    document.body.append(holder);
    const range = document.createRange();
    range.selectNodeContents(holder);
    getSelection().removeAllRanges();
    getSelection().addRange(range);
    const ok = document.execCommand("copy");
    getSelection().removeAllRanges();
    holder.remove();
    return ok;
  }
}

export function NoteView({ id, item, busy, onBack, onSummarize, onDelete, onRenamed }) {
  const { host } = useStore();
  const [note, setNote] = useState(null);
  const [error, setError] = useState("");
  const [mode, setMode] = useState("read");
  const [status, setStatus] = useState("");
  const [hasSummary, setHasSummary] = useState(!!item?.hasSummary);
  const [copied, setCopied] = useState("");
  const [renaming, setRenaming] = useState(false);
  const read = useRef();
  const edit = useRef();
  const editor = useRef(null);
  const body = useRef("");
  const dirty = useRef(false);
  const saveTimer = useRef(0);
  const dark = document.documentElement.dataset.theme === "dark";

  async function load() {
    const result = await bridge.action("historyNote", { id });
    if (!result.ok) return setError(result.message || T("The note could not be read.", "Die Notiz ließ sich nicht lesen."));
    body.current = result.data.body;
    editor.current?.setText(body.current);
    setNote(result.data);
  }
  useEffect(() => void load(), [id]);
  // A summary written meanwhile or an edit in another program shows up here too.
  useEffect(() => bridge.on("historyChanged", () => !dirty.current && load()), [id]);

  // ---- Reading ----
  useLayoutEffect(() => {
    if (mode !== "read" || !note) return;
    const result = renderNote(read.current, body.current, {
      me: host.texts.selfSpeaker,
      summaryHeadings: SUMMARY_HEADINGS,
      playFromHere: T("Play from here", "Ab hier abspielen"),
      onSeek: item?.audio?.length ? (segment, seconds) => {
        const player = playerFor(item);
        player.seekTo(segment, seconds);
        player.play();
      } : null,
      onLink: (href) => run("openUrl", { url: href }),
    });
    read.current.classList.toggle("no-audio", !item?.audio?.length);
    setHasSummary(result.hasSummary);
  }, [note, mode, host.app.language, host.texts.selfSpeaker, item?.audio?.length]);

  // Marks the line being played: the last one whose time the player has reached.
  useEffect(() => {
    if (mode !== "read" || !note || !item?.audio?.length || !read.current) return;
    const player = playerFor(item);
    const lines = [...read.current.querySelectorAll("p.line")];
    let current = null;
    const update = () => {
      let found = null;
      if (player.playing || player.position > 0) {
        const now = player.position + 0.25;
        for (const line of lines) {
          if (player.startOf(Number(line.dataset.segment)) + Number(line.dataset.seconds) > now) break;
          found = line;
        }
      }
      if (found === current) return;
      current?.classList.remove("playing");
      found?.classList.add("playing");
      current = found;
    };
    update();
    const stop = player.subscribe(update);
    return () => {
      stop();
      current?.classList.remove("playing");
    };
  }, [note, mode, host.app.language, host.texts.selfSpeaker, item]);

  // ---- Editing ----
  async function save() {
    clearTimeout(saveTimer.current);
    if (!dirty.current || !editor.current) return;
    body.current = editor.current.text();
    dirty.current = false;
    const result = await bridge.action("historySaveNote", { id, body: body.current });
    setStatus(result.ok ? T("Saved", "Gespeichert") : result.message || T("Not saved", "Nicht gespeichert"));
  }

  useEffect(() => {
    if (mode !== "edit" || !note) return;
    editor.current = createEditor(edit.current, {
      doc: body.current,
      dark,
      onChange: () => {
        dirty.current = true;
        setStatus(T("Editing…", "Wird bearbeitet …"));
        clearTimeout(saveTimer.current);
        // Autosave shortly after typing stops, like Notes on a Mac.
        saveTimer.current = setTimeout(save, 800);
      },
    });
    editor.current.focus();
    const onKey = (e) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        save();
      }
    };
    addEventListener("keydown", onKey);
    return () => {
      removeEventListener("keydown", onKey);
      save();
      editor.current.destroy();
      editor.current = null;
    };
  }, [mode, !!note]);
  useEffect(() => editor.current?.setDark(dark), [dark]);

  // Escape goes back to the list from the reading view.
  useEffect(() => {
    const onKey = (e) => {
      if (e.key !== "Escape" || e.defaultPrevented || mode !== "read" || renaming || document.querySelector("dialog[open]")) return;
      if (e.target.closest?.("input, textarea, select")) return;
      onBack();
    };
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  }, [mode, renaming]);

  async function copySummary() {
    const clip = read.current && summaryClip(read.current);
    if (clip && (await copyRich(clip))) flash("summary");
  }

  async function copyTranscript() {
    if ((await run("historyCopyTranscript", { id })).ok) flash("transcript");
  }

  function flash(what) {
    setCopied(what);
    setTimeout(() => setCopied(""), 1500);
  }

  async function summarize() {
    await save();
    onSummarize();
  }

  async function rename(title) {
    setRenaming(false);
    if (!title.trim() || title.trim() === item?.title) return;
    const result = await run("historyRename", { id, title: title.trim() });
    if (result.ok && result.data?.id) onRenamed(result.data.id, title.trim());
  }

  const title = item?.title ?? body.current.match(/^#\s+(.+)$/m)?.[1] ?? "";
  const start = item && new Date(item.start);
  const meta = item ? [`${dayLabel(start)}, ${clockTime(start)}`, minutes(item.durationSeconds)] : [];
  if (item?.segments > 1) meta.push(T(`${item.segments} recordings`, `${item.segments} Aufnahmen`));

  return (
    <article class="note" aria-label={title}>
      <div class="note-bar">
        <Button kind="plain" icon="back" class="back" onClick={onBack}>{T("History", "Verlauf")}</Button>
        <span class="status" role="status">{busy ?? status}</span>
        <Segmented label={T("View", "Ansicht")} value={mode} onChange={async (m) => {
          if (m === "read") await save();
          setMode(m);
        }} options={[{ value: "read", label: T("Read", "Lesen") }, { value: "edit", label: T("Edit", "Bearbeiten") }]} />
      </div>

      <header class="note-head">
        {renaming ? (
          <input class="field title-field" value={title} aria-label={T("Title", "Titel")} ref={(el) => el && document.activeElement !== el && el.focus()}
            onKeyDown={(e) => {
              if (e.key === "Enter") rename(e.currentTarget.value);
              if (e.key === "Escape") (e.preventDefault(), setRenaming(false));
            }}
            onBlur={(e) => rename(e.currentTarget.value)} />
        ) : (
          <h1 class="note-title" title={title}>{title}</h1>
        )}
        {meta.length > 0 && <p class="note-meta">{meta.join(" · ")}</p>}
        <div class="note-actions">
          {hasSummary
            ? <Button kind="primary" icon={copied === "summary" ? "check" : "copy"} onClick={copySummary}>
                {copied === "summary" ? T("Copied", "Kopiert") : T("Copy summary", "Zusammenfassung kopieren")}</Button>
            : <Button kind="primary" icon="sparkle" onClick={summarize} disabled={!!busy}>{T("Summarise", "Zusammenfassen")}</Button>}
          <Button icon="external" onClick={async () => (await save(), run("historyOpenFile", { id }))} title={note?.path}>
            {T("Open as file", "Als Datei öffnen")}</Button>
          {hasSummary && <Button kind="plain" onClick={summarize} disabled={!!busy}>{T("Summarise again", "Neu zusammenfassen")}</Button>}
          <span class="note-tools">
            <IconButton icon={copied === "transcript" ? "check" : "copy"} onClick={copyTranscript}
              label={copied === "transcript" ? T("Copied", "Kopiert") : T("Copy transcript", "Transkript kopieren")} />
            {host.app.features?.rename && <IconButton icon="edit" label={T("Rename", "Umbenennen")} onClick={() => setRenaming(true)} />}
            <IconButton icon="trash" label={T("Delete", "Löschen")} onClick={onDelete} />
          </span>
        </div>
      </header>

      {error && <p class="note-error">{error}</p>}
      <div class="note-read" ref={read} hidden={mode !== "read"} />
      {mode === "edit" && <div class="note-edit" ref={edit} />}

      {item?.audio?.length > 0 && <div class="note-player"><MiniPlayer item={item} large /></div>}
    </article>
  );
}
