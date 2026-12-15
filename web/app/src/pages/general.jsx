// General (folder, language, startup), Privacy and About.
import { S, T, setSetting, run, platform, store } from "../store.js";
import { Icon, Mark } from "../icons.jsx";
import { Page, Group, Row, Toggle, Select, TextField, Button, Callout, Segmented } from "../ui.jsx";

/** Where the app waits: the notification area on Windows, the menu bar on a Mac. */
export const trayPlace = () => (platform() === "macos" ? T("in the menu bar", "in der Menüleiste") : T("in the system tray", "im Infobereich"));

export function General() {
  const { general: g, app } = S();
  const os = { windows: "Windows", macos: "macOS" }[platform()] ?? T("System", "System");
  return (
    <Page title={T("General", "Allgemein")}>
      <Group title={T("Where transcripts go", "Speicherort")}>
        <Row title={T("Transcript folder", "Transkript-Ordner")} description={<span class="path">{g.transcriptFolder}</span>}
          control={<Button onClick={() => run("pickTranscriptFolder")}>{T("Change…", "Ändern…")}</Button>} />
      </Group>

      <Group title={T("Language and appearance", "Sprache und Darstellung")}>
        <Row title={T("App language", "Sprache der App")}
          description={T("Menus, windows and new notes. Takes effect after a restart.", "Menüs, Fenster und neue Notizen. Gilt nach einem Neustart.")}
          control={(id) => <span class="buttons">
            {app.restartNeeded && <Button kind="primary" onClick={() => run("restartApp")}>{T("Restart now", "Jetzt neu starten")}</Button>}
            <Select value={g.uiLanguage} labelledBy={id} onChange={(v) => setSetting("general.uiLanguage", v)} options={[
              { value: "auto", label: T(`Automatic (${os})`, `Automatisch (${os})`) },
              { value: "de", label: "Deutsch" },
              { value: "en", label: "English" },
            ]} />
          </span>} />
        <Row title={T("Appearance", "Erscheinungsbild")}
          description={T("System follows Windows, also when it switches.", "System folgt Windows, auch wenn es umschaltet.")}
          control={(id) => <Segmented label={T("Appearance", "Erscheinungsbild")} value={g.appearance ?? "System"}
            onChange={(v) => setSetting("general.appearance", v)} options={[
              { value: "System", label: T("System", "System") },
              { value: "Light", label: T("Light", "Hell") },
              { value: "Dark", label: T("Dark", "Dunkel") },
            ]} />} />
      </Group>

      <Group title={T("Startup and notifications", "Start und Hinweise")}>
        <Row title={platform() === "windows" ? T("Start with Windows", "Mit Windows starten") : T("Start at login", "Beim Anmelden starten")}
          description={T(`Noforgetti waits quietly ${trayPlace()} for calls.`, `Noforgetti wartet unauffällig ${trayPlace()} auf Calls.`)}
          control={(id) => <Toggle checked={g.autostart} labelledBy={id} onChange={(v) => setSetting("general.autostart", v)} />} />
        <Row title={T("Notifications", "Benachrichtigungen")}
          description={T("Short notes when recording starts, a transcript is ready or something goes wrong.", "Kurze Hinweise bei Aufnahmestart, fertigem Transkript oder Problemen.")}
          control={(id) => <Toggle checked={g.notifications} labelledBy={id} onChange={(v) => setSetting("general.notifications", v)} />} />
      </Group>
    </Page>
  );
}

