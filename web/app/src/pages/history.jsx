// The meeting history: newest first, grouped by day, with a mini player per meeting and the
// actions people need afterwards. Clicking a meeting opens its note in the window.
import { useEffect, useRef, useState } from "preact/hooks";
import { bridge } from "../bridge.js";
import { store, useStore, T, run, toast, dayLabel, relativeTime, minutes, clock, platform } from "../store.js";
import { playerFor, forgetPlayer, usePlayer } from "../player.js";
import { Icon } from "../icons.jsx";
import { Page, Button, IconButton, Badge, Confirm, Highlight, ProgressBar, SearchField, arrowKeys } from "../ui.jsx";
import { NoteView } from "./note.jsx";

const PAGE = 30;

export const trashName = () => (platform() === "windows" ? T("Recycle Bin", "Papierkorb") : T("Trash", "Papierkorb"));

export function History({ hidden, scroller }) {
  const { query, noteId } = useStore();
  const [list, setList] = useState(null); // { total, items }
  const [busy, setBusy] = useState({}); // id → progress text while summarising
  const [deleting, setDeleting] = useState(null);
  const request = useRef(0);
  const count = useRef(0);
  const listScroll = useRef(0);

  async function load(limit = PAGE, offset = 0) {
    const ticket = ++request.current;
    const result = await bridge.action("historyList", { query: store.get().query.trim(), offset, limit });
    if (ticket !== request.current || !result.ok) return;
    setList((old) => {
      const items = offset > 0 && old ? [...old.items, ...result.data.items] : result.data.items;
      count.current = items.length;
      return { total: result.data.total, items };
    });
  }

  useEffect(() => {
    const t = setTimeout(() => load(), query ? 200 : 0);
    return () => clearTimeout(t);
  }, [query]);
  useEffect(() => bridge.on("historyChanged", () => load(Math.max(PAGE, count.current))), []);

  // Keep the list's place while a note is open.
  useEffect(() => {
    if (noteId) return;
    scroller.current?.scrollTo(0, listScroll.current);
  }, [noteId]);
  const open = (item) => {
    listScroll.current = scroller.current?.scrollTop ?? 0;
    store.set({ noteId: item.id });
  };

  async function summarize(item) {
    setBusy((b) => ({ ...b, [item.id]: T("Summarising…", "Fasse zusammen …") }));
    const result = await run("historySummarize", { id: item.id }, (p) =>
      setBusy((b) => ({ ...b, [item.id]: p.percent != null ? `${p.text} ${p.percent} %` : p.text })));
    setBusy(({ [item.id]: _, ...rest }) => rest);
    if (result.ok) {
      if (result.message) toast(result.message);
      load(Math.max(PAGE, count.current));
    }
  }

  async function remove(item) {
    forgetPlayer(item.id);
    const result = await run("historyDelete", { id: item.id });
    if (!result.ok) return;
    if (store.get().noteId === item.id) store.set({ noteId: null });
    setList((old) => old && { total: old.total - 1, items: old.items.filter((i) => i.id !== item.id) });
    load(Math.max(PAGE, count.current - 1));
  }

  const noteItem = noteId && list?.items.find((i) => i.id === noteId);
  return (
    <div hidden={hidden}>
      {noteId && (
        <NoteView key={noteId} id={noteId} item={noteItem} busy={busy[noteId]}
          onBack={() => store.set({ noteId: null })}
          onSummarize={() => summarize(noteItem ?? { id: noteId })}
          onDelete={() => setDeleting(noteItem ?? { id: noteId, title: "", audio: [] })}
          onRenamed={(id, title) => {
            setList((old) => old && { ...old, items: old.items.map((i) => (i.id === noteId ? { ...i, id, title } : i)) });
            store.set({ noteId: id });
          }} />
      )}
      <div hidden={!!noteId}>
        <Page title={T("History", "Verlauf")} wide
          intro={list && (query.trim()
            ? (list.total === 1 ? T(`1 match for “${query.trim()}”`, `1 Treffer für „${query.trim()}“`)
              : T(`${list.total} matches for “${query.trim()}”`, `${list.total} Treffer für „${query.trim()}“`))
            : list.total > 0 && T(`${list.total} meetings`, `${list.total} Meetings`))}
          actions={<>
            <Button icon="fileAdd" onClick={() => run("historyTranscribeFile")}>{T("Transcribe a file…", "Datei transkribieren…")}</Button>
            <Button icon="folder" onClick={() => run("openFolder", { which: "transcripts" })}>{T("Open folder", "Ordner öffnen")}</Button>
          </>}>
          <SearchField query={query} class="narrow-only" />
          {list && <Meetings list={list} query={query.trim()} busy={busy} onOpen={open} onSummarize={summarize}
            onDelete={setDeleting} onMore={() => load(PAGE, list.items.length)} />}
        </Page>
      </div>
      {deleting && (
        <Confirm title={T("Delete this meeting?", "Dieses Meeting löschen?")} destructive action={T("Delete", "Löschen")}
          onClose={() => setDeleting(null)} onConfirm={() => remove(deleting)}>
          <p class="quote">{deleting.title ? `„${deleting.title}“` : ""}</p>
          <p>{deleting.audio?.length
            ? T(`The note and its audio go to the ${trashName()}.`, `Die Notiz und ihr Audio kommen in den ${trashName()}.`)
            : T(`The note goes to the ${trashName()}.`, `Die Notiz kommt in den ${trashName()}.`)}</p>
        </Confirm>
      )}
    </div>
  );
}

