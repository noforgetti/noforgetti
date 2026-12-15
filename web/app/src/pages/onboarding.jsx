// First start: three short steps instead of every setting at once.
import { useState } from "preact/hooks";
import { bridge } from "../bridge.js";
import { S, T, store, setSetting, run, platform } from "../store.js";
import { Mark, Icon } from "../icons.jsx";
import { Button, ChoiceList, ProgressBar, Callout } from "../ui.jsx";
import { startModes } from "./recording.jsx";
import { downloading } from "./speech.jsx";

export function Onboarding() {
  const [step, setStep] = useState(0);
  const host = S();
  const titles = [
    T("Where should your notes go?", "Wo sollen deine Notizen liegen?"),
    T("What should happen when a call starts?", "Was soll passieren, wenn ein Call beginnt?"),
    T("All set", "Fertig"),
  ];

  async function finish() {
    // Hosts without "finishOnboarding" still end first start for this window.
    await bridge.action("finishOnboarding");
    store.set({ onboarded: true, page: "history" });
  }

  return (
    <div class="onboarding">
      <div class="onboarding-card" key={step}>
        <div class="steps" aria-label={T(`Step ${step + 1} of 3`, `Schritt ${step + 1} von 3`)} role="img">
          {[0, 1, 2].map((i) => <i class={i === step ? "on" : i < step ? "done" : ""} />)}
        </div>
        {step === 0 && <Mark size={56} />}
        <h1>{titles[step]}</h1>

        {step === 0 && <>
          <p class="lead">{T("Noforgetti writes every meeting as a note into this folder. You can change it later under General.",
            "Noforgetti schreibt jedes Meeting als Notiz in diesen Ordner. Du kannst ihn später unter Allgemein ändern.")}</p>
          <div class="folder-card">
            <Icon name="folder" size={20} />
            <span class="path">{host.general.transcriptFolder}</span>
            <Button onClick={() => run("pickTranscriptFolder")}>{T("Change…", "Ändern…")}</Button>
          </div>
        </>}

        {step === 1 && <>
          <div class="group-body">
            <ChoiceList label={titles[1]} value={host.recording.startMode} options={startModes()}
              onChange={(v) => setSetting("recording.startMode", v)} />
          </div>
          <p class="hint">{host.recording.detectedApps}</p>
        </>}

        {step === 2 && <Done host={host} />}

        <div class="onboarding-actions">
          {step > 0 && <Button kind="plain" onClick={() => setStep(step - 1)}>{T("Back", "Zurück")}</Button>}
          {step < 2
            ? <Button kind="primary" onClick={() => setStep(step + 1)} autoFocus>{T("Continue", "Weiter")}</Button>
            : <Button kind="primary" onClick={finish}>{T("Get started", "Los geht's")}</Button>}
        </div>
      </div>
    </div>
  );
}

function Done({ host }) {
  const download = downloading(host.speech);
  const model = host.speech.models.find((m) => m.engine === host.speech.engine);
  const os = platform();
  return <>
    <p class="lead">{T("Noforgetti now waits in the background and speaks up when a call starts.",
      "Noforgetti wartet jetzt im Hintergrund und meldet sich, wenn ein Call beginnt.")}</p>

    <div class="download-card" role="status">
      {download ? <>
        <div class="download-line">
          <span>{T(`Downloading the speech model${model ? ` (${model.name}, ${model.size})` : ""}`,
            `Das Sprachmodell wird geladen${model ? ` (${model.name}, ${model.size})` : ""}`)}</span>
          <span class="num">{download.percent} %</span>
        </div>
        <ProgressBar value={download.percent} label={T("Speech model", "Sprachmodell")} />
        <p class="hint">{T("Calls can be transcribed as soon as it is done. You can close this window meanwhile.",
          "Calls können transkribiert werden, sobald es fertig ist. Du kannst das Fenster solange schließen.")}</p>
      </> : (
        <div class="download-line ok"><Icon name="check" size={16} />
          <span>{model?.installed === false
            ? T("The speech model is downloaded with the first call.", "Das Sprachmodell wird beim ersten Call geladen.")
            : T("The speech model is ready.", "Das Sprachmodell ist bereit.")}</span>
        </div>
      )}
    </div>

    {os === "windows" ? (
      <Callout>
        <strong>{T("Keep Noforgetti in sight", "Behalte Noforgetti im Blick")}</strong><br />
        {T("Windows hides new icons behind the arrow ^ next to the clock. Click the arrow and drag the Noforgetti icon down into the taskbar; then you always see when a call is recorded.",
          "Windows versteckt neue Symbole hinter dem Pfeil ^ neben der Uhr. Klicke auf den Pfeil und ziehe das Noforgetti-Symbol nach unten in die Taskleiste. Dann siehst du immer, ob aufgenommen wird.")}
        <TrayPicture />
      </Callout>
    ) : (
      <Callout>{os === "macos"
        ? T("Noforgetti sits in the menu bar at the top right. Click its icon to open this window again.", "Noforgetti sitzt oben rechts in der Menüleiste. Ein Klick auf das Symbol öffnet dieses Fenster wieder.")
        : T("Noforgetti sits in the panel's status area. Click its icon to open this window again.", "Noforgetti sitzt im Statusbereich deiner Leiste. Ein Klick auf das Symbol öffnet dieses Fenster wieder.")}</Callout>
    )}
  </>;
}

/** The Windows notification area: the overflow flyout above the ^ arrow, the icon dragged into the taskbar. */
const TrayPicture = () => (
  <svg class="tray-picture" viewBox="0 0 300 132" role="img" aria-label={T("The icon moves from the overflow area into the taskbar.", "Das Symbol wandert aus dem Überlauf in die Taskleiste.")}>
    <rect x="96" y="6" width="104" height="58" rx="8" class="flyout" />
    <rect x="110" y="20" width="14" height="14" rx="3" class="ghost" />
    <rect x="134" y="20" width="14" height="14" rx="3" class="ghost" />
    <rect x="158" y="20" width="14" height="14" rx="3" class="ghost" />
    <rect x="110" y="42" width="14" height="14" rx="3" class="ghost" />
    <g transform="translate(134 40) scale(0.035)">
      <rect x="149" y="194" width="38" height="124" rx="19" class="tray-bar" /><rect x="207" y="148" width="38" height="216" rx="19" class="tray-bar" />
      <rect x="267" y="118" width="38" height="276" rx="19" class="tray-bar" /><rect x="325" y="194" width="38" height="124" rx="19" class="tray-bar" />
    </g>
    <path d="M152 62 C 160 84, 190 92, 206 104" class="arrow" />
    <path d="M198 106 L207 105 L203 97" class="arrow" />
    <rect x="4" y="96" width="292" height="32" rx="6" class="taskbar" />
    <path d="M142 116 l6 -6 l6 6" class="chevron" />
    <g transform="translate(206 103) scale(0.035)">
      <rect x="149" y="194" width="38" height="124" rx="19" class="tray-bar" /><rect x="207" y="148" width="38" height="216" rx="19" class="tray-bar" />
      <rect x="267" y="118" width="38" height="276" rx="19" class="tray-bar" /><rect x="325" y="194" width="38" height="124" rx="19" class="tray-bar" />
    </g>
    <text x="238" y="117" class="clock">09:41</text>
  </svg>
);
