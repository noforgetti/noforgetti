// Step 3, optional: a summary at the top of the note, made on this PC (Ollama), with the user's
// ChatGPT plan or with an API key (Claude, OpenAI, Gemini, OpenRouter and the like). Wording of the ChatGPT parts follows OpenAI's sign-in guidelines.
import { useState } from "preact/hooks";
import { bridge } from "../bridge.js";
import { S, T, setSetting, run } from "../store.js";
import { Page, Group, Row, Toggle, Select, TextField, Button, ChoiceList, Sheet } from "../ui.jsx";

const USAGE_URL = "https://chatgpt.com/settings/usage";

export function Summary() {
  const su = S().summary;
  const gpt = su.chatgpt;
  const api = su.api; // null unless an API-key provider is chosen
  const choice = api ? "Api" : su.provider;
  const [consent, setConsent] = useState(false);
  const [welcome, setWelcome] = useState(false);
  const [accountNote, setAccountNote] = useState("");
  const [keySaved, setKeySaved] = useState(false);
  const [test, setTest] = useState(null); // { busy } | { ok, message }

  const needsConsent = () => !S().summary.chatgpt.backgroundConsent;

  function setAuto(on) {
    if (on && su.provider === "ChatGPT" && needsConsent()) return setConsent(true);
    setSetting("summary.auto", on);
  }

  function setProvider(provider) {
    // The host switches automatic summaries off until the consent is given.
    const ask = provider === "ChatGPT" && su.auto && needsConsent();
    setSetting("summary.provider", provider);
    if (ask) setConsent(true);
    setTest(null);
  }

  async function signIn() {
    setAccountNote(T("Finish signing in in your browser…", "Schließe die Anmeldung in deinem Browser ab …"));
    const result = await bridge.action("chatgptSignIn", {}, (p) => setAccountNote(p.text));
    setAccountNote(result.ok ? "" : result.message || "");
    if (result.ok && result.data?.welcome) setWelcome(true);
  }

  async function signOut() {
    const result = await run("chatgptSignOut");
    setAccountNote(result.ok && result.data?.confirmed === false
      ? T("Signed out on this PC, but OpenAI could not confirm it (offline?). To be sure, disconnect Noforgetti in your ChatGPT settings.",
          "Auf diesem PC abgemeldet, aber OpenAI hat es nicht bestätigt (offline?). Trenne Noforgetti zur Sicherheit in deinen ChatGPT-Einstellungen.")
      : "");
  }

  async function saveKey(key) {
    if (!key.trim()) return;
    const result = await run("setApiKey", { key: key.trim() });
    if (result.ok) {
      setKeySaved(true);
      setTimeout(() => setKeySaved(false), 2000);
    }
  }

  async function testConnection() {
    setTest({ busy: true });
    const result = await bridge.action("testSummaryConnection");
    setTest({ ok: result.ok, message: result.message || (result.ok ? T("Works. Summaries are ready to go.", "Funktioniert. Zusammenfassungen sind startklar.") : "") });
  }

  // Most people have a ChatGPT plan; an API key next; fully local last (needs Ollama installed).
  const providers = [
    { value: "ChatGPT", title: "ChatGPT", badge: T("Your plan", "Dein Abo"), description: T(
      "Uses your ChatGPT plan (Go, Plus, Pro or Business) instead of an API key; no extra cost. The transcript is sent to OpenAI, so only use it when everyone in the meeting is fine with that.",
      "Nutzt dein ChatGPT-Abo (Go, Plus, Pro oder Business) statt eines API-Schlüssels, ohne Zusatzkosten. Das Transkript wird dafür an OpenAI gesendet, also nur nutzen, wenn alle im Meeting einverstanden sind.") },
    { value: "Api", title: T("With an API key", "Mit API-Schlüssel"), badge: T("Pay per use", "Nach Nutzung"), description: T(
      "Claude, OpenAI, Google Gemini, Mistral, OpenRouter and more, or an own server. You pay the provider per use. The transcript is sent to the provider you choose.",
      "Claude, OpenAI, Google Gemini, Mistral, OpenRouter und weitere, oder ein eigener Server. Du zahlst beim Anbieter nach Nutzung. Das Transkript wird an den gewählten Anbieter gesendet.") },
    { value: "Ollama", title: T("Local with Ollama", "Lokal mit Ollama"), badge: T("Private", "Privat"), description: T(
      "Nothing leaves this PC as long as Ollama runs here. Needs Ollama (ollama.com) and a model such as qwen2.5:7b; larger models summarise better but need a strong PC.",
      "Nichts verlässt den PC, solange Ollama hier läuft. Braucht Ollama (ollama.com) und ein Modell wie qwen2.5:7b; größere Modelle fassen besser zusammen, brauchen aber einen starken PC.") },
  ];

  const signedIn = !!gpt.signedInAs;
  const accountText = accountNote || (gpt.signingIn
    ? T("Finish signing in in your browser…", "Schließe die Anmeldung in deinem Browser ab …")
    : signedIn
      ? T("Using ChatGPT plan. Usage counts towards your plan's limits.", "Nutzt dein ChatGPT-Abo. Die Nutzung zählt zu den Limits deines Abos.")
      : T("Complete summaries with the usage included in your ChatGPT plan. You sign in on chatgpt.com; Noforgetti never sees your password.",
          "Zusammenfassungen laufen über die Nutzung, die in deinem ChatGPT-Abo enthalten ist. Du meldest dich auf chatgpt.com an; Noforgetti sieht dein Passwort nie."));

  return (
    <Page title={T("Summary", "Zusammenfassung")} intro={T(
      "Step 3, optional: a short summary with decisions, action items and open questions at the top of the note. You choose where it is made: with your ChatGPT plan, with an API key or on this PC.",
      "Schritt 3, optional: eine kurze Zusammenfassung mit Entscheidungen, Aufgaben und offenen Fragen oben in der Notiz. Du wählst, wo sie entsteht: mit deinem ChatGPT-Abo, mit einem API-Schlüssel oder auf diesem PC.")}>

      <Group>
        <Row title={T("Summarise every meeting automatically", "Jedes Meeting automatisch zusammenfassen")}
          description={T("Otherwise use \"Summarise\" in the history.", "Sonst über „Zusammenfassen“ im Verlauf.")}
          control={(id) => <Toggle checked={su.auto} labelledBy={id} onChange={setAuto} />} />
        <Row title={T("Open the summary when it is ready", "Fertige Zusammenfassung automatisch öffnen")}
          description={T("Shows the note as soon as its summary is written.", "Zeigt die Notiz, sobald ihre Zusammenfassung fertig ist.")}
          control={(id) => <Toggle checked={su.openWhenDone} labelledBy={id} onChange={(v) => setSetting("summary.openWhenDone", v)} />} />
      </Group>

      <Group title={T("Where summaries are made", "Wo zusammengefasst wird")}>
        <ChoiceList label={T("Where summaries are made", "Wo zusammengefasst wird")} value={choice} options={providers}
          selectOnFocus={false} onChange={(v) => v !== choice && setProvider(v === "Api" ? "Claude" : v)} />
      </Group>

      {su.provider === "Ollama" && (
        <Group title="Ollama">
          <Row title={T("Address", "Adresse")} description={T("Where Ollama runs; usually this PC.", "Wo Ollama läuft, meist auf diesem PC.")}
            control={(id) => <TextField value={su.ollamaEndpoint} labelledBy={id} placeholder="http://localhost:11434" onCommit={(v) => setSetting("summary.ollamaEndpoint", v)} />} />
          <Row title={T("Model", "Modell")} description={T("Download it once with: ollama pull <model>", "Einmalig laden mit: ollama pull <Modell>")}
            control={(id) => <TextField value={su.ollamaModel} labelledBy={id} placeholder="qwen2.5:7b" onCommit={(v) => setSetting("summary.ollamaModel", v)} />} />
        </Group>
      )}

      {su.provider === "ChatGPT" && (
        <Group title={T("Use your ChatGPT plan", "Dein ChatGPT-Abo nutzen")}>
          <Row wide title={signedIn ? T(`Signed in as ${gpt.signedInAs}`, `Angemeldet als ${gpt.signedInAs}`) : T("Not signed in", "Nicht angemeldet")}
            titleTitle={gpt.signedInAs || undefined} description={<span role="status">{accountText}</span>}
            control={<span class="buttons">
              {signedIn && <Button icon="external" onClick={() => run("openUrl", { url: USAGE_URL })}>{T("Manage usage", "Nutzung verwalten")}</Button>}
              {gpt.signingIn
                ? <Button onClick={() => run("chatgptCancelSignIn")}>{T("Cancel", "Abbrechen")}</Button>
                : signedIn
                  ? <Button onClick={signOut}>{T("Sign out", "Abmelden")}</Button>
                  : <Button kind="primary" onClick={signIn}>{T("Continue with ChatGPT", "Weiter mit ChatGPT")}</Button>}
            </span>} />
          <Row title={T("Model", "Modell")} disabled={!signedIn}
            description={T("The models your plan offers. Automatic takes the first one.", "Die Modelle, die dein Abo anbietet. Automatisch nimmt das erste.")}
            control={(id) => <Select value={gpt.model} options={gpt.models} labelledBy={id} disabled={!signedIn} onChange={(v) => setSetting("summary.chatgpt.model", v)} />} />
        </Group>
      )}

      {api && (
        <Group title={T("API key", "API-Schlüssel")}>
          <Row title={T("Provider", "Anbieter")}
            control={(id) => <Select value={su.provider} options={api.providers} labelledBy={id} onChange={setProvider} />} />
          {api.custom && (
            <Row title={T("Address", "Adresse")} description={T("LM Studio, vLLM or any server that speaks the OpenAI API.", "LM Studio, vLLM oder ein anderer Server mit OpenAI-Schnittstelle.")}
              control={(id) => <TextField value={api.endpoint} labelledBy={id} placeholder="http://localhost:1234/v1" onCommit={(v) => setSetting("summary.customEndpoint", v)} />} />
          )}
          <Row title={T("API key", "API-Schlüssel")}
            description={keySaved ? T("Saved.", "Gespeichert.") : api.keyStored
              ? T("Stored encrypted for your user account only.", "Verschlüsselt nur für dein Benutzerkonto gespeichert.")
              : su.provider === "Claude"
                ? T("Leave empty to use ANTHROPIC_API_KEY or an \"ant auth login\" sign-in.", "Leer lassen, um ANTHROPIC_API_KEY oder eine Anmeldung per „ant auth login“ zu nutzen.")
                : api.custom ? T("Only if your server asks for one.", "Nur, wenn dein Server einen verlangt.")
                : T(`Create one in your ${api.name} account.`, `Erstellst du in deinem Konto bei ${api.name}.`)}
            control={(id) => <span class="buttons">
              {api.keyStored
                ? <Button onClick={() => run("setApiKey", { key: "" })}>{T("Remove", "Entfernen")}</Button>
                : api.keyUrl && <Button icon="external" onClick={() => run("openUrl", { url: api.keyUrl })}>{T("Get key", "Schlüssel holen")}</Button>}
              <KeyField key={su.provider} labelledBy={id} stored={api.keyStored} hint={api.keyHint} onSave={saveKey} />
            </span>} />
          <Row title={T("Model", "Modell")}
            description={api.loadingModels ? T("Loading the models…", "Modelle werden geladen …")
              : api.model === "openrouter/auto" ? T("openrouter/auto picks a fitting model for each meeting.", "openrouter/auto wählt für jedes Meeting ein passendes Modell.")
              : api.models.length ? T("The models your key may use.", "Die Modelle, die dein Schlüssel nutzen darf.")
              : su.provider === "Claude" ? T("claude-opus-5-5 unless you have a reason to change it.", "claude-opus-5-5, außer du hast einen Grund für ein anderes.")
              : T("The list appears once the key is saved; you can also type the name.", "Die Liste erscheint, sobald der Schlüssel gespeichert ist; du kannst den Namen auch eintippen.")}
            control={(id) => api.models.length
              ? <Select value={api.model} options={api.models} labelledBy={id} onChange={(v) => setSetting("summary.apiModel", v)} />
              : <TextField value={api.model} labelledBy={id} placeholder={su.provider === "Claude" ? "claude-opus-5-5" : T("Model name", "Modellname")} onCommit={(v) => setSetting("summary.apiModel", v)} />} />
        </Group>
      )}

      <Group>
        <Row title={T("Check the setup", "Einrichtung prüfen")}
          description={<span role="status" class={test && !test.busy ? (test.ok ? "ok" : "danger") : ""}>
            {test?.busy ? T("Testing…", "Wird geprüft …") : test?.message || T("Sends no transcript.", "Sendet kein Transkript.")}</span>}
          control={<Button disabled={test?.busy} onClick={testConnection}>{T("Test connection", "Verbindung testen")}</Button>} />
      </Group>

      {consent && (
        <Sheet title={T("Summarise automatically with your ChatGPT plan?", "Automatisch mit deinem ChatGPT-Abo zusammenfassen?")}
          onClose={() => setConsent(false)} actions={<>
            <Button onClick={() => setConsent(false)} autoFocus>{T("Cancel", "Abbrechen")}</Button>
            <Button kind="primary" onClick={() => (setConsent(false), run("allowBackgroundSummaries"))}>{T("Allow", "Erlauben")}</Button>
          </>}>
          <p>{T("After every meeting Noforgetti sends the transcript to OpenAI in the background and summarises it with your ChatGPT plan. This counts towards your plan's usage limits. You can switch it off here at any time.",
            "Nach jedem Meeting sendet Noforgetti das Transkript im Hintergrund an OpenAI und fasst es mit deinem ChatGPT-Abo zusammen. Das zählt zu den Nutzungslimits deines Abos. Du kannst es hier jederzeit wieder abschalten.")}</p>
        </Sheet>
      )}

      {welcome && (
        <Sheet title={T("You're using your ChatGPT plan", "Du nutzt dein ChatGPT-Abo")} onClose={() => setWelcome(false)}
          actions={<Button kind="primary" onClick={() => setWelcome(false)} autoFocus>{T("Got it", "Verstanden")}</Button>}>
          <p>{T("Summaries in Noforgetti use your ChatGPT plan. Manage usage in your ChatGPT settings.",
            "Zusammenfassungen in Noforgetti nutzen dein ChatGPT-Abo. Die Nutzung verwaltest du in deinen ChatGPT-Einstellungen.")}</p>
        </Sheet>
      )}
    </Page>
  );
}

/** An API key: never shown or prefilled; saved on Enter or when leaving the field, then cleared. */
function KeyField({ labelledBy, stored, hint, onSave }) {
  const [value, setValue] = useState("");
  const save = () => {
    if (value.trim()) onSave(value);
    setValue("");
  };
  return (
    <input class="field" type="password" value={value} aria-labelledby={labelledBy} autocomplete="off" spellcheck={false}
      placeholder={stored ? "••••••••••••" : hint || T("Paste key", "Schlüssel einfügen")} title={stored ? T("Saved. Type a new key to replace it.", "Gespeichert. Zum Ersetzen einfach einen neuen eingeben.") : undefined}
      onInput={(e) => setValue(e.currentTarget.value)} onBlur={save} onKeyDown={(e) => e.key === "Enter" && save()} />
  );
}
