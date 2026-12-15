// Step 2: the recording becomes text, always on this PC. Model rows after Handy's model list:
// a mark (picked, not downloaded, downloading), name and badge, description, two rising bars.
import { useState } from "preact/hooks";
import { S, T, setSetting, run } from "../store.js";
import { Icon } from "../icons.jsx";
import { Page, Group, Row, Select, Button, ChoiceList, Confirm, Badge, Bars, ProgressRing, ProgressBar, DownloadMark } from "../ui.jsx";

const accuracyWord = (v) => v >= 5 ? T("very high", "sehr hoch") : v === 4 ? T("high", "hoch") : v === 3 ? T("medium", "mittel") : v === 2 ? T("low", "gering") : T("very low", "sehr gering");
const speedWord = (v) => v >= 5 ? T("very fast", "sehr schnell") : v === 4 ? T("fast", "schnell") : v === 3 ? T("medium", "mittel") : v === 2 ? T("slow", "langsam") : T("very slow", "sehr langsam");

/** Download state of the picked model, for this page and the first start. */
export function downloading(speech) {
  const model = speech.models.find((m) => m.engine === speech.engine);
  return speech.download.active ? { percent: speech.download.percent, text: speech.download.text, model } : null;
}

export function Speech() {
  const sp = S().speech;
  const [deleting, setDeleting] = useState(false);
  const download = downloading(sp);

  const options = sp.models.map((m) => {
    const picked = m.engine === sp.engine;
    const loading = picked && download;
    return {
      ...m,
      value: m.engine,
      mark: loading ? <ProgressRing value={download.percent} />
        : m.installed ? undefined // the list's own radio
        : <DownloadMark />,
      loading,
    };
  });

  return (
    <Page title={T("Speech recognition", "Spracherkennung")} intro={T(
      "Step 2: the recording becomes text. This always runs on this PC, even offline; audio never leaves it.",
      "Schritt 2: Aus der Aufnahme wird Text. Das läuft immer auf diesem PC, auch offline; das Audio verlässt ihn nie.")}>

      <Group footer={sp.languageNote}>
        <Row title={T("Meeting language", "Sprache der Meetings")}
          control={(id) => <Select value={sp.language} options={sp.languages} labelledBy={id} onChange={(v) => setSetting("speech.language", v)} />} />
      </Group>

      <Group plain title={T("Model", "Modell")} footer={T("A model is downloaded once in the background when you pick it.",
        "Ein Modell wird einmalig im Hintergrund geladen, sobald du es auswählst.")}>
        <ChoiceList cards label={T("Model", "Modell")} value={sp.engine} options={options} selectOnFocus={false}
          onChange={(v) => setSetting("speech.engine", v)}
          render={(m) => (
            <span class="choice-text model">
              <span class="choice-title">
                <span class="ellipsis" title={m.name}>{m.name}</span>
                {m.badge && <Badge>{m.badge}</Badge>}
                <span class="size">{m.size}</span>
              </span>
              <span class="choice-desc">{m.description}</span>
              <span class="ratings">
                <span class="rating"><span class="rating-label">{T("Accuracy", "Genauigkeit")}</span><Bars value={m.accuracy} /><span>{accuracyWord(m.accuracy)}</span></span>
                <span class="rating"><span class="rating-label">{T("Speed", "Tempo")}</span><Bars value={m.speed} /><span>{speedWord(m.speed)}</span></span>
              </span>
              {m.loading ? (
                <span class="model-state loading">
                  <ProgressBar value={m.loading.percent} label={m.loading.text} />
                  <span>{T(`Downloading… ${m.loading.percent} %`, `Wird geladen … ${m.loading.percent} %`)}</span>
                  {sp.download.cancellable && (
                    // Inside the card, which picks the model on click: keep the click to the button.
                    <Button onClick={(e) => (e.stopPropagation(), run("cancelDownload"))}>{T("Cancel", "Abbrechen")}</Button>
                  )}
                </span>
              ) : (
                <span class={`model-state ${m.installed ? "ok" : ""}`}>
                  {m.installed && <Icon name="check" size={12} />}
                  {m.installed ? T("Downloaded", "Geladen") : T("Downloaded when picked", "Wird bei Auswahl geladen")}
                </span>
              )}
            </span>
          )} />
      </Group>

      {sp.engine === "Whisper" && (
        <Group title={T("Whisper options", "Whisper-Optionen")}
          footer={T("Turbo is accurate, Small is quicker on a PC without a graphics card.", "Turbo ist genau, Small ist auf PCs ohne Grafikkarte schneller.")}>
          <Row title={T("Model size", "Variante")}
            control={(id) => <Select value={sp.whisperModel} options={sp.whisperModels} labelledBy={id} onChange={(v) => setSetting("speech.whisperModel", v)} />} />
        </Group>
      )}

      <Group title={T("Storage", "Speicher")}>
        <Row title={T("Downloaded models", "Heruntergeladene Modelle")}
          description={sp.storage.unusedCount === 0
            ? T("Only the model in use is on this PC.", "Auf diesem PC liegt nur das Modell, das gerade genutzt wird.")
            : T(`${sp.storage.unusedCount} unused, ${sp.storage.unusedSize}. Deleted models are downloaded again if you pick them.`,
                `${sp.storage.unusedCount} ungenutzt, ${sp.storage.unusedSize}. Gelöschte Modelle werden neu geladen, wenn du sie wieder auswählst.`)}
          control={<Button disabled={sp.storage.unusedCount === 0} onClick={() => setDeleting(true)}>{T("Delete unused", "Ungenutzte löschen")}</Button>} />
      </Group>

      {deleting && (
        <Confirm destructive action={T("Delete", "Löschen")} onClose={() => setDeleting(false)} onConfirm={() => run("deleteUnusedModels")}
          title={T(`Delete ${sp.storage.unusedCount} unused speech models?`, `${sp.storage.unusedCount} ungenutzte Sprachmodelle löschen?`)}>
          <p>{T(`This frees ${sp.storage.unusedSize}. They are downloaded again when you pick them.`,
            `Das gibt ${sp.storage.unusedSize} frei. Sie werden neu geladen, wenn du sie wieder auswählst.`)}</p>
        </Confirm>
      )}
    </Page>
  );
}
