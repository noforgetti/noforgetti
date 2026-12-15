// Step 1: when Noforgetti records, with which devices, and what it keeps.
import { useState } from "preact/hooks";
import { S, T, setSetting, run } from "../store.js";
import { Page, Group, Row, Toggle, Select, NumberField, Button, ChoiceList, Confirm } from "../ui.jsx";

/** The three start modes, also used by the first start. */
export const startModes = () => [
  { value: "Ask", title: T("Ask every time", "Jedes Mal fragen"), badge: T("Recommended", "Empfohlen"), description: T(
    "Recording starts at once so nothing is lost, and a small card asks whether to keep it. \"Don't record\" deletes everything, even late in the call.",
    "Die Aufnahme startet sofort, damit nichts fehlt, und eine kleine Karte fragt, ob sie bleiben soll. „Nicht aufnehmen“ löscht alles, auch spät im Call.") },
  { value: "Always", title: T("Always record", "Immer aufnehmen"), description: T(
    "Every detected call is recorded and transcribed.", "Jeder erkannte Call wird aufgenommen und transkribiert.") },
  { value: "Manual", title: T("Only when I start it", "Nur von Hand"), description: T(
    "Nothing is recorded automatically. Start a recording from the tray menu.", "Nichts wird automatisch aufgenommen. Eine Aufnahme startest du über das Menü am Symbol.") },
];

export function Recording() {
  const r = S().recording;
  const [resetting, setResetting] = useState(false);
  const remembered = r.rememberedAlways + r.rememberedNever;
  const appRow = (app) => (
    <Row title={app.name} description={app.where}
      control={(id) => <Toggle checked={app.on} labelledBy={id} onChange={(v) => setSetting(`recording.app.${app.id}`, v)} />} />
  );

  return (
    <Page title={T("Recording", "Aufnahme")} intro={T(
      "Step 1: during a call Noforgetti records two tracks: what you hear (the others) and your microphone (you).",
      "Schritt 1: Während eines Calls nimmt Noforgetti zwei Spuren auf: was du hörst (die anderen) und dein Mikrofon (du).")}>

      <Group title={T("When a call starts", "Wenn ein Call beginnt")}>
        <ChoiceList label={T("When a call starts", "Wenn ein Call beginnt")} value={r.startMode} options={startModes()}
          onChange={(v) => setSetting("recording.startMode", v)} />
      </Group>

      <Group title={T("Meeting apps", "Meeting-Apps")}>
        {r.apps.filter((app) => !app.phone).map(appRow)}
      </Group>

      <Group title={T("Phone and chat apps", "Telefonie- und Chat-Apps")} footer={r.detectedApps}>
        {r.apps.filter((app) => app.phone).map(appRow)}
      </Group>

      <Group>
        <Row title={T("Remembered meetings", "Gemerkte Termine")}
          description={remembered === 0
            ? T("None yet. Tick \"Don't ask again\" on the card to remember a recurring meeting.",
                "Noch keine. Hake auf der Karte „nicht mehr fragen“ an, um einen wiederkehrenden Termin zu merken.")
            : T(`Always record: ${r.rememberedAlways} · Never record: ${r.rememberedNever}`,
                `Immer aufnehmen: ${r.rememberedAlways} · Nie aufnehmen: ${r.rememberedNever}`)}
          control={<Button disabled={remembered === 0} onClick={() => setResetting(true)}>{T("Reset", "Zurücksetzen")}</Button>} />
        <Row title={T("Recording indicator", "Aufnahme-Anzeige")}
          description={T("A small pill in the corner with the time, stop and discard while recording.",
            "Eine kleine Pille in der Ecke mit Zeit, Stopp und Verwerfen, solange aufgenommen wird.")}
          control={(id) => <Toggle checked={r.indicator} labelledBy={id} onChange={(v) => setSetting("recording.indicator", v)} />} />
      </Group>

      <Group title={T("Devices", "Geräte")}>
        <Row title={T("Speakers / headset", "Lautsprecher / Headset")} description={T("Where you hear the other participants.", "Hier hörst du die anderen Teilnehmer.")}
          control={(id) => <Select value={r.playbackDevice} options={r.playbackDevices} labelledBy={id}
            onChange={(v) => setSetting("recording.playbackDevice", v)} />} />
        <Row title={T("Microphone", "Mikrofon")} description={T("Your voice.", "Deine Stimme.")}
          control={(id) => <Select value={r.microphone} options={r.microphones} labelledBy={id}
            onChange={(v) => setSetting("recording.microphone", v)} />} />
      </Group>

      <Group title={T("Recordings", "Aufnahmen")}>
        <Row title={T("Ignore short recordings", "Kurze Aufnahmen ignorieren")}
          description={T("Shorter recordings are discarded, e.g. test calls.", "Kürzere Aufnahmen werden verworfen, z. B. Testanrufe.")}
          control={(id) => <NumberField value={r.minimumSeconds} min={0} max={3600} unit={T("sec", "Sek.")} labelledBy={id}
            onCommit={(v) => setSetting("recording.minimumSeconds", v)} />} />
        <Row title={T("Keep recordings", "Aufnahmen aufbewahren")}
          description={r.audioUsage || T("The audio, as .m4a next to the notes (about 45 MB per hour) so you can listen again. The notes themselves always stay.",
            "Das Audio, als .m4a neben den Notizen (ca. 45 MB pro Stunde), zum Nachhören. Die Notizen selbst bleiben immer.")}
          control={(id) => <Select value={r.retention} options={r.retentions} labelledBy={id} onChange={(v) => setSetting("recording.retention", v)} />} />
        <Row title={T("Recordings folder", "Aufnahme-Ordner")}
          description={T("Kept audio and recordings that are still being processed.", "Behaltenes Audio und Aufnahmen, die gerade verarbeitet werden.")}
          control={<Button icon="folder" onClick={() => run("openFolder", { which: "recordings" })}>{T("Open", "Öffnen")}</Button>} />
      </Group>

      {resetting && (
        <Confirm title={T("Forget remembered meetings?", "Gemerkte Termine vergessen?")} action={T("Reset", "Zurücksetzen")} destructive
          onClose={() => setResetting(false)} onConfirm={() => run("resetRememberedMeetings")}>
          <p>{T("Noforgetti asks again for every meeting.", "Noforgetti fragt dann wieder bei jedem Termin.")}</p>
        </Confirm>
      )}
    </Page>
  );
}
