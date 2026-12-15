// The feedback sheet. A problem or praise goes straight to the project, with the facts shown here and
// nothing else; an idea opens GitHub Discussions, where everyone can see it and vote. Opened from the
// sidebar, the About page and the tray menu ("feedback" message from the host).
import { useEffect, useState } from "preact/hooks";
import { run, T, toast } from "./store.js";
import { Button, Segmented, Sheet, Toggle } from "./ui.jsx";
import { Icon } from "./icons.jsx";

export function FeedbackSheet({ onClose }) {
  const [kind, setKind] = useState("problem");
  const [message, setMessage] = useState("");
  const [email, setEmail] = useState("");
  const [includeLog, setIncludeLog] = useState(false);
  const [info, setInfo] = useState(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    run("feedbackPrepare").then((r) => r.ok && setInfo(r.data));
  }, []);

  const idea = kind === "idea";
  const direct = info?.direct;
  const ready = message.trim().length > 0 && !busy;

  async function send() {
    setBusy(true);
    if (idea) {
      await run("feedbackIdea", { title: message });
      setBusy(false);
      onClose();
      return;
    }
    const r = await run("feedbackSend", { kind, message, email, includeLog });
    setBusy(false);
    if (!r.ok) return; // run() has shown the message; the text stays for another try
    toast(r.data?.opened
      ? T("The bug form opened in your browser, already filled in.", "Das Fehlerformular ist im Browser offen, schon ausgefüllt.")
      : T("Thank you! Your feedback has arrived.", "Danke! Dein Feedback ist angekommen."));
    onClose();
  }

  const action = idea ? T("Continue on GitHub", "Weiter auf GitHub")
    : busy ? T("Sending…", "Wird gesendet …")
    : direct === false ? T("Continue on GitHub", "Weiter auf GitHub")
    : T("Send", "Senden");

  return (
    <Sheet wide title={T("Send feedback", "Feedback senden")} onClose={onClose} actions={<>
      <Button onClick={onClose}>{T("Cancel", "Abbrechen")}</Button>
      <Button kind="primary" icon={idea || direct === false ? "external" : undefined} disabled={!ready} onClick={send}>{action}</Button>
    </>}>
      <div class="feedback">
        <Segmented label={T("Kind of feedback", "Art des Feedbacks")} value={kind} onChange={setKind} options={[
          { value: "problem", label: T("Something's wrong", "Etwas klemmt") },
          { value: "idea", label: T("An idea", "Eine Idee") },
          { value: "praise", label: T("Praise", "Lob") },
        ]} />

        {idea ? (
          <>
            <label class="fb-label" for="fb-message">{T("Your idea in one sentence", "Deine Idee in einem Satz")}</label>
            <input id="fb-message" class="field" value={message} maxLength={200} autoFocus
              placeholder={T("For example: also record Slack huddles", "Zum Beispiel: auch Slack-Huddles aufnehmen")}
              onInput={(e) => setMessage(e.currentTarget.value)} onKeyDown={(e) => e.key === "Enter" && ready && send()} />
            <p class="fb-note">
              <Icon name="info" size={14} />
              <span>{T("Ideas are collected in public on GitHub, so everyone can add details and vote. Yours opens there with this title; posting and voting need a free GitHub account.",
                "Ideen sammeln wir öffentlich auf GitHub, damit alle ergänzen und abstimmen können. Deine öffnet sich dort mit diesem Titel; Posten und Abstimmen brauchen ein kostenloses GitHub-Konto.")}</span>
            </p>
            {info?.ideas && (
              <Button kind="plain" class="link" icon="external" onClick={() => run("openUrl", { url: info.ideas })}>
                {T("See all ideas and vote", "Alle Ideen ansehen und abstimmen")}
              </Button>
            )}
          </>
        ) : (
          <>
            <label class="fb-label" for="fb-message">{kind === "praise" ? T("What do you like?", "Was gefällt dir?") : T("What happened?", "Was ist passiert?")}</label>
            <textarea id="fb-message" class="field fb-text" value={message} rows={5} maxLength={4000} autoFocus
              placeholder={kind === "praise"
                ? T("Tell us what works well for you.", "Erzähl uns, was für dich gut funktioniert.")
                : T("What did you do, what did you expect, and what happened instead?", "Was hast du gemacht, was hast du erwartet, und was ist stattdessen passiert?")}
              onInput={(e) => setMessage(e.currentTarget.value)} />

            {direct !== false && (
              <>
                <label class="fb-label" for="fb-email">{T("Email for a reply (optional)", "E-Mail für eine Antwort (freiwillig)")}</label>
                <input id="fb-email" class="field" type="email" value={email} placeholder={T("name@example.com", "name@beispiel.de")}
                  onInput={(e) => setEmail(e.currentTarget.value)} />
              </>
            )}

            {kind === "problem" && direct !== false && (
              <div class="fb-toggle">
                <div>
                  <span id="fb-log">{T("Attach the last 300 lines of the log", "Die letzten 300 Zeilen des Protokolls anhängen")}</span>
                  <span class="row-desc">{T("Helps to find the cause. Can contain meeting titles.", "Hilft, die Ursache zu finden. Kann Meeting-Titel enthalten.")}</span>
                </div>
                <Toggle checked={includeLog} labelledBy="fb-log" onChange={setIncludeLog} />
              </div>
            )}

            {info && (
              <div class="fb-facts">
                <span class="fb-facts-head">{T("Sent along automatically", "Geht automatisch mit")}</span>
                <ul>{info.facts.map((f) => <li><span>{f.label}</span>{f.value}</li>)}</ul>
                <p>{direct
                  ? T("Goes straight to us through Sentry. No name, no recordings, no transcripts.", "Geht über Sentry direkt an uns. Kein Name, keine Aufnahmen, keine Transkripte.")
                  : T("Opens the bug form on GitHub, already filled in. Posting needs a free GitHub account.", "Öffnet das Fehlerformular auf GitHub, schon ausgefüllt. Zum Absenden brauchst du ein kostenloses GitHub-Konto.")}</p>
              </div>
            )}
          </>
        )}
      </div>
    </Sheet>
  );
}