function Meetings({ list, query, busy, onOpen, onSummarize, onDelete, onMore }) {
  const sentinel = useRef();
  const ref = useRef();
  const more = list.items.length < list.total;
  // Loads the next page when the end of the list scrolls into view.
  useEffect(() => {
    if (!more || !sentinel.current) return;
    const watch = new IntersectionObserver((entries) => entries[0].isIntersecting && onMore(), { rootMargin: "400px" });
    watch.observe(sentinel.current);
    return () => watch.disconnect();
  }, [more, list.items.length]);

  if (list.items.length === 0) {
    return (
      <div class="empty">
        <Icon name={query ? "search" : "history"} size={28} />
        <p>{query
          ? T(`No meetings match “${query}”.`, `Keine Meetings passen zu „${query}“.`)
          : T("Meetings appear here as soon as the first one has been transcribed.", "Hier erscheinen deine Meetings, sobald das erste transkribiert ist.")}</p>
      </div>
    );
  }

  const groups = [];
  for (const item of list.items) {
    const label = dayLabel(new Date(item.start));
    if (groups.at(-1)?.label !== label) groups.push({ label, items: [] });
    groups.at(-1).items.push(item);
  }

  return (
    <div class="meetings" ref={ref} onKeyDown={(e) => e.target.matches(".meeting-open") && arrowKeys(e, ref.current, ".meeting-open")}>
      {groups.map((g) => (
        <section class="group" aria-label={g.label}>
          <h2 class="group-title">{g.label}</h2>
          <ul class="meeting-list">
            {g.items.map((item) => (
              <Meeting item={item} query={query} busy={busy[item.id]} onOpen={() => onOpen(item)}
                onSummarize={() => onSummarize(item)} onDelete={() => onDelete(item)} />
            ))}
          </ul>
        </section>
      ))}
      {more && <div ref={sentinel} class="more"><Button onClick={onMore}>{T("Show more", "Mehr anzeigen")}</Button></div>}
    </div>
  );
}

