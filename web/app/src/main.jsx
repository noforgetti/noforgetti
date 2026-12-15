// Noforgetti's main window: sidebar, history with the note view, settings pages, first start.
import { render } from "preact";
import { useEffect, useRef } from "preact/hooks";
import "./app.css";
import { bridge } from "./bridge.js";
import { store, useStore, navigate, T, run } from "./store.js";
import { Icon, Mark } from "./icons.jsx";
import { arrowKeys, SearchField, ProgressBar, ProgressRing } from "./ui.jsx";
import { History } from "./pages/history.jsx";
import { Recording } from "./pages/recording.jsx";
import { Speech, downloading } from "./pages/speech.jsx";
import { Summary } from "./pages/summary.jsx";
import { General, Privacy, About, SUPPORT_URL } from "./pages/general.jsx";
import { Onboarding } from "./pages/onboarding.jsx";
import { FeedbackSheet } from "./feedback.jsx";

const PAGES = [
  ["history", "history", () => T("History", "Verlauf")],
  ["recording", "mic", () => T("Recording", "Aufnahme")],
  ["speech", "speech", () => T("Speech recognition", "Spracherkennung")],
  ["summary", "sparkle", () => T("Summary", "Zusammenfassung")],
  ["general", "settings", () => T("General", "Allgemein")],
  ["privacy", "shield", () => T("Privacy", "Datenschutz")],
  ["about", "info", () => T("About", "Info")],
];
const VIEWS = { recording: Recording, speech: Speech, summary: Summary, general: General, privacy: Privacy, about: About };

// ---- Theme: the host says (Windows app mode), otherwise the system preference ------------------

const media = matchMedia("(prefers-color-scheme: dark)");
function applyTheme() {
  const host = store.get().host;
  const dark = typeof host?.app.dark === "boolean" ? host.app.dark : media.matches;
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  if (host) document.documentElement.lang = host.app.language;
}
media.addEventListener("change", applyTheme);

bridge.on("state", (m) => {
  store.set({ host: m.state });
  applyTheme();
});
bridge.on("navigate", (m) => navigate(m.page || "history", m.noteId ?? null));
bridge.on("feedback", () => store.set({ feedback: true }));

// ---- Sidebar ---------------------------------------------------------------------------------------

/** Focuses the visible search field (sidebar, or the history page in a narrow window). */
function focusSearch() {
  const visible = () => [...document.querySelectorAll(".search input")].find((el) => el.offsetParent);
  if (!visible()) navigate("history");
  setTimeout(() => visible()?.focus());
}

function Search() {
  const { query } = useStore();
  useEffect(() => {
    const onKey = (e) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f" && !e.target.closest?.(".cm-editor")) {
        e.preventDefault();
        focusSearch();
      }
    };
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  }, []);
  return <SearchField query={query} class="wide-only" />;
}

function Sidebar() {
  const { host, page } = useStore();
  const list = useRef();
  const { update, version } = host.app;
  const available = update?.status === "available";
  const download = host.speech && downloading(host.speech);
  return (
    <nav class="sidebar" aria-label={T("Pages", "Seiten")}>
      <div class="brand">
        <Mark size={30} />
        <div class="brand-text">
          <span class="app-name">Noforgetti</span>
        </div>
      </div>
      <Search />
      <button type="button" class="nav-item narrow-only" aria-label={T("Search meetings", "Meetings durchsuchen")} title={T("Search", "Suchen")}
        onClick={focusSearch}>
        <Icon name="search" size={16} />
      </button>
      <ul class="nav" ref={list} onKeyDown={(e) => arrowKeys(e, list.current, ".nav-item")}>
        {PAGES.map(([id, icon, label]) => (
          <li>
            <button type="button" class="nav-item" aria-current={page === id ? "page" : undefined} title={label()}
              onClick={() => navigate(id)}>
              <Icon name={icon} size={16} />
              <span class="nav-label">{label()}</span>
            </button>
          </li>
        ))}
      </ul>
      {download && (
        // After Handy: what is downloading, how far, how fast; opens the model page.
        <div class="download-status">
          <button type="button" class="download-open" onClick={() => navigate("speech")} title={download.text}
            aria-label={T(`Downloading ${download.model?.name ?? "model"}: ${download.percent} %`, `${download.model?.name ?? "Modell"} wird geladen: ${download.percent} %`)}>
            <span class="download-head wide-only">
              <span class="dot pulse" aria-hidden="true" />
              <span class="nav-label">{T(`Downloading ${download.model?.name ?? "model"}`, `Lade ${download.model?.name ?? "Modell"}`)}</span>
              <span class="num">{download.percent} %</span>
            </span>
            <span class="download-bar wide-only">
              <ProgressBar value={download.percent} />
              {host.speech.download.speed && <span class="num">{host.speech.download.speed}</span>}
            </span>
            <span class="narrow-only"><ProgressRing value={download.percent} /></span>
          </button>
          {host.speech.download.cancellable && (
            <button type="button" class="download-cancel wide-only" onClick={() => run("cancelDownload")}
              aria-label={T("Cancel download", "Download abbrechen")} title={T("Cancel download and go back to the previous model", "Download abbrechen, zurück zum vorherigen Modell")}>
              <Icon name="close" size={11} />
            </button>
          )}
        </div>
      )}
      <button type="button" class="nav-item support-link" title={T("Support Noforgetti", "Noforgetti unterstützen")} onClick={() => run("openUrl", { url: SUPPORT_URL })}>
        <Icon name="heart" size={16} />
        <span class="nav-label">{T("Support", "Unterstützen")}</span>
      </button>
      <button type="button" class="nav-item feedback-link" title={T("Send feedback", "Feedback senden")} onClick={() => store.set({ feedback: true })}>
        <Icon name="feedback" size={16} />
        <span class="nav-label">{T("Send feedback", "Feedback senden")}</span>
      </button>
      <button type="button" class={`status ${available ? "accent" : ""} ${download ? "after-download" : ""}`} onClick={() => navigate("about")}
        title={update?.text || undefined}>
        {available && <span class="dot" aria-hidden="true" />}
        <span class="nav-label">{available
          ? T(`Update ${update.version} available`, `Update ${update.version} verfügbar`)
          : update?.status === "upToDate" ? T(`Up to date · v${version}`, `Aktuell · v${version}`) : `v${version}`}</span>
      </button>
    </nav>
  );
}

function Toast() {
  const { toast } = useStore();
  return (
    <div class="toast-region" role="status" aria-live="polite">
      {toast && <div class="toast" key={toast.id}>{toast.text}</div>}
    </div>
  );
}

// ---- The window --------------------------------------------------------------------------------------

function App() {
  const s = useStore();
  const main = useRef();
  useEffect(() => main.current?.scrollTo(0, 0), [s.page]);
  if (!s.host) return null;
  if (s.host.app.firstRun && !s.onboarded) return <><Onboarding /><Toast /></>;

  const View = VIEWS[s.page];
  return (
    <div class="shell">
      <Sidebar />
      <main class="content" ref={main} id="content">
        <History hidden={s.page !== "history"} scroller={main} />
        {View && <div class="view" key={s.page}><View /></div>}
      </main>
      {s.feedback && <FeedbackSheet onClose={() => store.set({ feedback: false })} />}
      <Toast />
    </div>
  );
}

render(<App />, document.getElementById("app"));
applyTheme();
bridge.ready();