export function Privacy() {
  const p = S().privacy;
  return (
    <Page title={T("Privacy", "Datenschutz")} intro={T("Recording and transcription happen on this PC.", "Aufnahme und Transkription laufen auf diesem PC.")}>
      <Callout tone="warning">{T(
        "Only record calls when everyone on them agrees. In Germany recording without consent is a criminal offence (§ 201 StGB), and GDPR applies to customer calls.",
        "Nimm Gespräche nur mit Einverständnis aller Teilnehmer auf. Ohne Einwilligung ist das in Deutschland strafbar (§ 201 StGB), bei Kundengesprächen gilt zusätzlich die DSGVO.")}</Callout>

      <Group>
        <Row title={T("Remind me when recording starts", "Beim Aufnahmestart erinnern")}
          description={T("A notification reminds you to tell the other participants.", "Ein Hinweis erinnert dich daran, die anderen Teilnehmer zu informieren.")}
          control={(id) => <Toggle checked={p.consentReminder} labelledBy={id} onChange={(v) => setSetting("privacy.consentReminder", v)} />} />
      </Group>

      <Group title={T("Notice for the meeting chat", "Hinweistext für den Meeting-Chat")}
        footer={T("Copied by the tray menu item \"Copy consent notice\".", "Wird über „Hinweis für Teilnehmer kopieren“ im Symbolmenü kopiert.")}>
        <div class="row stacked">
          <TextField multiline class="notice" value={p.consentNotice} spellcheck label={T("Notice for the meeting chat", "Hinweistext für den Meeting-Chat")}
            onCommit={(v) => v.trim() && setSetting("privacy.consentNotice", v)} />
          <Button icon="copy" onClick={() => run("copyConsentNotice")}>{T("Copy", "Kopieren")}</Button>
        </div>
      </Group>

      <Group title={T("What goes online", "Was ins Internet geht")}>
        <div class="row"><p class="row-desc prose">{T(
          "Recordings, transcripts and settings stay on this PC. Online are only: the speech model download, a daily update check on GitHub, and, if you choose ChatGPT or an API key for summaries, the transcript sent to that provider (OpenAI, Anthropic, Google, OpenRouter and so on).",
          "Aufnahmen, Transkripte und Einstellungen bleiben auf diesem PC. Online gehen nur: der Download des Sprachmodells, die tägliche Update-Prüfung bei GitHub und, wenn du ChatGPT oder einen API-Schlüssel für Zusammenfassungen wählst, das Transkript an diesen Anbieter (OpenAI, Anthropic, Google, OpenRouter usw.).")}</p></div>
      </Group>
    </Page>
  );
}

// The website's support block, not the payment provider itself: that can change without an app update.
export const SUPPORT_URL = "https://noforgetti.com/donate";