function Meeting({ item, query, busy, onOpen, onSummarize, onDelete }) {
  const [copied, setCopied] = useState(false);
  const transcribing = item.state === "transcribing";
  const failed = item.state === "failed";
  const start = new Date(item.start);

  const meta = [relativeTime(start), minutes(item.durationSeconds)];
  if (item.segments > 1) meta.push(T(`${item.segments} recordings`, `${item.segments} Aufnahmen`));

  async function copy() {
    const result = await run("historyCopyTranscript", { id: item.id });
    if (!result.ok) return;
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  }

  return (
    <li class={`meeting ${item.state ?? "done"}`}>
      <div class="meeting-head">
        <button type="button" class="meeting-open" onClick={onOpen} disabled={transcribing} title={item.title}>
          <span class="meeting-title"><Highlight text={item.title} query={query} /></span>
        </button>
        {item.hasSummary && <Badge>{T("Summary", "Zusammenfassung")}</Badge>}
      </div>
      <div class={`meeting-meta ${failed ? "danger" : ""}`}>
        {transcribing ? T(`Transcribing… ${item.progress ?? 0} %`, `Wird transkribiert … ${item.progress ?? 0} %`)
          : failed ? T("Transcription failed", "Transkription fehlgeschlagen")
          : busy ?? meta.join(" · ")}
        {(transcribing || failed || busy) && <span class="sr-only"> · {meta.join(" · ")}</span>}
      </div>
      {transcribing && <ProgressBar value={item.progress ?? 0} label={T("Transcribing", "Wird transkribiert")} />}
      {!transcribing && !(failed && !item.excerpt) && (
        <p class={`meeting-excerpt ${item.excerpt ? "" : "none"}`}>
          {item.excerpt ? <Highlight text={item.excerpt} query={query} /> : T("No speech was detected.", "Keine Sprache erkannt.")}
        </p>
      )}
      {item.audio?.length > 0 && !transcribing && <MiniPlayer item={item} />}
      <div class="meeting-actions">
        {!transcribing && !failed && (
          <Button onClick={onSummarize} disabled={!!busy}>
            {item.hasSummary ? T("Summarise again", "Neu zusammenfassen") : T("Summarise", "Zusammenfassen")}
          </Button>
        )}
        {!transcribing && !failed && (
          <IconButton icon={copied ? "check" : "copy"} onClick={copy}
            label={copied ? T("Copied", "Kopiert") : T("Copy transcript", "Transkript kopieren")} />
        )}
        <IconButton icon="trash" onClick={onDelete} label={T("Delete", "Löschen")} />
      </div>
    </li>
  );
}

/** Play, a seek bar and the time: the meeting's segments in order, both tracks in step. */
export function MiniPlayer({ item, large }) {
  const player = usePlayer(playerFor(item));
  const failedBefore = useRef(false);
  useEffect(() => {
    if (player.failed && !failedBefore.current) toast(T("The audio could not be played.", "Das Audio ließ sich nicht abspielen."));
    failedBefore.current = player.failed;
  });
  const duration = player.duration || item.durationSeconds;
  const position = Math.min(player.position, duration);
  const active = player.playing || position > 0;
  return (
    <div class={`player ${active ? "active" : ""} ${large ? "large" : ""}`}>
      <button type="button" class="play" onClick={() => player.toggle()}
        aria-label={player.playing ? T("Pause", "Pause") : T("Play", "Abspielen")} title={player.playing ? T("Pause", "Pause") : T("Play", "Abspielen")}>
        <Icon name={player.playing ? "pause" : "play"} size={large ? 16 : 12} />
      </button>
      <input type="range" class="seek" min="0" max={Math.max(1, Math.round(duration))} step="1" value={Math.round(position)}
        style={{ "--p": `${duration ? (100 * position) / duration : 0}%` }}
        aria-label={T("Position", "Position")} aria-valuetext={`${clock(position)} / ${clock(duration)}`}
        onInput={(e) => player.seek(Number(e.currentTarget.value))} />
      <span class="time">{active ? `${clock(position)} / ${clock(duration)}` : clock(duration)}</span>
    </div>
  );
}
