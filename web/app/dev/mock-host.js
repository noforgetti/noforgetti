// A fake host for previewing the main window in a normal browser (dev/serve.mjs loads it before
// app.js). It answers like the real one (src/Noforgetti.Core/Ui/UiBridge.cs), with invented meetings that
// include the worst cases, and simulates the long actions with progress.
// Query options: ?lang=en  ?dark=1|0  ?firstRun=1  ?platform=macos|linux  ?empty=1  ?rename=1  ?offline=1  ?sound=1  ?demo=readme
(() => {
  // Never play out loud in the preview; ?sound=1 allows it. Check sync with currentTime instead
  // (window.noforgettiPlaying.elements).
  const params = new URLSearchParams(location.search);
  window.noforgettiMuteAudio = params.get("sound") !== "1";
  const lang = params.get("lang") === "en" ? "en" : "de";
  const T = (en, de) => (lang === "en" ? en : de);
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const clone = (x) => JSON.parse(JSON.stringify(x));
  const firstRun = params.get("firstRun") === "1";
  let send = () => {};

  // ---- Sounds: short clips so playback, seeking and the two tracks can be tried --------------------
  // Each segment has a system track (beeps on even seconds) and a mic track (odd seconds), so you
  // hear at once whether both play in step.
  function wav(seconds, track, segment) {
    const rate = 8000, n = seconds * rate, buffer = new ArrayBuffer(44 + n * 2), v = new DataView(buffer);
    const text = (at, s) => [...s].forEach((c, i) => v.setUint8(at + i, c.charCodeAt(0)));
    text(0, "RIFF"); v.setUint32(4, 36 + n * 2, true); text(8, "WAVE"); text(12, "fmt ");
    v.setUint32(16, 16, true); v.setUint16(20, 1, true); v.setUint16(22, 1, true); v.setUint32(24, rate, true);
    v.setUint32(28, rate * 2, true); v.setUint16(32, 2, true); v.setUint16(34, 16, true); text(36, "data"); v.setUint32(40, n * 2, true);
    const freq = (track === 0 ? 440 : 660) * (1 + segment * 0.25);
    for (let i = 0; i < n; i++) {
      const t = i / rate, inBeep = Math.floor(t) % 2 === track && t % 1 < 0.3;
      const env = inBeep ? Math.sin((Math.PI * (t % 1)) / 0.3) : 0;
      v.setInt16(44 + i * 2, Math.sin(2 * Math.PI * freq * t) * env * 0.3 * 32767, true);
    }
    return URL.createObjectURL(new Blob([buffer], { type: "audio/wav" }));
  }
  const clipSeconds = [14, 10, 8, 6];
  // A test can serve the clips from a host instead (window.noforgettiAudioBase = "https://audio-0.noforgetti/").
  const base = window.noforgettiAudioBase;
  const clips = clipSeconds.map((s, segment) => (base ? [0, 1].map((track) => `${base}s${segment}-${track}.wav`) : [wav(s, 0, segment), wav(s, 1, segment)]));
  const audioFor = (segments) => Array.from({ length: segments }, (_, i) => ({ segment: i, tracks: clips[i] }));

  // ---- Meetings ----------------------------------------------------------------------------------
  const now = new Date();
  const at = (daysAgo, hh, mm) => {
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() - daysAgo, hh, mm);
    if (daysAgo === 0 && d > now) d.setTime(now.getTime() - (hh + 1) * 600000); // keep "today" in the past
    const p = (x) => String(x).padStart(2, "0");
    return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}:00`;
  };
  const ago = (minutes) => {
    const d = new Date(now.getTime() - minutes * 60000);
    const p = (x) => String(x).padStart(2, "0");
    return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}:00`;
  };

  const long = "🚀 Quartalsplanung Q1/2027 mit Vertrieb, Marketing & Produktmanagement – Roadmap, Budgetfreigaben, Personalplanung und offene Punkte 👩‍💼📊";
  const rows = [
    // [title, start, minutes, segments, hasSummary, excerpt, extra]
    ["Weekly Vertrieb", ago(12), 31, 1, false, "", { state: "transcribing", progress: 40, audio: false }],
    ["Kundentermin – Netzlaufwerke", ago(95), 48, 2, true, "Teilnehmer: Seit Montag fehlen bei zwei Kollegen die Laufwerke S und P. Ich: Sind die beiden in der richtigen Gruppe? Das wäre meine erste Vermutung, bevor wir am Server suchen."],
    [long, ago(200), 62, 1, false, "Ich: Dann fangen wir mit den Zahlen aus dem Vertrieb an. Teilnehmer: Das Ziel für Q1 liegt bei 1,2 Millionen, davon sind 400.000 schon fest zugesagt, der Rest hängt an den drei großen Angeboten."],
    ["Jour fixe IT-Team", at(1, 9, 0), 27, 1, true, "Teilnehmer: Die Firewall-Regeln für das neue Büro sind fertig. Ich: Gut, dann können wir am Donnerstag umziehen."],
    ["Webex: Lieferantengespräch Druckerflotte", at(1, 11, 30), 44, 1, false, "", { state: "failed", audio: false }],
    ["Testanruf", at(1, 14, 5), 1, 1, false, ""],
    ["Workshop Prozessdigitalisierung", at(2, 9, 30), 167, 4, true, "Teilnehmer: Wir haben heute vier Themen: Eingangsrechnungen, Urlaubsanträge, Reisekosten und das Vertragsarchiv. Ich: Fangen wir mit den Rechnungen an, da ist der Schmerz am größten."],
    ["Angebot Müller GmbH – Rückfragen", at(2, 15, 0), 22, 1, false, "Teilnehmer: Im Angebot fehlt die Position für die Einrichtung der Arbeitsplätze. Ich: Stimmt, die reiche ich bis morgen nach."],
    ["Zoom: Onboarding neue Kollegin", at(3, 10, 0), 55, 2, false, "Ich: Herzlich willkommen! Wir gehen heute einmal durch die wichtigsten Systeme. Teilnehmer: Danke, ich habe mir schon ein paar Fragen notiert."],
    ["Donaudampfschifffahrtsgesellschaftskapitänsmützenabzeichenausgabestellenleitungsbesprechung", at(3, 13, 15), 18, 1, false, "Teilnehmer: Rindfleischetikettierungsüberwachungsaufgabenübertragungsgesetz – das Wort hatten wir schon lange nicht mehr. Ich: Ohne Leerzeichen bricht das hoffentlich trotzdem um."],
    ["Teams: Abstimmung Budget 2027", at(4, 8, 45), 39, 1, true, "Teilnehmer: Für Hardware planen wir 80.000 Euro, für Lizenzen etwa 120.000. Ich: Bei den Lizenzen sollten wir das Audit abwarten."],
    ["Projekt Phoenix – Statusrunde", at(5, 16, 0), 33, 1, false, "Ich: Der Go-live verschiebt sich um eine Woche, weil die Schnittstelle zum ERP noch nicht stabil ist."],
    ["Support-Call: VPN bricht ab", at(6, 7, 50), 12, 1, false, "Teilnehmer: Seit dem Update bricht die VPN-Verbindung alle zehn Minuten ab. Ich: Welche Version zeigt der Client an?"],
    ["Google Meet: Interview Werkstudent", at(8, 14, 0), 46, 1, false, "Teilnehmer: Ich studiere Wirtschaftsinformatik im fünften Semester. Ich: Was reizt dich an der Stelle bei uns?"],
    ["Kundentermin Schulz & Partner – Vertragsverlängerung", at(9, 11, 0), 51, 3, true, "Teilnehmer: Wir würden gern um drei Jahre verlängern, wenn die Reaktionszeiten im Vertrag stehen. Ich: Das bekommen wir hin."],
    ["Sprint Review", at(10, 15, 30), 58, 1, false, "Ich: Wir haben elf von dreizehn Stories geschafft. Teilnehmer: Was ist mit dem Export?"],
    ["Lizenzaudit Microsoft 365", at(12, 9, 0), 74, 2, true, "Teilnehmer: Laut Bericht haben wir 23 ungenutzte E3-Lizenzen. Ich: Die meisten gehören zu Konten von Leuten, die gegangen sind."],
    ["Rückruf Steuerberater", at(13, 17, 10), 9, 1, false, "Teilnehmer: Die Unterlagen für das dritte Quartal fehlen noch. Ich: Ich schicke sie heute Abend."],
    ["Teams-Besprechung", at(15, 10, 0), 25, 1, false, "Ich: Hört ihr mich? Teilnehmer: Ja, jetzt geht es."],
    ["Planung Weihnachtsfeier 🎄", at(17, 12, 0), 20, 1, false, "Teilnehmer: Wir hätten gern wieder das Restaurant vom letzten Jahr. Ich: Ich frage dort nach dem 19."],
    ["Datenschutz-Schulung (Pflicht)", at(20, 13, 0), 89, 1, true, "Teilnehmer: Heute geht es um Auftragsverarbeitung und darum, was bei einer Datenpanne zu tun ist."],
    ["Übergabe Kundenprojekt an Team Süd", at(24, 9, 15), 64, 2, false, "Ich: Die offenen Tickets stehen alle im Board, die wichtigsten drei gehe ich jetzt mit euch durch."],
    ["Quartalsgespräch mit Frau Dr. Özdemir-Weißenböck", at(31, 14, 30), 43, 1, true, "Teilnehmer: Mit dem Support sind wir sehr zufrieden, nur die Rechnungen kommen oft spät. Ich: Das gebe ich an die Buchhaltung weiter."],
    ["Retro Q3", at(52, 16, 0), 47, 1, false, "Teilnehmer: Gut lief die Zusammenarbeit mit dem Vertrieb, schlecht die vielen Ad-hoc-Anfragen."],
    ["Erstgespräch Interessent Bäckerei Kühn", at(410, 10, 0), 29, 1, false, "Teilnehmer: Wir haben sieben Filialen und in jeder einen alten Kassen-PC. Ich: Dann schauen wir uns zuerst das Netzwerk an."],
  ];
  // ?demo=readme: a short, tidy history in the chosen language for the README pictures.
  const readme = params.get("demo") === "readme";
  const me = T("Me", "Ich"), them = T("Participants", "Teilnehmer");
  const readmeRows = [
    [T("1:1 with Mia", "1:1 mit Mia"), ago(35), 24, 1, false, `${them}: ${T("Can you send me the Q3 numbers by Friday?", "Schickst du mir die Q3-Zahlen bis Freitag?")} ${me}: ${T("Sure, the draft is almost done.", "Klar, der Entwurf ist fast fertig.")}`],
    [T("Customer call – new office network", "Kundentermin – Netzwerk im neuen Büro"), ago(140), 48, 2, true, `${them}: ${T("We move in on the 1st and need Wi-Fi in both meeting rooms.", "Wir ziehen am 1. um und brauchen WLAN in beiden Besprechungsräumen.")} ${me}: ${T("Then we plan two access points per floor.", "Dann planen wir zwei Access Points pro Etage.")}`],
    [T("Zoom: Interview, working student", "Zoom: Interview Werkstudent"), at(1, 14, 0), 46, 1, false, `${them}: ${T("I'm in my fifth semester of business informatics.", "Ich studiere Wirtschaftsinformatik im fünften Semester.")} ${me}: ${T("What draws you to this job?", "Was reizt dich an der Stelle?")}`],
    [T("Weekly team sync", "Team-Weekly"), at(1, 9, 0), 31, 1, false, `${me}: ${T("Quick round first: what is blocking you this week?", "Kurze Runde zuerst: Was hält euch diese Woche auf?")}`],
    [T("Google Meet: Website relaunch kickoff", "Google Meet: Kickoff Website-Relaunch"), at(2, 10, 30), 62, 2, true, `${them}: ${T("The new site should go live before the trade fair in March.", "Die neue Seite soll vor der Messe im März online sein.")}`],
    [T("Webex: Supplier call, printers", "Webex: Lieferant Druckerflotte"), at(3, 11, 15), 22, 1, false, `${them}: ${T("The new contract includes toner and on-site service.", "Im neuen Vertrag sind Toner und Vor-Ort-Service enthalten.")}`],
  ];
  let meetings = params.get("empty") === "1" ? [] : (readme ? readmeRows : rows).map(([title, start, minutes, segments, hasSummary, excerpt, extra = {}], i) => ({
    id: `C:\\Users\\Anna\\Documents\\Noforgetti\\${start.slice(0, 4)}\\${start.slice(0, 10)} ${String(i).padStart(2, "0")}.md`,
    title, start, durationSeconds: minutes * 60, segments, excerpt, hasSummary,
    state: extra.state ?? "done", progress: extra.progress ?? null,
    audio: extra.audio === false ? [] : audioFor(segments),
  }));
  const notes = {};

  // ---- State ---------------------------------------------------------------------------------------
  const models = [
    { engine: "Parakeet", name: "Parakeet", badge: T("Recommended", "Empfohlen"), accuracy: 4, speed: 5, size: "671 MB", installed: !firstRun, description: T(
      "Fast on any PC and never invents text. Recognises 25 European languages by itself, even when the meeting switches. On a bad line a sentence can come out in English.",
      "Schnell auf jedem PC und erfindet keinen Text. Erkennt 25 europäische Sprachen selbst, auch wenn das Meeting die Sprache wechselt. Bei schlechter Leitung kommt mal ein Satz auf Englisch.") },
    { engine: "Cohere", name: "Cohere Transcribe", badge: T("Most accurate", "Am genauesten"), accuracy: 5, speed: 2, size: T("4.1 GB", "4,1 GB"), installed: true, description: T(
      "The most faithful wording, especially in German. Locked to the meeting language (14 languages), so it never switches. About 4× slower than Parakeet; needs 16 GB of RAM.",
      "Die genaueste Wortwahl, gerade auf Deutsch. Fest auf die Meeting-Sprache eingestellt (14 Sprachen), wechselt also nie. Etwa 4-mal langsamer als Parakeet, braucht 16 GB Arbeitsspeicher.") },
    { engine: "Canary", name: "Canary", badge: T("Language locked", "Sprache fest"), accuracy: 4, speed: 2, size: T("2.0 GB", "2,0 GB"), installed: false, description: T(
      "Locked to German, English, Spanish or French, half the size of Cohere. Tends to smooth over unclear passages instead of leaving gaps.",
      "Fest auf Deutsch, Englisch, Spanisch oder Französisch eingestellt, halb so groß wie Cohere. Glättet undeutliche Stellen eher, statt Lücken zu lassen.") },
    { engine: "SenseVoice", name: "SenseVoice", badge: T("Asian languages", "Asiatische Sprachen"), accuracy: 4, speed: 5, size: "240 MB", installed: false, description: T(
      "For Chinese, Cantonese, Japanese and Korean, with English in between. Detects the language itself, small and very fast, with punctuation.",
      "Für Chinesisch, Kantonesisch, Japanisch und Koreanisch, Englisch dazwischen geht. Erkennt die Sprache selbst, klein und sehr schnell, mit Satzzeichen.") },
    { engine: "Omnilingual", name: "Omnilingual", badge: T("1,600 languages", "1.600 Sprachen"), accuracy: 3, speed: 3, size: T("1.0 GB", "1,0 GB"), installed: false, description: T(
      "For the languages the others miss: Arabic, Hindi, Turkish, Persian, Thai, Vietnamese and more. Never invents text, but writes lower case without punctuation.",
      "Für Sprachen, die die anderen nicht können: Arabisch, Hindi, Türkisch, Persisch, Thai, Vietnamesisch und viele mehr. Erfindet keinen Text, schreibt aber klein und ohne Satzzeichen.") },
    { engine: "Whisper", name: "Whisper", badge: T("Graphics card", "Grafikkarte"), accuracy: 3, speed: 3, size: T("1.5 GB", "1,5 GB"), installed: false, description: T(
      "Knows 99 languages. Quick with a graphics card, slow without. Good on clean audio; on a bad connection it can switch language or invent text.",
      "Kennt 99 Sprachen. Mit Grafikkarte schnell, ohne langsam. Gut bei sauberem Ton; bei schlechter Verbindung kann es die Sprache wechseln oder Text erfinden.") },
  ];
  const sizes = { Parakeet: 0.671, Cohere: 4.1, Canary: 2.0, Whisper: 1.5 };
  const darkParam = params.get("dark");
  const longPath = "C:\\Users\\Anna-Katharina Müller-Lüdenscheidt\\OneDrive - Beispiel Verwaltungsgesellschaft mbH & Co. KG\\Dokumente\\Besprechungen und Protokolle\\Noforgetti\\Transkripte 2026";
  const state = {
    app: {
      version: "1.0.0", platform: params.get("platform") || "windows", language: lang,
      dark: darkParam === "1" ? true : darkParam === "0" ? false : matchMedia("(prefers-color-scheme: dark)").matches,
      firstRun, websiteUrl: "https://noforgetti.com/", projectUrl: "https://github.com/noforgetti/noforgetti",
      update: { status: "upToDate", version: null, text: T("You have the latest version (0.9.0). Checked at 09:12.", "Du hast die neueste Version (0.9.0). Geprüft um 09:12.") },
      restartNeeded: false,
      features: { rename: params.get("rename") === "1" },
    },
    general: { transcriptFolder: "C:\\Users\\Anna\\Documents\\Noforgetti", uiLanguage: "auto", appearance: "System", autostart: true, notifications: true },
    recording: {
      startMode: "Ask", rememberedAlways: 2, rememberedNever: 1, indicator: true, playbackDevice: "", microphone: "",
      playbackDevices: [{ value: "", label: T("Default device", "Standardgerät") }, { value: "Lautsprecher (Realtek(R) Audio)", label: "Lautsprecher (Realtek(R) Audio)" },
        { value: "Kopfhörer (Jabra Evolve2 85 – Bluetooth Hands-Free AG Audio, sehr langer Gerätename)", label: "Kopfhörer (Jabra Evolve2 85 – Bluetooth Hands-Free AG Audio, sehr langer Gerätename)" }],
      microphones: [{ value: "", label: T("Default device", "Standardgerät") }, { value: "Mikrofonarray (Intel® Smart Sound Technologie für digitale Mikrofone)", label: "Mikrofonarray (Intel® Smart Sound Technologie für digitale Mikrofone)" },
        { value: "Headset-Mikrofon (Jabra Evolve2 85)", label: "Headset-Mikrofon (Jabra Evolve2 85)" }],
      minimumSeconds: 30, keepAudio: true, deleteAfterDays: 30, retention: "30", audioUsage: T("Kept recordings: 2.3 GB in 41 files.", "Aufbewahrte Aufnahmen: 2,3 GB in 41 Dateien."),
        retentions: [["none", T("Delete once transcribed", "Nach dem Transkribieren löschen")], ["7", T("7 days", "7 Tage")], ["30", T("30 days", "30 Tage")], ["90", T("90 days", "90 Tage")], ["365", T("1 year", "1 Jahr")], ["forever", T("Keep forever", "Für immer behalten")]].map(([value, label]) => ({ value, label })),
        // As UiBridge sends them, from MeetingApps.All: meeting apps, then phone and chat apps.
        apps: [["Teams", "Microsoft Teams", T("App and browser", "App und Browser"), false], ["GoogleMeet", "Google Meet", T("In the browser", "Im Browser"), false], ["Zoom", "Zoom", T("App and browser", "App und Browser"), false], ["Webex", "Webex", T("App and browser", "App und Browser"), false], ["GoTo", "GoTo", T("App", "App"), false], ["3CX", "3CX", T("App and browser", "App und Browser"), true], ["PhoneLink", "Phone Link", T("App", "App"), true], ["WhatsApp", "WhatsApp", T("App and browser", "App und Browser"), true], ["Slack", "Slack", T("App", "App"), true], ["RingCentral", "RingCentral", T("App", "App"), true], ["Dialpad", "Dialpad", T("App", "App"), true], ["Aircall", "Aircall", T("App", "App"), true], ["Swyx", "SwyxIt!", T("App", "App"), true], ["Cloudya", "NFON Cloudya", T("App", "App"), true], ["Jabber", "Cisco Jabber", T("App", "App"), true], ["Zoiper", "Zoiper", T("App", "App"), true], ["MicroSIP", "MicroSIP", T("App", "App"), true], ["Linphone", "Linphone", T("App", "App"), true], ["Signal", "Signal", T("App", "App"), true], ["Telegram", "Telegram", T("App", "App"), true], ["Discord", "Discord", T("App", "App"), true]].map(([id, name, where, phone]) => ({ id, name, where, phone, on: true })),
      detectedApps: T("Browsers: Edge, Chrome, Firefox, Brave, Opera, Vivaldi and Arc. Other apps: start the recording by hand from the tray menu.", "Browser: Edge, Chrome, Firefox, Brave, Opera, Vivaldi und Arc. Andere Apps: Aufnahme von Hand über das Symbolmenü starten."),
    },
    speech: {
      language: lang,
      languages: [["de", "Deutsch"], ["en", "English"], ["fr", "Français"], ["es", "Español"], ["it", "Italiano"], ["nl", "Nederlands"], ["pl", "Polski"], ["pt", "Português"], ["auto", T("Detect automatically", "Automatisch erkennen")]]
        .map(([value, label]) => ({ value, label })),
      languageNote: "", engine: "Parakeet", models,
      whisperModel: "LargeV3Turbo", whisperModels: [{ value: "LargeV3Turbo", label: "Large V3 Turbo · 1,5 GB" }, { value: "Small", label: "Small · 466 MB" }],
      download: { active: false, percent: 0, text: "" },
      storage: { unusedCount: 0, unusedSize: "0 MB" },
    },
    summary: {
      auto: false, openWhenDone: false, provider: "ChatGPT", ollamaEndpoint: "http://localhost:11434", ollamaModel: "qwen2.5:7b",
      claudeModel: "claude-opus-5-5", claudeKeyStored: false, api: null,
      chatgpt: { signedInAs: null, signingIn: false, model: "", models: [{ value: "", label: T("Automatic", "Automatisch") }], backgroundConsent: false },
    },
    privacy: { consentReminder: true, consentNotice: T(
      "Note: this meeting is being recorded and transcribed for my notes. Let me know if you don't want that.",
      "Hinweis: Ich nehme dieses Meeting für meine Notizen auf und lasse es transkribieren. Sag mir bitte Bescheid, wenn du das nicht möchtest.") },
    texts: { selfSpeaker: T("Me", "Ich"), othersSpeaker: T("Participants", "Teilnehmer") },
  };
  const uiLanguageAtStart = state.general.uiLanguage;
  let welcomed = false;

  function derive() {
    const sp = state.speech;
    const model = sp.models.find((m) => m.engine === sp.engine);
    sp.languageNote = sp.engine === "Parakeet"
      ? T("Parakeet recognises the language by itself and ignores this setting.", "Parakeet erkennt die Sprache selbst und braucht diese Einstellung nicht.")
      : sp.engine === "Whisper" && sp.language === "auto" ? T("Whisper detects the language. Setting it is more reliable.", "Whisper erkennt die Sprache. Fest eingestellt ist es zuverlässiger.")
      : sp.engine === "Canary" && !["de", "en", "es", "fr"].includes(sp.language) ? T("Canary needs a fixed language it knows, so it uses Deutsch.", "Canary braucht eine feste Sprache, die es kennt, und nutzt deshalb Deutsch.")
      : T("Everything is written in this language.", "Alles wird in dieser Sprache geschrieben.");
    const unused = sp.models.filter((m) => m.installed && m !== model);
    const gb = unused.reduce((sum, m) => sum + sizes[m.engine], 0);
    sp.storage = { unusedCount: unused.length, unusedSize: gb >= 1 ? `${gb.toFixed(1).replace(".", ",")} GB` : `${Math.round(gb * 1000)} MB` };
    state.app.restartNeeded = state.general.uiLanguage !== uiLanguageAtStart;
  }
  const pushState = () => {
    derive();
    send({ type: "state", state: clone(state) });
  };

  // ---- Model download ------------------------------------------------------------------------------
  let downloadTimer = 0;
  function startDownload(model) {
    clearInterval(downloadTimer);
    state.speech.download = { active: true, percent: 0, text: "" };
    downloadTimer = setInterval(() => {
      const d = state.speech.download;
      d.percent = Math.min(100, d.percent + 3);
      d.speed = T(`${(3 + Math.random() * 2).toFixed(1)} MB/s`, `${(3 + Math.random() * 2).toFixed(1).replace(".", ",")} MB/s`);
      d.text = T(`Downloading ${model.name}… ${d.percent} % · ${d.speed}`, `${model.name} wird geladen … ${d.percent} % · ${d.speed}`);
      if (d.percent >= 100) {
        clearInterval(downloadTimer);
        model.installed = true;
        state.speech.download = { active: false, percent: 0, text: "" };
      }
      pushState();
    }, 400);
  }
  if (firstRun) startDownload(models[0]);

  // ---- Notes ---------------------------------------------------------------------------------------
  function noteFor(item) {
    if (notes[item.id]) return notes[item.id];
    const me = state.texts.selfSpeaker, others = state.texts.othersSpeaker;
    const lines = [`# ${item.title}`, ""];
    if (readme) return (notes[item.id] = readmeNote(item, me, others));
    if (item.hasSummary) {
      lines.push(T("## Summary", "## Zusammenfassung"), "", T("### In short", "### Kurzfassung"),
        "Zwei Kollegen fehlen seit Montag die Laufwerke S und P. Ursache ist vermutlich eine fehlende Gruppenmitgliedschaft nach dem Umzug ins neue Büro.", "",
        T("### Decisions", "### Entscheidungen"), "- Die Gruppen werden zentral im Active Directory gepflegt, nicht mehr lokal.", "",
        T("### Action items", "### Aufgaben"), `- **${me}:** Gruppen prüfen und ergänzen (bis Mittwoch)`, "- **Herr Beispiel:** Anmeldung am Montag bestätigen", "",
        T("### Open questions", "### Offene Fragen"), "- Brauchen die Azubis ebenfalls Zugriff auf Laufwerk P?", "",
        T("_Written automatically with ChatGPT on 2026-12-14 12:52. Please check before passing it on._", "_Automatisch erstellt mit ChatGPT am 2026-12-14 12:52. Bitte vor dem Weitergeben prüfen._"), "");
    }
    lines.push(T("## Transcript", "## Transkript"), "");
    const said = [
      [others, "Seit Montag fehlen bei zwei Kollegen die Laufwerke S und P."],
      [me, "Sind die beiden in der richtigen Gruppe? Das wäre meine erste Vermutung."],
      [others, "Das prüfe ich, aber am Freitag hat noch alles funktioniert, ein extrem langer Satz der umbrechen muss, ohne dass irgendetwas überlappt oder aus dem Rahmen läuft, auch bei schmalen Fenstern und 200 % Zoom. Mehr dazu: https://example.com/hilfe"],
      [me, "Okay, dann schauen wir uns das gemeinsam an. **Wichtig:** vorher sichern."],
      [others, "Mach ich."],
    ];
    for (let s = 0; s < Math.max(1, item.segments); s++) {
      const minutes = Math.round(item.durationSeconds / 60 / Math.max(1, item.segments));
      lines.push(`> [!info] ${T("Recorded", "Aufgenommen")} ${item.start.slice(0, 10)} ${item.start.slice(11, 16)} (${minutes}m) · ${T("transcribed locally with", "lokal transkribiert mit")} \`Parakeet TDT 0.6B\``, "");
      const seconds = clipSeconds[Math.min(s, 3)];
      said.forEach(([who, text], i) => {
        const t = Math.floor((i * seconds) / said.length) + 1;
        lines.push(`**[00:00:${String(t).padStart(2, "0")}] ${who}:** ${text}`, "");
      });
    }
    return (notes[item.id] = lines.join("\n"));
  }

  // The call from the README banner: Mia lists three things, you say "got it".
  function readmeNote(item, me, others) {
    const lines = [`# ${item.title}`, ""];
    if (item.hasSummary) {
      lines.push(T("## Summary", "## Zusammenfassung"), "", T("### In short", "### Kurzfassung"),
        T("Mia needs three things from you this week: the Q3 numbers, a room for the customer workshop and updated slides.", "Mia braucht diese Woche drei Dinge von dir: die Q3-Zahlen, einen Raum für den Kundenworkshop und überarbeitete Folien."), "",
        T("### Decisions", "### Entscheidungen"), T("- The customer workshop takes place on the 14th, on site.", "- Der Kundenworkshop findet am 14. vor Ort statt."), "",
        T("### Action items", "### Aufgaben"),
        `- **${me}:** ${T("Send Mia the Q3 numbers (by Friday)", "Q3-Zahlen an Mia schicken (bis Freitag)")}`,
        `- **${me}:** ${T("Book the room with the big screen for the workshop", "Raum mit großem Bildschirm für den Workshop buchen")}`,
        `- **${me}:** ${T("Replace the old pricing page in the slides (before Monday)", "Alte Preisseite in den Folien ersetzen (vor Montag)")}`, "",
        T("### Open questions", "### Offene Fragen"), T("- Do the customer's people bring their own laptops?", "- Bringen die Leute vom Kunden eigene Laptops mit?"), "",
        T("_Written automatically with ChatGPT on 2026-12-14 12:52. Please check before passing it on._", "_Automatisch erstellt mit ChatGPT am 2026-12-14 12:52. Bitte vor dem Weitergeben prüfen._"), "");
    }
    lines.push(T("## Transcript", "## Transkript"), "",
      `> [!info] ${T("Recorded", "Aufgenommen")} ${item.start.slice(0, 10)} ${item.start.slice(11, 16)} (${Math.round(item.durationSeconds / 60)}m) · ${T("transcribed locally with", "lokal transkribiert mit")} \`Parakeet TDT 0.6B\``, "");
    const said = [
      [others, T("Can you send me the Q3 numbers by Friday?", "Schickst du mir die Q3-Zahlen bis Freitag?")],
      [me, T("Sure, the draft is almost done.", "Klar, der Entwurf ist fast fertig.")],
      [others, T("Oh, and book a room for the customer workshop. The one with the big screen, if it's free.", "Ach, und buch einen Raum für den Kundenworkshop. Den mit dem großen Bildschirm, wenn er frei ist.")],
      [others, T("And the slides need an update before Monday. The pricing page is still the old one.", "Und die Folien müssen vor Montag noch überarbeitet werden. Da ist noch die alte Preisseite drin.")],
      [me, T("Got it. I think.", "Alles klar. Glaube ich.")],
    ];
    said.forEach(([who, text], i) => lines.push(`**[00:00:${String(2 + i * 2).padStart(2, "0")}] ${who}:** ${text}`, ""));
    return lines.join("\n");
  }

  // ---- Messages --------------------------------------------------------------------------------------
  function setPath(key, value) {
    const path = key.split(".");
    let node = state;
    for (const part of path.slice(0, -1)) node = node?.[part];
    if (!node || !(path.at(-1) in node)) return false;
    node[path.at(-1)] = value;
    return true;
  }

  // API-key providers (UiBridge.ApiState): keys and models per provider.
  const apiProviders = [["Claude", "Claude (Anthropic)"], ["OpenRouter", "OpenRouter"], ["OpenAI", "OpenAI"], ["Gemini", "Google Gemini"],
    ["Mistral", "Mistral"], ["Groq", "Groq"], ["DeepSeek", "DeepSeek"], ["xAI", "xAI (Grok)"], ["Custom", T("Own server (OpenAI-compatible)", "Eigener Server (OpenAI-kompatibel)")]];
  const apiKeys = {}, apiModels = { Claude: "claude-opus-5-5", OpenRouter: "openrouter/auto" };
  let apiEndpoint = "";
  function apiState(provider) {
    const entry = apiProviders.find(([id]) => id === provider);
    if (!entry) return null;
    const model = apiModels[provider] || "";
    const models = apiKeys[provider] && provider !== "Claude"
      ? [...new Set([model, "anthropic/claude-opus-5-5", "google/gemini-3-pro", "mistralai/mistral-large", "a-provider/very-long-model-name-for-the-worst-case-1m-context-preview"].filter(Boolean))].map((m) => ({ value: m, label: m }))
      : [];
    return { providers: apiProviders.map(([value, label]) => ({ value, label })), name: entry[1], keyStored: !!apiKeys[provider],
      keyUrl: provider === "Custom" ? "" : "https://example.com/keys", keyHint: provider === "Claude" ? "sk-ant-…" : "sk-…",
      keyOptional: provider === "Claude" || provider === "Custom", custom: provider === "Custom", endpoint: apiEndpoint, model, models, loadingModels: false };
  }

  function onSet(key, value) {
    if (key.startsWith("recording.app.")) { const app = state.recording.apps.find((a) => a.id === key.slice(14)); if (app) app.on = value; return setTimeout(pushState, 30); }
    if (key === "recording.retention") { state.recording.retention = value; state.recording.keepAudio = value !== "none"; return setTimeout(pushState, 30); }
    if (key === "summary.apiModel" || key === "summary.customEndpoint") {
      if (key === "summary.apiModel") apiModels[state.summary.provider] = value;
      else apiEndpoint = value;
      state.summary.api = apiState(state.summary.provider);
      return setTimeout(pushState, 30);
    }
    if (!setPath(key, value)) {
      console.warn("mock host: unknown setting", key);
      return pushState();
    }
    const su = state.summary;
    if (key === "summary.auto" && value && su.provider === "ChatGPT" && !su.chatgpt.backgroundConsent) su.auto = false;
    if (key === "summary.provider" && value === "ChatGPT" && !su.chatgpt.backgroundConsent) su.auto = false;
    if (key === "summary.provider") su.api = apiState(value);
    if (key === "general.appearance") state.app.dark = value === "Dark" ? true : value === "Light" ? false : matchMedia("(prefers-color-scheme: dark)").matches;
    if (key === "speech.engine") {
      const model = state.speech.models.find((m) => m.engine === value);
      if (model && !model.installed) startDownload(model);
    }
    setTimeout(pushState, 30);
  }

  let signIn = null;
  async function onAction({ id, name, args = {} }) {
    const done = (ok = true, message, data) => send({ type: "result", id, ok, message, data });
    const progress = (text, percent) => send({ type: "progress", id, text, percent });
    console.info("mock host action:", name, args);
    switch (name) {
      case "historyList": {
        const q = (args.query || "").toLocaleLowerCase();
        const found = meetings.filter((m) => !q || m.title.toLocaleLowerCase().includes(q) || m.excerpt.toLocaleLowerCase().includes(q))
          .sort((a, b) => b.start.localeCompare(a.start));
        await wait(120);
        return done(true, null, { total: found.length, items: clone(found.slice(args.offset || 0, (args.offset || 0) + (args.limit || 50))) });
      }
      case "historyNote": {
        const item = meetings.find((m) => m.id === args.id);
        await wait(80);
        return item ? done(true, null, { body: noteFor(item), path: item.id }) : done(false, T("The note no longer exists.", "Die Notiz gibt es nicht mehr."));
      }
      case "historySaveNote":
        notes[args.id] = args.body;
        return done();
      case "feedbackPrepare":
        return done(true, null, {
          facts: [
            { label: "Noforgetti", value: state.app.version },
            { label: T("System", "System"), value: "Windows 11 (build 26100)" },
            { label: T("Architecture", "Architektur"), value: "x64" },
            { label: T("Speech model", "Sprachmodell"), value: "Parakeet" },
            { label: T("App language", "App-Sprache"), value: lang === "en" ? "English" : "Deutsch" },
          ],
          direct: params.get("feedback") !== "github",
          ideas: "https://github.com/noforgetti/noforgetti/discussions/categories/ideas",
        });
      case "feedbackSend":
        if (!String(args.message ?? "").trim()) return done(false, T("Please write a few words first.", "Schreib bitte zuerst ein paar Worte."));
        progress(T("Sending…", "Wird gesendet …"));
        await wait(900);
        return params.get("feedback") === "github" ? done(true, null, { opened: true }) : done();
      case "feedbackIdea":
        return done();
      case "historySummarize": {
        const item = meetings.find((m) => m.id === args.id);
        const steps = [[T("Reading the transcript…", "Transkript wird gelesen …"), 10], [T("Sending to ChatGPT…", "Wird an ChatGPT gesendet …"), 35], [T("Writing the summary…", "Zusammenfassung wird geschrieben …"), 80]];
        for (const [text, percent] of steps) {
          progress(text, percent);
          await wait(900);
        }
        item.hasSummary = true;
        delete notes[item.id];
        send({ type: "historyChanged" });
        return done(true, T("Summary added", "Zusammenfassung ergänzt"));
      }
      case "historyCopyTranscript":
      case "historyOpenFile":
        return done();
      case "historyDelete":
        meetings = meetings.filter((m) => m.id !== args.id);
        return done();
      case "historyRename": {
        const item = meetings.find((m) => m.id === args.id);
        item.title = args.title;
        item.id = item.id.replace(/[^\\]+\.md$/, `${args.title.replace(/[\\/:*?"<>|]/g, "")}.md`);
        send({ type: "historyChanged" });
        return done(true, null, { id: item.id });
      }
      case "historyTranscribeFile": {
        await wait(500);
        const item = { id: `C:\\Users\\Anna\\Documents\\Noforgetti\\import-${Date.now()}.md`, title: "Aufnahme vom Diktiergerät", start: ago(0),
          durationSeconds: 1260, segments: 1, excerpt: "", hasSummary: false, state: "transcribing", progress: 0, audio: [] };
        meetings.push(item);
        send({ type: "historyChanged" });
        const timer = setInterval(() => {
          item.progress = Math.min(100, item.progress + 20);
          if (item.progress >= 100) {
            clearInterval(timer);
            Object.assign(item, { state: "done", progress: null, excerpt: "Ich: Notizen zum Gespräch mit dem Vermieter. Die Heizung im zweiten Stock wird nächste Woche getauscht.", audio: audioFor(1) });
          }
          send({ type: "historyChanged" });
        }, 1500);
        return done();
      }
      case "pickTranscriptFolder":
        await wait(300);
        state.general.transcriptFolder = state.general.transcriptFolder === longPath ? "C:\\Users\\Anna\\Documents\\Noforgetti" : longPath;
        pushState();
        return done(true, null, { path: state.general.transcriptFolder });
      case "openFolder":
      case "openUrl":
      case "installUpdate":
      case "copyConsentNotice":
        return done();
      case "restartApp":
        done();
        return setTimeout(() => location.reload(), 300);
      case "resetRememberedMeetings":
        state.recording.rememberedAlways = state.recording.rememberedNever = 0;
        pushState();
        return done();
      case "deleteUnusedModels": {
        const unused = state.speech.models.filter((m) => m.installed && m.engine !== state.speech.engine);
        unused.forEach((m) => (m.installed = false));
        await wait(600);
        pushState();
        return done(true, null, { deleted: unused.length });
      }
      case "testSummaryConnection": {
        await wait(1200);
        const su = state.summary;
        if (su.provider === "Ollama") return done(false, T(`Ollama is not answering at ${su.ollamaEndpoint}. Is it running?`, `Ollama antwortet nicht unter ${su.ollamaEndpoint}. Läuft Ollama?`));
        if (su.provider === "ChatGPT" && !su.chatgpt.signedInAs) return done(false, T("Please continue with ChatGPT first.", "Bitte melde dich zuerst mit ChatGPT an."));
        if (su.api && !su.api.keyStored && !su.api.keyOptional) return done(false, T(`Enter your ${su.api.name} API key first.`, `Trage zuerst deinen API-Schlüssel von ${su.api.name} ein.`));
        return done(true, T("Works. Summaries are ready to go.", "Funktioniert. Zusammenfassungen sind startklar."));
      }
      case "setApiKey":
        apiKeys[state.summary.provider] = !!args.key?.trim();
        state.summary.api = apiState(state.summary.provider);
        pushState();
        return done();
      case "chatgptSignIn": {
        const gpt = state.summary.chatgpt;
        gpt.signingIn = true;
        pushState();
        progress(T("Finish signing in in your browser…", "Schließe die Anmeldung in deinem Browser ab …"));
        signIn = { cancelled: false };
        const mine = signIn;
        await wait(3000);
        gpt.signingIn = false;
        if (mine.cancelled) {
          pushState();
          return done(false, T("Cancelled.", "Abgebrochen."));
        }
        gpt.signedInAs = "anna-katharina.mueller-luedenscheidt@beispiel-verwaltungsgesellschaft.example";
        gpt.models = [{ value: "", label: T("Automatic", "Automatisch") }, { value: "gpt-5.5", label: "GPT-5.5" }, { value: "gpt-5.5-mini", label: "GPT-5.5 mini" }];
        pushState();
        const welcome = !welcomed;
        welcomed = true;
        return done(true, null, { account: gpt.signedInAs, welcome });
      }
      case "chatgptCancelSignIn":
        if (signIn) signIn.cancelled = true;
        return done();
      case "chatgptSignOut": {
        await wait(500);
        Object.assign(state.summary.chatgpt, { signedInAs: null, model: "", models: [{ value: "", label: T("Automatic", "Automatisch") }] });
        pushState();
        return done(true, null, { confirmed: params.get("offline") !== "1" });
      }
      case "allowBackgroundSummaries":
        state.summary.chatgpt.backgroundConsent = true;
        state.summary.auto = true;
        pushState();
        return done();
      case "checkForUpdates":
        state.app.update = { status: "checking", version: null, text: T("Checking…", "Wird geprüft …") };
        pushState();
        await wait(1500);
        state.app.update = { status: "available", version: "1.0.0", text: T("Version 1.0.0 is available. You have 0.9.0.", "Version 1.0.0 ist verfügbar. Du hast 0.9.0.") };
        pushState();
        return done();
      case "finishOnboarding":
        state.app.firstRun = false;
        pushState();
        return done();
      default:
        return done(false, `Unknown action ${name}.`);
    }
  }

  window.noforgettiMock = {
    install(receive) {
      send = (message) => setTimeout(() => receive(clone(message)), 10);
      return (message) => {
        if (message.type === "ready") pushState();
        else if (message.type === "set") onSet(message.key, message.value);
        else if (message.type === "action") onAction(message);
      };
    },
    // For trying things from the console: noforgettiMock.navigate("speech")
    navigate: (page, noteId) => send({ type: "navigate", page, noteId }),
    state,
    push: pushState,
  };
})();