export function About() {
  const { app } = S();
  const update = app.update ?? {};
  const open = (url) => run("openUrl", { url });
  return (
    <Page title={T("About", "Info")}>
      <div class="about-hero">
        <Mark size={64} />
        <div>
          <h2>Noforgetti</h2>
          <p class="row-desc">{T(`Version ${app.version}`, `Version ${app.version}`)}</p>
          <p class="prose">{T("Every call, written down on your own PC. Free and open source, for everyone.",
            "Jeder Anruf, aufgeschrieben auf deinem eigenen PC. Kostenlos und Open Source, für alle.")}</p>
          <Button kind="plain" icon="external" class="link" onClick={() => open(app.websiteUrl)}>{T("Website", "Website")}</Button>
        </div>
      </div>

      <section class="support-card" aria-labelledby="support-title">
        <span class="support-badge" aria-hidden="true"><Icon name="heartFill" size={20} /></span>
        <div class="support-text">
          <h3 id="support-title">{T("Made for everyone. Free for good.", "Für alle gemacht. Kostenlos, für immer.")}</h3>
          <p>{T("No ads, no account, no data deals, no investor behind it. If Noforgetti saves you time and nerves, help it keep growing, for everyone who uses it.",
            "Keine Werbung, kein Konto, kein Datenhandel, kein Investor dahinter. Wenn dir Noforgetti Zeit und Nerven spart, hilf mit, dass es weiter wächst, für alle, die es nutzen.")}</p>
        </div>
        <Button kind="primary" icon="heart" onClick={() => open(SUPPORT_URL)}>{T("Support", "Unterstützen")}</Button>
      </section>

      <Group>
        <Row title={T("Updates", "Updates")} description={<span role="status">{update.text}</span>}
          control={update.status === "available"
            ? <Button kind="primary" onClick={() => run("installUpdate")}>{T("Install", "Installieren")}</Button>
            : <Button disabled={update.status === "checking"} onClick={() => run("checkForUpdates")}>
                {update.status === "checking" ? T("Checking…", "Prüfe …") : T("Check now", "Jetzt prüfen")}</Button>} />
        {typeof update.auto === "boolean" && (
          <Row title={T("Check for updates automatically", "Automatisch nach Updates suchen")}
            description={T("Once a day on GitHub. No personal data is sent.", "Einmal täglich auf GitHub. Es werden keine persönlichen Daten gesendet.")}
            control={(id) => <Toggle checked={update.auto} labelledBy={id} onChange={(v) => setSetting("app.update.auto", v)} />} />
        )}
      </Group>

      <Group title={T("Feedback", "Feedback")}>
        <Row title={T("Something wrong, or something you like?", "Etwas klemmt, oder etwas gefällt dir?")}
          description={T("Tell us in a few words. Version and system go along automatically.", "Sag es uns in ein paar Worten. Version und System gehen automatisch mit.")}
          control={<Button icon="feedback" onClick={() => store.set({ feedback: true })}>{T("Send feedback", "Feedback senden")}</Button>} />
        <Row title={T("Ideas and voting", "Ideen und Abstimmung")}
          description={T("Suggest what Noforgetti should learn next, and vote on other people's ideas.", "Schlag vor, was Noforgetti als Nächstes lernen soll, und stimm über Ideen anderer ab.")}
          control={<Button icon="external" onClick={() => run("openUrl", { url: "https://github.com/noforgetti/noforgetti/discussions/categories/ideas" })}>{T("Open ideas", "Ideen öffnen")}</Button>} />
      </Group>

      <Group>
        <Row title={T("Project website", "Projektseite")} description={T("Instructions, updates and bug reports on GitHub.", "Anleitung, Updates und Fehlermeldungen auf GitHub.")}
          control={<Button icon="external" onClick={() => open(app.projectUrl)}>GitHub</Button>} />
        <Row title={T("Log", "Protokoll")} description={T("Helps when something does not work.", "Hilft, wenn etwas nicht funktioniert.")}
          control={<Button onClick={() => run("openFolder", { which: "log" })}>{T("Open", "Öffnen")}</Button>} />
        <Row title={T("Settings file", "Einstellungsdatei")} description={T("For advanced options that are not shown here.", "Für erweiterte Optionen, die hier nicht auftauchen.")}
          control={<Button onClick={() => run("openFolder", { which: "settings" })}>{T("Open", "Öffnen")}</Button>} />
      </Group>

      <Group title={T("Thanks", "Danke")}>
        <div class="row"><p class="row-desc prose">{T(
          "Based on teams-meeting-scribe by Ed Andersen. Speech recognition by NVIDIA Parakeet, Cohere Transcribe, NVIDIA Canary, SenseVoice (Tongyi Lab, Alibaba Group, FunASR Model License), Meta Omnilingual ASR (all via sherpa-onnx) and OpenAI Whisper (Whisper.net), audio by NAudio. The window's design borrows ideas from Handy by CJ Pais.",
          "Basiert auf teams-meeting-scribe von Ed Andersen. Spracherkennung mit NVIDIA Parakeet, Cohere Transcribe, NVIDIA Canary, SenseVoice (Tongyi Lab, Alibaba Group, FunASR Model License), Meta Omnilingual ASR (alle über sherpa-onnx) und OpenAI Whisper (Whisper.net), Audio mit NAudio. Das Fenster übernimmt Ideen aus Handy von CJ Pais.")}</p></div>
      </Group>
    </Page>
  );
}
