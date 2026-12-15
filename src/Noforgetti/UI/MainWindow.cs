using System.Diagnostics;
using System.Runtime.Versioning;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;
using Noforgetti.Pipeline;
using Noforgetti.Recording;
using Noforgetti.Transcription;
using NAudio.CoreAudioApi;

namespace Noforgetti.UI;

/// <summary>The pages of the main window, in navigation order.</summary>
internal enum MainPage { History, Recording, Speech, Summary, General, Privacy, About }

/// <summary>
/// The main window, laid out like the Windows 11 Settings app: navigation on the left, the
/// meeting history and one card per setting on the right. Settings apply as you change them.
/// On first run it doubles as the setup wizard.
/// </summary>
[SupportedOSPlatform("windows")]
internal sealed class MainWindow : Form
{
    private const int CardWidth = 620;

    private sealed record Choice(string Value, string Text)
    {
        public override string ToString() => Text;
    }

    private readonly AppConfig _config;
    private readonly bool _firstRun;
    private readonly System.Windows.Forms.Timer _saveTimer = new() { Interval = 700 };
    private bool _loading = true;
    private readonly UpdateService? _updates;
    private readonly List<(NavItem Nav, Panel Page)> _pages = [];
    private readonly ToggleSwitch _autoUpdate = new();
    private readonly Label _navStatus = new()
    {
        Dock = DockStyle.Bottom,
        Height = 44,
        Padding = new Padding(26, 0, 0, 14),
        TextAlign = ContentAlignment.MiddleLeft,
        Font = Theme.Small,
        Cursor = Cursors.Hand,
        BackColor = Theme.Window,
    };
    private Button _updateButton = null!;
    private SettingCard _updateCard = null!;
    private readonly Panel _pageHost = new() { Dock = DockStyle.Fill, BackColor = Theme.Window };
    private readonly FlowLayoutPanel _nav = new()
    {
        FlowDirection = FlowDirection.TopDown,
        WrapContents = false,
        Dock = DockStyle.Fill,
        BackColor = Theme.Window,
        Padding = new Padding(8, 4, 8, 8),
    };

    private string _folder;
    private readonly SettingCard _folderCard;
    private readonly ModelCard[] _sherpa;
    private readonly ChoiceCard _whisper;
    private readonly ChoiceCard[] _engines;
    private readonly Control[] _whisperOnly;
    private readonly SettingCard _languageCard;
    private readonly SettingCard _storageCard;
    private readonly SettingCard _deleteCard;

    private readonly ComboBox _whisperModel = Dropdown(250);
    private readonly ComboBox _language = Dropdown(200);
    private readonly ComboBox _playback = Dropdown(280);
    private readonly ComboBox _microphone = Dropdown(280);
    private readonly ToggleSwitch _keepAudio = new();

    // ---- When a call starts ------------------------------------------------------------------
    private readonly ToggleSwitch _indicator = new();
    private readonly ChoiceCard _askMode = new(L.T("Ask every time", "Jedes Mal fragen"), L.T("Recommended", "Empfohlen"), L.T(
        "Recording starts at once so nothing is lost, and a small card asks whether to keep it. \"Don't record\" deletes everything, even late in the call.",
        "Die Aufnahme startet sofort, damit nichts fehlt, und eine kleine Karte fragt, ob sie bleiben soll. „Nicht aufnehmen“ löscht alles, auch spät im Call."));
    private readonly ChoiceCard _alwaysMode = new(L.T("Always record", "Immer aufnehmen"), null, L.T(
        "Every detected call is recorded and transcribed.", "Jeder erkannte Call wird aufgenommen und transkribiert."));
    private readonly ChoiceCard _manualMode = new(L.T("Only when I start it", "Nur von Hand"), null, L.T(
        "Nothing is recorded automatically. Start a recording from the tray menu.", "Nichts wird automatisch aufgenommen. Eine Aufnahme startest du über das Menü am Symbol."));
    private SettingCard _rulesCard = null!;
    private Button _resetRules = null!;
    private bool _rulesReset;
    private readonly ToggleSwitch _autostart = new();
    private readonly ToggleSwitch _notifications = new();
    private readonly ToggleSwitch _consent = new();
    private readonly NumericUpDown _deleteAfterDays = Number(0, 3650);
    private readonly NumericUpDown _minimumSeconds = Number(0, 3600);
    private readonly TextBox _consentNotice = new()
    {
        Multiline = true,
        Height = 62,
        ScrollBars = ScrollBars.Vertical,
        BorderStyle = BorderStyle.FixedSingle,
        Font = Theme.Body,
    };

    public MainWindow(AppConfig config, bool firstRun, UpdateService? updates = null)
    {
        _config = config;
        _firstRun = firstRun;
        _updates = updates;
        _folder = config.Vault.Root;

        Text = firstRun ? L.T("Set up Noforgetti", "Noforgetti einrichten") : "Noforgetti";
        Font = Theme.Body;
        AutoScaleDimensions = new SizeF(96f, 96f);
        AutoScaleMode = AutoScaleMode.Dpi;
        ClientSize = new Size(940, 680);
        MinimumSize = new Size(900, 620);
        FormBorderStyle = firstRun ? FormBorderStyle.FixedSingle : FormBorderStyle.Sizable;
        MaximizeBox = !firstRun;
        MinimizeBox = !firstRun;
        StartPosition = FormStartPosition.CenterScreen;
        BackColor = Theme.Window;
        Icon = TrayIcons.App;
        TopMost = firstRun;

        // ---- Cards -------------------------------------------------------------------------
        var change = Buttons.Secondary(L.T("Change…", "Ändern…"));
        change.Click += (_, _) => BrowseFolder();
        _folderCard = new SettingCard(Theme.Glyph.Folder, L.T("Transcript folder", "Transkript-Ordner"), _folder, change);

        _languageCard = new SettingCard(Theme.Glyph.Language, L.T("Meeting language", "Sprache der Meetings"), "", _language);
        _sherpa =
        [
            new(new ChoiceCard("Parakeet", L.T("Recommended", "Empfohlen"), ""), SpeechModel.Parakeet, 4, 5, L.T(
                "Fast on any PC and never invents text. Recognises 25 European languages by itself, even when the meeting switches. On a bad line a sentence can come out in English.",
                "Schnell auf jedem PC und erfindet keinen Text. Erkennt 25 europäische Sprachen selbst, auch wenn das Meeting die Sprache wechselt. Bei schlechter Leitung kommt mal ein Satz auf Englisch.")),
            new(new ChoiceCard("Cohere Transcribe", L.T("Most accurate", "Am genauesten"), ""), SpeechModel.Cohere, 5, 2, L.T(
                "The most faithful wording, especially in German. Locked to the meeting language (14 languages), so it never switches. About 4× slower than Parakeet; needs 16 GB of RAM.",
                "Die genaueste Wortwahl, gerade auf Deutsch. Fest auf die Meeting-Sprache eingestellt (14 Sprachen), wechselt also nie. Etwa 4-mal langsamer als Parakeet, braucht 16 GB Arbeitsspeicher.")),
            new(new ChoiceCard("Canary", L.T("Language locked", "Sprache fest"), ""), SpeechModel.Canary, 4, 2, L.T(
                "Locked to German, English, Spanish or French, half the size of Cohere. Tends to smooth over unclear passages instead of leaving gaps.",
                "Fest auf Deutsch, Englisch, Spanisch oder Französisch eingestellt, halb so groß wie Cohere. Glättet undeutliche Stellen eher, statt Lücken zu lassen.")),
        ];
        _whisper = new ChoiceCard("Whisper", L.T("Graphics card", "Grafikkarte"), L.T(
            "Knows 99 languages. Quick with a graphics card, slow without. Good on clean audio; on a bad connection it can switch language or invent text.",
            "Kennt 99 Sprachen. Mit Grafikkarte schnell, ohne langsam. Gut bei sauberem Ton; bei schlechter Verbindung kann es die Sprache wechseln oder Text erfinden."));
        // One rating for both Whisper sizes; split it if Small gets its own card.
        _whisper.Ratings = (3, 3);
        _engines = [.. _sherpa.Select(entry => entry.Card), _whisper];
        foreach (var engine in _engines)
        {
            engine.SelectedChanged += (_, _) =>
            {
                if (engine.Selected)
                {
                    foreach (var other in _engines) if (other != engine) other.Selected = false;
                }
                UpdateState();
            };
        }
        _language.SelectedIndexChanged += (_, _) => UpdateState();

        var whisperHeading = Section(L.T("Whisper options", "Whisper-Optionen"));
        var modelCard = new SettingCard(Theme.Glyph.Model, L.T("Model size", "Variante"),
            L.T("Turbo is accurate, Small is quicker on a PC without a graphics card.", "Turbo ist genau, Small ist auf PCs ohne Grafikkarte schneller."), _whisperModel);
        _whisperOnly = [whisperHeading, modelCard];

        var deleteModels = Buttons.Secondary(L.T("Delete unused", "Ungenutzte löschen"));
        deleteModels.Click += (_, _) => DeleteUnusedModels();
        _storageCard = new SettingCard(Theme.Glyph.Download, L.T("Downloaded models", "Heruntergeladene Modelle"), "", deleteModels);

        _deleteCard = new SettingCard(Theme.Glyph.Delete, L.T("Delete audio automatically", "Audio automatisch löschen"),
            L.T("Older audio files are removed. 0 = never.", "Ältere Audiodateien werden entfernt. 0 = nie."),
            WithUnit(_deleteAfterDays, L.T("days", "Tage")));
        _keepAudio.CheckedChanged += (_, _) => UpdateState();

        // ---- Pages (in MainPage order) -------------------------------------------------------
        History = new HistoryPage(() => _config);
        AddCustomPage(Theme.Glyph.History, L.T("History", "Verlauf"), History);
        AddRecordingPage();

        AddPage(Theme.Glyph.Speech, L.T("Speech recognition", "Spracherkennung"),
            L.T("Step 2: the recording becomes text. This always runs on this PC, even offline; audio never leaves it.",
                "Schritt 2: Aus der Aufnahme wird Text. Das läuft immer auf diesem PC, auch offline; das Audio verlässt ihn nie."),
            [
                _languageCard,
                Section(L.T("Model", "Modell")),
                .. _engines,
                whisperHeading,
                modelCard,
                Section(L.T("Storage", "Speicher")),
                _storageCard,
                Hint(Theme.Glyph.Info, L.T(
                    "A model is downloaded once in the background when you pick it. The tray icon shows the progress.",
                    "Ein Modell wird einmalig im Hintergrund geladen, sobald du es auswählst. Den Fortschritt zeigt das Symbol im Infobereich.")),
            ]);

        AddSummaryPage();

        AddPage(Theme.Glyph.Settings, L.T("General", "Allgemein"),
            firstRun
                ? L.T("Welcome! Noforgetti notices when you take a call in Teams, Zoom, 3CX, WhatsApp and many other apps, records it and writes a transcript. Check these settings once, then it runs on its own.",
                      "Willkommen! Noforgetti merkt, wenn du in Teams, Zoom, 3CX, WhatsApp und vielen anderen Apps telefonierst, nimmt den Anruf auf und schreibt ein Transkript. Prüfe die Einstellungen einmal, danach läuft alles von selbst.")
                : null,
            Section(L.T("Where transcripts go", "Speicherort")),
            _folderCard,
            Section(L.T("Language", "Sprache")),
            LanguageCard(),
            Section(L.T("Startup and notifications", "Start und Hinweise")),
            new SettingCard(Theme.Glyph.Power, L.T("Start with Windows", "Mit Windows starten"),
                L.T("Noforgetti waits quietly in the system tray for calls.", "Noforgetti wartet unauffällig im Infobereich auf Calls."), _autostart),
            new SettingCard(Theme.Glyph.Bell, L.T("Notifications", "Benachrichtigungen"),
                L.T("Short notes when recording starts, a transcript is ready or something goes wrong.", "Kurze Hinweise bei Aufnahmestart, fertigem Transkript oder Problemen."), _notifications));

        void AddRecordingPage() => AddPage(Theme.Glyph.Microphone, L.T("Recording", "Aufnahme"),
            L.T("Step 1: during a call Noforgetti records two tracks: what you hear (the others) and your microphone (you).",
                "Schritt 1: Während eines Calls nimmt Noforgetti zwei Spuren auf: was du hörst (die anderen) und dein Mikrofon (du)."),
            Section(L.T("When a call starts", "Wenn ein Call beginnt")),
            _askMode,
            _alwaysMode,
            _manualMode,
            RulesCard(),
            new SettingCard(Theme.Glyph.Clock, L.T("Recording indicator", "Aufnahme-Anzeige"),
                L.T("A small pill in the corner with the time, stop and discard while recording.", "Eine kleine Pille in der Ecke mit Zeit, Stopp und Verwerfen, solange aufgenommen wird."), _indicator),
            Hint(Theme.Glyph.Info, L.T(
                "Detected: Teams, Zoom, Webex and GoTo, phone and chat apps such as 3CX, Phone Link, WhatsApp, Slack and RingCentral, and Teams, Google Meet, Zoom, Webex, 3CX and WhatsApp in the browser. Anything else: start the recording by hand.",
                "Erkannt werden Teams, Zoom, Webex und GoTo, Telefonie- und Chat-Apps wie 3CX, Phone Link, WhatsApp, Slack und RingCentral sowie Teams, Google Meet, Zoom, Webex, 3CX und WhatsApp im Browser. Alles andere: Aufnahme von Hand starten.")),
            Section(L.T("Devices", "Geräte")),
            new SettingCard(Theme.Glyph.Speaker, L.T("Speakers / headset", "Lautsprecher / Headset"),
                L.T("Where you hear the other participants.", "Hier hörst du die anderen Teilnehmer."), _playback),
            new SettingCard(Theme.Glyph.Microphone, L.T("Microphone", "Mikrofon"),
                L.T("Your voice.", "Deine Stimme."), _microphone),
            Section(L.T("Recordings", "Aufnahmen")),
            new SettingCard(Theme.Glyph.Clock, L.T("Ignore short recordings", "Kurze Aufnahmen ignorieren"),
                L.T("Shorter recordings are discarded, e.g. test calls.", "Kürzere Aufnahmen werden verworfen, z. B. Testanrufe."),
                WithUnit(_minimumSeconds, L.T("sec", "Sek."))),
            new SettingCard(Theme.Glyph.Audio, L.T("Keep the audio", "Audio behalten"),
                L.T("Saved as .m4a next to the transcripts, about 45 MB per hour.", "Als .m4a neben den Transkripten gespeichert, ca. 45 MB pro Stunde."), _keepAudio),
            _deleteCard,
            new SettingCard(Theme.Glyph.Folder, L.T("Recordings folder", "Aufnahme-Ordner"),
                L.T("Kept audio and recordings that are still being processed.", "Behaltenes Audio und Aufnahmen, die gerade verarbeitet werden."),
                OpenRecordingsButton()));

        Button OpenRecordingsButton()
        {
            var button = Buttons.Secondary(L.T("Open", "Öffnen"));
            // Resolved on click: the folder follows the transcript folder and the keep-audio setting.
            button.Click += (_, _) =>
            {
                var folder = string.IsNullOrWhiteSpace(_config.Recording.OutputDirectory) ? Paths.DefaultRecordingsDir : _config.Recording.OutputDirectory;
                Directory.CreateDirectory(folder);
                Process.Start(new ProcessStartInfo(folder) { UseShellExecute = true });
            };
            return button;
        }

        var privacyWarning = Hint(Theme.Glyph.Warning, L.T(
            "Only record calls when everyone on them agrees. In Germany recording without consent is a criminal offence (§ 201 StGB), and GDPR applies to customer calls.",
            "Nimm Gespräche nur mit Einverständnis aller Teilnehmer auf. Ohne Einwilligung ist das in Deutschland strafbar (§ 201 StGB), bei Kundengesprächen gilt zusätzlich die DSGVO."));
        privacyWarning.Fill = Theme.WarningSoft;
        privacyWarning.Border = Theme.WarningBorder;

        AddPage(Theme.Glyph.Shield, L.T("Privacy", "Datenschutz"),
            L.T("Recording and transcription happen on this PC.", "Aufnahme und Transkription laufen auf diesem PC."),
            privacyWarning,
            new SettingCard(Theme.Glyph.Bell, L.T("Remind me when recording starts", "Beim Aufnahmestart erinnern"),
                L.T("A notification reminds you to tell the other participants.", "Ein Hinweis erinnert dich daran, die anderen Teilnehmer zu informieren."), _consent),
            new SettingCard(Theme.Glyph.Chat, L.T("Notice for the meeting chat", "Hinweistext für den Meeting-Chat"),
                L.T("Copied by the tray menu item \"Copy consent notice\".", "Wird über „Hinweis für Teilnehmer kopieren“ im Symbolmenü kopiert."),
                _consentNotice, accessoryBelow: true),
            new SettingCard(Theme.Glyph.Lock, L.T("What goes online", "Was ins Internet geht"),
                L.T("Recordings, transcripts and settings stay on this PC. Online are only: the speech model download, a daily update check on GitHub, and, if you choose ChatGPT or Claude for summaries, the transcript sent to OpenAI or Anthropic.",
                    "Aufnahmen, Transkripte und Einstellungen bleiben auf diesem PC. Online gehen nur: der Download des Sprachmodells, die tägliche Update-Prüfung bei GitHub und, wenn du ChatGPT oder Claude für Zusammenfassungen wählst, das Transkript an OpenAI bzw. Anthropic."), null));

        _updateButton = Buttons.Secondary(L.T("Check now", "Jetzt prüfen"));
        _updateCard = new SettingCard(Theme.Glyph.Update, L.T("Updates", "Updates"), "", _updateButton);
        _updateButton.Click += async (_, _) => await OnUpdateButtonAsync();

        AddPage(Theme.Glyph.Info, L.T("About", "Info"), null,
            new SettingCard(null, $"Noforgetti {Installer.CurrentVersion}",
                L.T("Every call, written down on your own PC. Free and open source, for everyone.",
                    "Jeder Anruf, aufgeschrieben auf deinem eigenen PC. Kostenlos und Open Source, für alle."),
                OpenButton(Project.Website, L.T("Website", "Website"))),
            _updateCard,
            new SettingCard(Theme.Glyph.Bell, L.T("Check for updates automatically", "Automatisch nach Updates suchen"),
                L.T("Once a day on GitHub. No personal data is sent.", "Einmal täglich auf GitHub. Es werden keine persönlichen Daten gesendet."), _autoUpdate),
            new SettingCard(Theme.Glyph.Globe, L.T("Project website", "Projektseite"),
                L.T("Instructions, updates and bug reports on GitHub.", "Anleitung, Updates und Fehlermeldungen auf GitHub."),
                OpenButton(Installer.ProjectUrl)),
            new SettingCard(Theme.Glyph.Document, L.T("Log", "Protokoll"),
                L.T("Helps when something does not work.", "Hilft, wenn etwas nicht funktioniert."), OpenButton(Log.CurrentLogFile)),
            new SettingCard(Theme.Glyph.Settings, L.T("Settings file", "Einstellungsdatei"),
                L.T("For advanced options that are not shown here.", "Für erweiterte Optionen, die hier nicht auftauchen."), OpenButton(Paths.ConfigFile)),
            new SettingCard(null, L.T("Thanks", "Danke"),
                L.T("Based on teams-meeting-scribe by Ed Andersen. Speech recognition by NVIDIA Parakeet, Cohere Transcribe, NVIDIA Canary, SenseVoice (Tongyi Lab, Alibaba Group, FunASR Model License), Meta Omnilingual ASR (all via sherpa-onnx) and OpenAI Whisper (Whisper.net), audio by NAudio.",
                    "Basiert auf teams-meeting-scribe von Ed Andersen. Spracherkennung mit NVIDIA Parakeet, Cohere Transcribe, NVIDIA Canary, SenseVoice (Tongyi Lab, Alibaba Group, FunASR Model License), Meta Omnilingual ASR (alle über sherpa-onnx) und OpenAI Whisper (Whisper.net), Audio mit NAudio."), null));

        // ---- Frame -------------------------------------------------------------------------
        // Settings save themselves as they change; only the first-run wizard has a button.
        var save = Buttons.Primary(L.T("Start", "Los geht's"));
        save.Click += (_, _) =>
        {
            if (!SaveNow()) return;
            DialogResult = DialogResult.OK;
            Close();
        };
        if (firstRun)
        {
            AcceptButton = save;
            Shown += (_, _) => save.Focus();
        }

        var footerButtons = new FlowLayoutPanel
        {
            FlowDirection = FlowDirection.RightToLeft,
            Dock = DockStyle.Fill,
            BackColor = Theme.Window,
            Padding = new Padding(0, 14, 24, 0),
        };
        footerButtons.Controls.Add(save);

        var footer = new Panel { Dock = DockStyle.Bottom, Height = 64, BackColor = Theme.Window, Visible = firstRun };
        footer.Paint += (_, e) =>
        {
            using var pen = new Pen(Theme.CardBorder);
            e.Graphics.DrawLine(pen, 0, 0, footer.Width, 0);
        };
        footer.Controls.Add(footerButtons);

        var right = new Panel { Dock = DockStyle.Fill, BackColor = Theme.Window };
        right.Controls.Add(_pageHost);
        right.Controls.Add(footer);
        _pageHost.BringToFront();

        var brand = new Panel { Dock = DockStyle.Top, Height = 76, BackColor = Theme.Window };
        brand.Controls.Add(new PictureBox
        {
            Image = TrayIcons.DrawMark(LogicalToDeviceUnits(32)),
            SizeMode = PictureBoxSizeMode.Zoom,
            Bounds = new Rectangle(22, 24, 28, 28),
        });
        brand.Controls.Add(new Label { Text = "Noforgetti", Font = Theme.AppTitle, ForeColor = Theme.Text, AutoSize = true, Location = new Point(58, 26) });
        _navStatus.Click += (_, _) => ShowPage(_pages.Count - 1);

        var left = new Panel { Dock = DockStyle.Left, Width = 250, BackColor = Theme.Window };
        left.Controls.Add(_nav);
        left.Controls.Add(brand);
        left.Controls.Add(_navStatus);
        _nav.BringToFront();

        Controls.Add(right);
        Controls.Add(left);
        right.BringToFront();

        LoadValues(firstRun);
        UpdateState();
        RefreshUpdateStatus();
        WireAutoSave();
        _loading = false;

        _pageHost.Resize += (_, _) => FitWidth();
        FitWidth();
        ShowPage(firstRun ? MainPage.General : MainPage.History);
        if (!firstRun) History.Reload();
    }

    public HistoryPage History { get; }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        Theme.StyleWindow(this);
    }

    // ---- Summary page ------------------------------------------------------------------------
    private readonly ToggleSwitch _autoSummary = new();
    private readonly ToggleSwitch _openSummary = new();
    private ChoiceCard _ollama = null!;
    private ChoiceCard _chatGpt = null!;
    private ChoiceCard _claude = null!;
    private ChoiceCard[] _providers = [];
    private readonly TextBox _ollamaEndpoint = Field(260);
    private readonly TextBox _ollamaModel = Field(200);
    private readonly TextBox _claudeModel = Field(200);
    private readonly TextBox _claudeKey = Field(260);
    private readonly ComboBox _chatGptModel = Dropdown(260);
    private SettingCard _claudeKeyCard = null!;
    private SettingCard _chatGptAccountCard = null!;
    private Button _chatGptSignIn = null!;
    private SettingCard _testCard = null!;
    private Control[] _ollamaOnly = [];
    private Control[] _chatGptOnly = [];
    private Control[] _claudeOnly = [];
    private CancellationTokenSource? _signIn;
    private bool _chatGptModelsLoaded;

    private void AddSummaryPage()
    {
        _claudeKey.UseSystemPasswordChar = true;

        _ollama = new ChoiceCard(L.T("Local with Ollama", "Lokal mit Ollama"), L.T("Private", "Privat"), L.T(
            "Nothing leaves this PC as long as Ollama runs here. Needs Ollama (ollama.com) and a model such as qwen2.5:7b; larger models summarise better but need a strong PC.",
            "Nichts verlässt den PC, solange Ollama hier läuft. Braucht Ollama (ollama.com) und ein Modell wie qwen2.5:7b; größere Modelle fassen besser zusammen, brauchen aber einen starken PC."));
        _chatGpt = new ChoiceCard("ChatGPT", L.T("Your plan", "Dein Abo"), L.T(
            "Uses your ChatGPT plan (Go, Plus, Pro or Business) instead of an API key; no extra cost. The transcript is sent to OpenAI, so only use it when everyone in the meeting is fine with that.",
            "Nutzt dein ChatGPT-Abo (Go, Plus, Pro oder Business) statt eines API-Schlüssels, ohne Zusatzkosten. Das Transkript wird dafür an OpenAI gesendet, also nur nutzen, wenn alle im Meeting einverstanden sind."));
        _claude = new ChoiceCard("Claude (Anthropic)", L.T("API key", "API-Schlüssel"), L.T(
            "Very good summaries, also of long meetings. Needs an API key from the Claude Console; a Claude Pro or Max plan cannot be used. The transcript is sent to Anthropic.",
            "Sehr gute Zusammenfassungen, auch bei langen Meetings. Braucht einen API-Schlüssel aus der Claude Console; ein Claude-Pro- oder -Max-Abo lässt sich nicht nutzen. Das Transkript wird an Anthropic gesendet."));
        _providers = [_ollama, _chatGpt, _claude];
        foreach (var provider in _providers)
        {
            provider.SelectedChanged += (_, _) =>
            {
                if (provider.Selected)
                {
                    foreach (var other in _providers) if (other != provider) other.Selected = false;
                }
                UpdateState();
                if (provider == _chatGpt && provider.Selected)
                {
                    EnsureBackgroundConsent();
                    _ = LoadChatGptModelsAsync();
                }
            };
        }

        _autoSummary.CheckedChanged += (_, _) => EnsureBackgroundConsent();

        var ollamaHeading = Section("Ollama");
        var endpointCard = new SettingCard(Theme.Glyph.Globe, L.T("Address", "Adresse"), L.T("Where Ollama runs; usually this PC.", "Wo Ollama läuft, meist auf diesem PC."), _ollamaEndpoint);
        var ollamaModelCard = new SettingCard(Theme.Glyph.Model, L.T("Model", "Modell"), L.T("Download it once with: ollama pull <model>", "Einmalig laden mit: ollama pull <Modell>"), _ollamaModel);
        _ollamaOnly = [ollamaHeading, endpointCard, ollamaModelCard];

        // Labels follow OpenAI's Sign in with ChatGPT guidelines.
        _chatGptSignIn = Buttons.Primary(L.T("Continue with ChatGPT", "Weiter mit ChatGPT"));
        _chatGptSignIn.Click += async (_, _) => await SignInOrOutAsync();
        var manageUsage = Buttons.Secondary(L.T("Manage usage", "Nutzung verwalten"));
        manageUsage.Click += (_, _) => Process.Start(new ProcessStartInfo(Summaries.ChatGptAccount.UsageUrl) { UseShellExecute = true });
        var accountButtons = new FlowLayoutPanel { AutoSize = true, AutoSizeMode = AutoSizeMode.GrowAndShrink, WrapContents = false, Margin = Padding.Empty };
        manageUsage.Margin = new Padding(0, 0, 8, 0);
        accountButtons.Controls.AddRange([manageUsage, _chatGptSignIn]);

        var chatGptHeading = Section(L.T("Use your ChatGPT plan", "Dein ChatGPT-Abo nutzen"));
        _chatGptAccountCard = new SettingCard(Theme.Glyph.Lock, "", "", accountButtons);
        var chatGptModelCard = new SettingCard(Theme.Glyph.Model, L.T("Model", "Modell"),
            L.T("The models your plan offers. Automatic takes the first one.", "Die Modelle, die dein Abo anbietet. Automatisch nimmt das erste."), _chatGptModel);
        _chatGptOnly = [chatGptHeading, _chatGptAccountCard, chatGptModelCard];

        var claudeHeading = Section("Claude");
        _claudeKeyCard = new SettingCard(Theme.Glyph.Lock, L.T("API key", "API-Schlüssel"), "", _claudeKey);
        var claudeModelCard = new SettingCard(Theme.Glyph.Model, L.T("Model", "Modell"), L.T("claude-opus-5-5 unless you have a reason to change it.", "claude-opus-5-5, außer du hast einen Grund für ein anderes."), _claudeModel);
        _claudeOnly = [claudeHeading, _claudeKeyCard, claudeModelCard];

        var test = Buttons.Secondary(L.T("Test connection", "Verbindung testen"));
        _testCard = new SettingCard(Theme.Glyph.Check, L.T("Check the setup", "Einrichtung prüfen"), L.T("Sends no transcript.", "Sendet kein Transkript."), test);
        test.Click += async (_, _) =>
        {
            SaveNow();
            test.Enabled = false;
            _testCard.Description = L.T("Testing…", "Wird geprüft…");
            try
            {
                var error = await new Summaries.SummaryService(_config.Summary).TestConnectionAsync(CancellationToken.None);
                _testCard.Description = error ?? L.T("Works. Summaries are ready to go.", "Funktioniert. Zusammenfassungen sind startklar.");
            }
            catch (Exception ex)
            {
                _testCard.Description = ex.Message;
            }
            finally
            {
                test.Enabled = true;
            }
        };

        AddPage(Theme.Glyph.Sparkle, L.T("Summary", "Zusammenfassung"),
            L.T("Step 3, optional: a short summary with decisions, action items and open questions at the top of the note. You choose where it is made: on this PC, with your ChatGPT plan or with Claude.",
                "Schritt 3, optional: eine kurze Zusammenfassung mit Entscheidungen, Aufgaben und offenen Fragen oben in der Notiz. Du wählst, wo sie entsteht: auf diesem PC, mit deinem ChatGPT-Abo oder mit Claude."),
            new SettingCard(Theme.Glyph.Sparkle, L.T("Summarise every meeting automatically", "Jedes Meeting automatisch zusammenfassen"),
                L.T("Otherwise use \"Summarise\" in the history.", "Sonst über „Zusammenfassen“ im Verlauf."), _autoSummary),
            new SettingCard(Theme.Glyph.OpenFile, L.T("Open the summary when it is ready", "Fertige Zusammenfassung automatisch öffnen"),
                L.T("Opens the note in your default editor for .md files.", "Öffnet die Notiz in deinem Standard-Editor für .md-Dateien."), _openSummary),
            Section(L.T("Where summaries are made", "Wo zusammengefasst wird")),
            _ollama,
            _chatGpt,
            _claude,
            ollamaHeading, endpointCard, ollamaModelCard,
            chatGptHeading, _chatGptAccountCard, chatGptModelCard,
            claudeHeading, _claudeKeyCard, claudeModelCard,
            _testCard);

        History.Summarize = async (entry, progress) =>
        {
            await new Summaries.SummaryService(_config.Summary).SummarizeAsync(entry.NotePath, progress, CancellationToken.None);
            if (_config.Summary.OpenWhenDone) Editor.Open(entry.NotePath);
        };
    }

    private void LoadSummaryValues()
    {
        var summary = _config.Summary;
        _autoSummary.Checked = summary.AutoSummarize;
        _openSummary.Checked = summary.OpenWhenDone;
        _chatGpt.Selected = summary.Provider.Equals("ChatGPT", StringComparison.OrdinalIgnoreCase);
        _claude.Selected = summary.Provider.Equals("Claude", StringComparison.OrdinalIgnoreCase);
        _ollama.Selected = !_chatGpt.Selected && !_claude.Selected;
        _ollamaEndpoint.Text = summary.OllamaEndpoint;
        _ollamaModel.Text = summary.OllamaModel;
        _claudeModel.Text = summary.ClaudeModel;
        Fill(_chatGptModel, summary.ChatGptModel, new Choice("", L.T("Automatic", "Automatisch")));
        ShowKeyState();
        ShowChatGptAccount();
    }

    private void ShowKeyState()
    {
        var stored = !string.IsNullOrEmpty(_config.Summary.ClaudeApiKeyProtected);
        _claudeKey.PlaceholderText = stored ? L.T("Saved (type to replace)", "Gespeichert (zum Ersetzen neu eingeben)") : "sk-ant-…";
        _claudeKeyCard.Description = stored
            ? L.T("Stored encrypted for your Windows user only.", "Verschlüsselt nur für deinen Windows-Benutzer gespeichert.")
            : L.T("Leave empty to use ANTHROPIC_API_KEY or an \"ant auth login\" sign-in.", "Leer lassen, um ANTHROPIC_API_KEY oder eine Anmeldung per „ant auth login“ zu nutzen.");
    }

    private void SaveSummaryValues()
    {
        var summary = _config.Summary;
        summary.AutoSummarize = _autoSummary.Checked;
        summary.OpenWhenDone = _openSummary.Checked;
        summary.Provider = _chatGpt.Selected ? "ChatGPT" : _claude.Selected ? "Claude" : "Ollama";
        summary.ChatGptModel = Selected(_chatGptModel);
        if (!string.IsNullOrWhiteSpace(_ollamaEndpoint.Text)) summary.OllamaEndpoint = _ollamaEndpoint.Text.Trim();
        if (!string.IsNullOrWhiteSpace(_ollamaModel.Text)) summary.OllamaModel = _ollamaModel.Text.Trim();
        if (!string.IsNullOrWhiteSpace(_claudeModel.Text)) summary.ClaudeModel = _claudeModel.Text.Trim();

        if (!string.IsNullOrWhiteSpace(_claudeKey.Text))
        {
            summary.ClaudeApiKeyProtected = SecretStore.Protect(_claudeKey.Text.Trim());
            _claudeKey.Text = "";
            ShowKeyState();
        }
    }

    private void ShowChatGptAccount()
    {
        var account = Summaries.ChatGptAccount.SignedInAs;
        _chatGptAccountCard.Title = account is null
            ? L.T("Not signed in", "Nicht angemeldet")
            : L.T($"Signed in as {account}", $"Angemeldet als {account}");
        if (_signIn is null)
        {
            _chatGptAccountCard.Description = account is null
                ? L.T("Complete summaries with the usage included in your ChatGPT plan. You sign in on chatgpt.com; Noforgetti never sees your password.",
                      "Zusammenfassungen laufen über die Nutzung, die in deinem ChatGPT-Abo enthalten ist. Du meldest dich auf chatgpt.com an; Noforgetti sieht dein Passwort nie.")
                : L.T("Using ChatGPT plan. Usage counts towards your plan's limits.", "Nutzt dein ChatGPT-Abo. Die Nutzung zählt zu den Limits deines Abos.");
            _chatGptSignIn.Text = account is null ? L.T("Continue with ChatGPT", "Weiter mit ChatGPT") : L.T("Sign out", "Abmelden");
        }

        _chatGptModel.Enabled = account is not null;
    }

    private async Task SignInOrOutAsync()
    {
        if (_signIn is not null)
        {
            _signIn.Cancel(); // Second click while waiting for the browser = cancel.
            return;
        }

        if (Summaries.ChatGptAccount.SignedInAs is not null)
        {
            _chatGptSignIn.Enabled = false;
            var confirmed = await Summaries.ChatGptAccount.SignOutAsync(CancellationToken.None);
            _chatGptSignIn.Enabled = true;
            _chatGptModelsLoaded = false;
            ShowChatGptAccount();
            if (!confirmed)
            {
                _chatGptAccountCard.Description = L.T(
                    "Signed out on this PC, but OpenAI could not confirm it (offline?). To be sure, disconnect Noforgetti in your ChatGPT settings.",
                    "Auf diesem PC abgemeldet, aber OpenAI hat es nicht bestätigt (offline?). Trenne Noforgetti zur Sicherheit in deinen ChatGPT-Einstellungen.");
            }
            return;
        }

        _signIn = new CancellationTokenSource();
        _chatGptSignIn.Text = L.T("Cancel", "Abbrechen");
        _chatGptAccountCard.Description = L.T("Finish signing in in your browser…", "Schließe die Anmeldung in deinem Browser ab …");
        try
        {
            await Summaries.ChatGptAccount.SignInAsync(_signIn.Token);
            _signIn.Dispose();
            _signIn = null;
            ShowChatGptAccount();
            Activate();

            if (Summaries.ChatGptAccount.TakeWelcome())
            {
                TaskDialog.ShowDialog(this, new TaskDialogPage
                {
                    Caption = "Noforgetti",
                    Heading = L.T("You're using your ChatGPT plan", "Du nutzt dein ChatGPT-Abo"),
                    Text = L.T("Summaries in Noforgetti use your ChatGPT plan. Manage usage in your ChatGPT settings.",
                               "Zusammenfassungen in Noforgetti nutzen dein ChatGPT-Abo. Die Nutzung verwaltest du in deinen ChatGPT-Einstellungen."),
                    Icon = TaskDialogIcon.Information,
                    Buttons = { new TaskDialogButton(L.T("Got it", "Verstanden")) },
                });
            }

            await LoadChatGptModelsAsync();
        }
        catch (Exception ex) when (ex is InvalidOperationException or OperationCanceledException)
        {
            _signIn?.Dispose();
            _signIn = null;
            ShowChatGptAccount();
            _chatGptAccountCard.Description = ex is OperationCanceledException ? L.T("Sign-in cancelled.", "Anmeldung abgebrochen.") : ex.Message;
        }
    }

    /// <summary>Fills the model list once per window from the models the plan offers.</summary>
    private async Task LoadChatGptModelsAsync()
    {
        if (_chatGptModelsLoaded || Summaries.ChatGptAccount.SignedInAs is null) return;
        _chatGptModelsLoaded = true;
        try
        {
            var models = await Summaries.ChatGptSummarizer.ListModelsAsync(CancellationToken.None);
            var current = Selected(_chatGptModel);
            _chatGptModel.Items.Clear();
            Fill(_chatGptModel, current,
                [new Choice("", L.T("Automatic", "Automatisch")), .. models.Select(model => new Choice(model.Slug, model.Name))]);
        }
        catch (InvalidOperationException ex)
        {
            // Not fatal: summaries fall back to the first model; show why the list is missing.
            _chatGptModelsLoaded = false;
            ShowChatGptAccount();
            _chatGptAccountCard.Description = ex.Message;
        }
    }

    /// <summary>
    /// OpenAI's terms require express consent before an app uses the ChatGPT plan in the background,
    /// which is what automatic summaries do. Asked once, when both are switched on.
    /// </summary>
    private void EnsureBackgroundConsent()
    {
        if (!Visible || !_autoSummary.Checked || !_chatGpt.Selected || _config.Summary.ChatGptBackgroundConsent) return;

        var allow = new TaskDialogButton(L.T("Allow", "Erlauben"));
        var answer = TaskDialog.ShowDialog(this, new TaskDialogPage
        {
            Caption = "Noforgetti",
            Heading = L.T("Summarise automatically with your ChatGPT plan?", "Automatisch mit deinem ChatGPT-Abo zusammenfassen?"),
            Text = L.T("After every meeting Noforgetti sends the transcript to OpenAI in the background and summarises it with your ChatGPT plan. This counts towards your plan's usage limits. You can switch it off here at any time.",
                       "Nach jedem Meeting sendet Noforgetti das Transkript im Hintergrund an OpenAI und fasst es mit deinem ChatGPT-Abo zusammen. Das zählt zu den Nutzungslimits deines Abos. Du kannst es hier jederzeit wieder abschalten."),
            Icon = TaskDialogIcon.Information,
            Buttons = { allow, TaskDialogButton.Cancel },
        });

        if (answer == allow)
        {
            _config.Summary.ChatGptBackgroundConsent = true;
            SaveNow();
        }
        else
        {
            _autoSummary.Checked = false;
        }
    }

    private static TextBox Field(int width) => new() { Width = width, Font = Theme.Body };

    // ---- Speech models -----------------------------------------------------------------------
    private sealed record ModelCard(ChoiceCard Card, SpeechModel Model, int Accuracy, int Speed, string Text);

    private static readonly string[] MeetingLanguages = ["de", "en", "fr", "es", "it", "nl", "pl", "pt"];

    private static string LanguageName(string code)
    {
        var name = System.Globalization.CultureInfo.GetCultureInfo(code).NativeName;
        return char.ToUpper(name[0], System.Globalization.CultureInfo.CurrentCulture) + name[1..];
    }

    private SpeechModel? SelectedSherpa => _sherpa.FirstOrDefault(entry => entry.Card.Selected)?.Model;

    private static string FormatSize(long megabytes) => megabytes >= 1000 ? $"{megabytes / 1000.0:0.0} GB" : $"{megabytes} MB";

    private void UpdateModelState()
    {
        foreach (var entry in _sherpa)
        {
            var state = entry.Model.IsInstalled ? L.T("downloaded", "geladen") : L.T("downloaded when picked", "wird bei Auswahl geladen");
            entry.Card.Description = $"{entry.Text}{Environment.NewLine}{FormatSize(entry.Model.SizeMb)} · {state}";
            entry.Card.Ratings = (entry.Accuracy, entry.Speed);
        }

        var code = Selected(_language);
        var model = SelectedSherpa;
        _languageCard.Description = model switch
        {
            { DetectsLanguage: true } => L.T($"{model.Name} recognises the language by itself and ignores this setting.",
                                             $"{model.Name} erkennt die Sprache selbst und braucht diese Einstellung nicht."),
            not null when model.LanguageFor(code) != code =>
                L.T($"{model.Name} needs a fixed language it knows, so it uses {LanguageName(model.LanguageFor(code))}.",
                    $"{model.Name} braucht eine feste Sprache, die es kennt, und nutzt deshalb {LanguageName(model.LanguageFor(code))}."),
            _ when code == "auto" => L.T("Whisper detects the language. Setting it is more reliable.", "Whisper erkennt die Sprache. Fest eingestellt ist es zuverlässiger."),
            _ => L.T("Everything is written in this language.", "Alles wird in dieser Sprache geschrieben."),
        };

        var (count, megabytes) = UnusedModels().Aggregate((Count: 0, Mb: 0L), (sum, path) => (sum.Count + 1, sum.Mb + SizeOf(path) / 1_000_000));
        _storageCard.Description = count == 0
            ? L.T("Only the model in use is on this PC.", "Auf diesem PC liegt nur das Modell, das gerade genutzt wird.")
            : L.T($"{count} unused, {FormatSize(megabytes)}. Deleted models are downloaded again if you pick them.",
                  $"{count} ungenutzt, {FormatSize(megabytes)}. Gelöschte Modelle werden neu geladen, wenn du sie wieder auswählst.");
    }

    /// <summary>Everything in the model folder that the selected engine does not need.</summary>
    private List<string> UnusedModels()
    {
        if (!Directory.Exists(Paths.ModelDir)) return [];

        var keep = new HashSet<string>(StringComparer.OrdinalIgnoreCase) { Path.Combine(Paths.ModelDir, "silero_vad.onnx") };
        keep.Add(SelectedSherpa?.Dir ?? WhisperTranscriber.ModelPath(Selected(_whisperModel)));

        return [.. Directory.EnumerateFileSystemEntries(Paths.ModelDir).Where(path => !keep.Contains(path))];
    }

    private static long SizeOf(string path) => Directory.Exists(path)
        ? new DirectoryInfo(path).EnumerateFiles("*", SearchOption.AllDirectories).Sum(file => file.Length)
        : new FileInfo(path).Length;

    private void DeleteUnusedModels()
    {
        var unused = UnusedModels();
        if (unused.Count == 0) return;

        var answer = MessageBox.Show(this,
            L.T($"Delete {unused.Count} unused speech model files? They are downloaded again when you pick them.",
                $"{unused.Count} ungenutzte Sprachmodelle löschen? Sie werden neu geladen, wenn du sie wieder auswählst."),
            "Noforgetti", MessageBoxButtons.OKCancel, MessageBoxIcon.Question);
        if (answer != DialogResult.OK) return;

        foreach (var path in unused)
        {
            try
            {
                if (Directory.Exists(path)) Directory.Delete(path, recursive: true);
                else File.Delete(path);
                Log.Info($"Deleted unused model: {path}");
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                // Still loaded by a meeting that is being transcribed; it goes next time.
                Log.Warn($"Could not delete {path}: {ex.Message}");
            }
        }

        UpdateModelState();
    }

    // ---- Remembered meetings ------------------------------------------------------------------
    private SettingCard RulesCard()
    {
        _resetRules = Buttons.Secondary(L.T("Reset", "Zurücksetzen"));
        _resetRules.Click += (_, _) =>
        {
            _rulesReset = true;
            ShowRules(0, 0);
            SaveNow();
        };
        _rulesCard = new SettingCard(Theme.Glyph.History, L.T("Remembered meetings", "Gemerkte Termine"), "", _resetRules);
        return _rulesCard;
    }

    private void ShowRules(int always, int never)
    {
        _rulesCard.Description = always + never == 0
            ? L.T("None yet. Tick \"Don't ask again\" on the card to remember a recurring meeting.",
                  "Noch keine. Hake auf der Karte „nicht mehr fragen“ an, um einen wiederkehrenden Termin zu merken.")
            : L.T($"Always record: {always} · Never record: {never}", $"Immer aufnehmen: {always} · Nie aufnehmen: {never}");
        _resetRules.Enabled = always + never > 0;
    }

    // ---- App language ------------------------------------------------------------------------
    private readonly ComboBox _uiLanguage = Dropdown(220);
    private Button _restart = null!;

    private SettingCard LanguageCard()
    {
        Fill(_uiLanguage, _config.UiLanguage,
            new Choice("auto", L.T("Automatic (Windows)", "Automatisch (Windows)")),
            new Choice("de", "Deutsch"),
            new Choice("en", "English"));
        var languageAtStart = Selected(_uiLanguage);

        _restart = Buttons.Secondary(L.T("Restart now", "Jetzt neu starten"));
        _restart.Visible = false;
        _restart.Margin = new Padding(0, 0, 8, 0);
        _restart.Click += (_, _) =>
        {
            SaveNow();
            RestartRequested?.Invoke();
        };
        // The first-run window has nobody to restart the app; the choice applies at the next start.
        _uiLanguage.SelectedIndexChanged += (_, _) => _restart.Visible = Selected(_uiLanguage) != languageAtStart && RestartRequested is not null;

        var accessory = new FlowLayoutPanel { AutoSize = true, AutoSizeMode = AutoSizeMode.GrowAndShrink, WrapContents = false, Margin = Padding.Empty };
        accessory.Controls.AddRange([_restart, _uiLanguage]);

        return new SettingCard(Theme.Glyph.Language, L.T("App language", "Sprache der App"),
            L.T("Menus, windows and new notes. Takes effect after a restart.", "Menüs, Fenster und neue Notizen. Gilt nach einem Neustart."), accessory);
    }

    /// <summary>Raised after settings were written to disk; the tray then applies them.</summary>
    public event Action? ConfigSaved;

    public event Action? InstallUpdateRequested;

    public event Action? RestartRequested;

    public void ShowPage(MainPage page) => ShowPage((int)page);

    /// <summary>Cards follow the window width, within limits that keep lines readable.</summary>
    private void FitWidth()
    {
        var width = Math.Clamp(_pageHost.ClientSize.Width - LogicalToDeviceUnits(80), LogicalToDeviceUnits(CardWidth), LogicalToDeviceUnits(980));
        foreach (var (_, page) in _pages)
        {
            if (page.Controls.Count == 0 || page.Controls[0] is not FlowLayoutPanel flow) continue;
            foreach (Control control in flow.Controls)
            {
                if (control is Card) control.Width = width;
                else if (control is Label label && label.Font != Theme.PageTitle) label.MaximumSize = new Size(width, 0);
            }
        }

        History.SetCardWidth(width);
    }

    private void WireAutoSave()
    {
        _saveTimer.Tick += (_, _) =>
        {
            _saveTimer.Stop();
            SaveNow();
        };

        void Changed(object? sender, EventArgs e)
        {
            if (_loading || _firstRun) return;
            _saveTimer.Stop();
            _saveTimer.Start();
        }

        foreach (var toggle in new[] { _keepAudio, _autostart, _notifications, _consent, _autoUpdate, _indicator }) toggle.CheckedChanged += Changed;
        ChoiceCard[] modes = [_askMode, _alwaysMode, _manualMode];
        foreach (var modeCard in modes)
        {
            modeCard.SelectedChanged += (_, _) =>
            {
                if (modeCard.Selected) foreach (var other in modes) if (other != modeCard) other.Selected = false;
            };
            modeCard.SelectedChanged += Changed;
        }
        foreach (var box in new[] { _whisperModel, _language, _playback, _microphone }) box.SelectedIndexChanged += Changed;
        _deleteAfterDays.ValueChanged += Changed;
        _minimumSeconds.ValueChanged += Changed;
        _consentNotice.TextChanged += Changed;
        foreach (var engine in _engines) engine.SelectedChanged += Changed;
        _autoSummary.CheckedChanged += Changed;
        _openSummary.CheckedChanged += Changed;
        _uiLanguage.SelectedIndexChanged += Changed;
        foreach (var provider in _providers) provider.SelectedChanged += Changed;
        _chatGptModel.SelectedIndexChanged += Changed;
        foreach (var field in new[] { _ollamaEndpoint, _ollamaModel, _claudeModel, _claudeKey }) field.TextChanged += Changed;
        _folderChanged = () => Changed(null, EventArgs.Empty);
    }

    private Action? _folderChanged;

    protected override void OnFormClosing(FormClosingEventArgs e)
    {
        if (_saveTimer.Enabled)
        {
            _saveTimer.Stop();
            SaveNow();
        }

        base.OnFormClosing(e);
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing) _saveTimer.Dispose();
        base.Dispose(disposing);
    }

    internal int PageCount => _pages.Count;

    internal void ShowPage(int index)
    {
        for (var i = 0; i < _pages.Count; i++)
        {
            _pages[i].Nav.Selected = i == index;
            _pages[i].Page.Visible = i == index;
        }
    }

    private void AddCustomPage(string glyph, string title, Control content)
    {
        var page = new Panel { Dock = DockStyle.Fill, BackColor = Theme.Window, Visible = false };
        page.Controls.Add(content);
        _pageHost.Controls.Add(page);
        AddNav(glyph, title, page);
    }

    private void AddNav(string glyph, string title, Panel page)
    {
        var nav = new NavItem(glyph, title) { Width = 230, Margin = new Padding(0, 0, 0, 2) };
        var index = _pages.Count;
        nav.Click += (_, _) => ShowPage(index);
        _nav.Controls.Add(nav);
        _pages.Add((nav, page));
    }

    private void AddPage(string glyph, string title, string? intro, params Control[] content)
    {
        var flow = new FlowLayoutPanel
        {
            FlowDirection = FlowDirection.TopDown,
            WrapContents = false,
            AutoSize = true,
            AutoSizeMode = AutoSizeMode.GrowAndShrink,
            BackColor = Theme.Window,
            Location = new Point(28, 20),
            Padding = new Padding(0, 0, 0, 24),
        };

        flow.Controls.Add(new Label
        {
            Text = title,
            Font = Theme.PageTitle,
            ForeColor = Theme.Text,
            AutoSize = true,
            Margin = new Padding(0, 0, 0, intro is null ? 18 : 6),
        });

        if (intro is not null)
        {
            flow.Controls.Add(new Label
            {
                Text = intro,
                ForeColor = Theme.Subtle,
                AutoSize = true,
                MaximumSize = new Size(CardWidth, 0),
                Margin = new Padding(0, 0, 0, 18),
            });
        }

        foreach (var control in content)
        {
            if (control is Card) control.Width = CardWidth;
            flow.Controls.Add(control);
        }

        var page = new Panel { Dock = DockStyle.Fill, AutoScroll = true, BackColor = Theme.Window, Visible = false };
        page.Controls.Add(flow);
        _pageHost.Controls.Add(page);
        AddNav(glyph, title, page);
    }

    private void LoadValues(bool firstRun)
    {
        var current = _config.Transcription.Sherpa;
        foreach (var entry in _sherpa) entry.Card.Selected = entry.Model == current;
        _whisper.Selected = current is null;

        Fill(_whisperModel, _config.Transcription.Model,
            new Choice("LargeV3Turbo", "Large V3 Turbo · 1,5 GB"),
            new Choice("Small", "Small · 466 MB"));

        Fill(_language, _config.Transcription.Language,
            [.. MeetingLanguages.Select(code => new Choice(code, LanguageName(code))),
             new Choice("auto", L.T("Detect automatically", "Automatisch erkennen"))]);

        var standard = new Choice("", L.T("Windows default", "Windows-Standard"));
        Fill(_playback, _config.Recording.SystemAudioDeviceName,
            [standard, .. DeviceLocator.ListDevices(DataFlow.Render).Select(name => new Choice(name, name))]);
        Fill(_microphone, _config.Recording.MicrophoneDeviceName,
            [standard, .. DeviceLocator.ListDevices(DataFlow.Capture).Select(name => new Choice(name, name))]);

        _keepAudio.Checked = _config.Recording.KeepAudioFiles;
        _indicator.Checked = _config.Recording.ShowRecordingIndicator;
        var mode = _config.Recording.StartMode;
        _alwaysMode.Selected = mode.Equals("Always", StringComparison.OrdinalIgnoreCase);
        _manualMode.Selected = mode.Equals("Manual", StringComparison.OrdinalIgnoreCase);
        _askMode.Selected = !_alwaysMode.Selected && !_manualMode.Selected;
        ShowRules(_config.Recording.AlwaysRecordTitles.Count, _config.Recording.NeverRecordTitles.Count);
        _deleteAfterDays.Value = Math.Clamp(_config.Recording.DeleteAudioAfterDays, 0, 3650);
        _minimumSeconds.Value = Math.Clamp(_config.Recording.MinimumMeetingSeconds, 0, 3600);
        _autostart.Checked = firstRun || StartupRegistration.IsEnabled;
        _notifications.Checked = _config.ShowNotifications;
        _consent.Checked = _config.Privacy.ShowConsentReminder;
        _consentNotice.Text = _config.Privacy.ConsentNotice;
        _autoUpdate.Checked = _config.Updates.CheckAutomatically;
        LoadSummaryValues();
    }

    private async Task OnUpdateButtonAsync()
    {
        if (_updates is null) return;

        if (_updates.Available is not null)
        {
            SaveNow();
            InstallUpdateRequested?.Invoke();
            return;
        }

        _updateButton.Enabled = false;
        _updateButton.Text = L.T("Checking…", "Prüfe…");
        try
        {
            await _updates.CheckNowAsync(CancellationToken.None);
            RefreshUpdateStatus();
        }
        catch (Exception ex)
        {
            RefreshUpdateStatus();
            _updateCard.Description = L.T($"Could not check: {ex.Message}", $"Prüfung fehlgeschlagen: {ex.Message}");
        }
    }

    private void RefreshUpdateStatus()
    {
        var current = UpdateService.Current;
        var available = _updates?.Available;
        var checkedAt = _updates?.LastChecked;

        _updateCard.Description = available is not null
            ? L.T($"Version {available.Version} is available. You have {current}.", $"Version {available.Version} ist verfügbar. Du hast {current}.")
            : checkedAt is { } time
                ? L.T($"You have the latest version ({current}). Checked at {time:HH:mm}.", $"Du hast die neueste Version ({current}). Geprüft um {time:HH:mm}.")
                : L.T($"Version {current}. Not checked yet.", $"Version {current}. Noch nicht geprüft.");

        _updateButton.Enabled = _updates is not null;
        _updateButton.Text = available is not null ? L.T("Install", "Installieren") : L.T("Check now", "Jetzt prüfen");
        _updateButton.BackColor = available is not null ? Theme.Primary : Theme.Card;
        _updateButton.ForeColor = available is not null ? Theme.PrimaryText : Theme.Text;
        _updateButton.FlatAppearance.BorderColor = available is not null ? Theme.Primary : Theme.CardBorder;
        _updateButton.FlatAppearance.MouseOverBackColor = available is not null ? Theme.PrimaryHover : Theme.ButtonHover;

        // Like the status line at the bottom of the Handy app.
        _navStatus.Text = available is not null
            ? "●  " + L.T($"Update {available.Version} available", $"Update {available.Version} verfügbar")
            : checkedAt is not null
                ? "●  " + L.T($"Up to date · v{current}", $"Aktuell · v{current}")
                : $"v{current}";
        _navStatus.ForeColor = available is not null ? Theme.AccentForeground : Theme.Subtle;
    }

    private void UpdateState()
    {
        foreach (var control in _whisperOnly) control.Visible = _whisper.Selected;
        UpdateModelState();
        foreach (var control in _ollamaOnly) control.Visible = _ollama?.Selected == true;
        foreach (var control in _claudeOnly) control.Visible = _claude?.Selected == true;
        foreach (var control in _chatGptOnly) control.Visible = _chatGpt?.Selected == true;
        _deleteCard.Enabled = _keepAudio.Checked;
    }

    /// <summary>Writes the settings to disk and tells the tray. False when the folder is unusable.</summary>
    private bool SaveNow()
    {
        try
        {
            if (string.IsNullOrWhiteSpace(_folder)) throw new ArgumentException(L.T("Please choose a transcript folder.", "Bitte wähle einen Transkript-Ordner."));
            Directory.CreateDirectory(_folder);
        }
        catch (Exception ex)
        {
            ShowPage(MainPage.General);
            MessageBox.Show(this, ex.Message, Text, MessageBoxButtons.OK, MessageBoxIcon.Warning);
            return false;
        }

        _config.Vault.Root = _folder;
        _config.Transcription.Engine = SelectedSherpa?.Engine ?? "Whisper";
        _config.Transcription.Model = Selected(_whisperModel);
        _config.Transcription.Language = Selected(_language);
        _config.Recording.SystemAudioDeviceName = Selected(_playback);
        _config.Recording.MicrophoneDeviceName = Selected(_microphone);
        _config.Recording.KeepAudioFiles = _keepAudio.Checked;
        _config.Recording.ShowRecordingIndicator = _indicator.Checked;
        _config.Recording.StartMode = _alwaysMode.Selected ? "Always" : _manualMode.Selected ? "Manual" : "Ask";

        // The call card adds titles while this window may be open; keep the lists on disk unless reset here.
        if (_rulesReset)
        {
            _config.Recording.AlwaysRecordTitles = [];
            _config.Recording.NeverRecordTitles = [];
            _rulesReset = false;
        }
        else if (ConfigStore.Exists)
        {
            var onDisk = ConfigStore.Load().Recording;
            _config.Recording.AlwaysRecordTitles = onDisk.AlwaysRecordTitles;
            _config.Recording.NeverRecordTitles = onDisk.NeverRecordTitles;
        }
        _config.Recording.DeleteAudioAfterDays = (int)_deleteAfterDays.Value;
        _config.Recording.MinimumMeetingSeconds = (int)_minimumSeconds.Value;
        _config.ShowNotifications = _notifications.Checked;
        _config.Privacy.ShowConsentReminder = _consent.Checked;
        _config.Updates.CheckAutomatically = _autoUpdate.Checked;
        if (!string.IsNullOrWhiteSpace(_consentNotice.Text)) _config.Privacy.ConsentNotice = _consentNotice.Text.Trim();

        // Kept audio belongs next to the transcripts, not hidden in AppData.
        if (_keepAudio.Checked && string.IsNullOrWhiteSpace(_config.Recording.OutputDirectory))
        {
            _config.Recording.OutputDirectory = Path.Combine(_folder, "Audio");
        }

        SaveSummaryValues();
        _config.UiLanguage = Selected(_uiLanguage);
        if (_autostart.Checked != StartupRegistration.IsEnabled) StartupRegistration.Set(_autostart.Checked);
        ConfigStore.Save(_config);
        ConfigSaved?.Invoke();
        return true;
    }

    private void BrowseFolder()
    {
        using var dialog = new FolderBrowserDialog
        {
            Description = L.T("Where should transcripts be saved?", "Wo sollen die Transkripte gespeichert werden?"),
            UseDescriptionForTitle = true,
            SelectedPath = Directory.Exists(_folder) ? _folder : Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments),
        };

        if (dialog.ShowDialog(this) != DialogResult.OK) return;
        _folder = dialog.SelectedPath;
        _folderCard.Description = _folder;
        _folderChanged?.Invoke();
    }

    private static Label Section(string text) => new()
    {
        Text = text,
        Font = Theme.Heading,
        ForeColor = Theme.Text,
        AutoSize = true,
        Margin = new Padding(2, 16, 0, 8),
    };

    private static SettingCard Hint(string glyph, string text) =>
        new(glyph, text, null, null) { Fill = Theme.NavSelected, Border = Theme.CardBorder, Margin = new Padding(0, 12, 0, 4) };

    private static Button OpenButton(string target, string? text = null)
    {
        var button = Buttons.Secondary(text ?? L.T("Open", "Öffnen"));
        button.Click += (_, _) =>
        {
            try
            {
                Process.Start(new ProcessStartInfo(target) { UseShellExecute = true });
            }
            catch (Exception ex)
            {
                Log.Warn($"Could not open '{target}': {ex.Message}");
            }
        };
        return button;
    }

    /// <summary>A number box with its unit, sized up front so the card can lay itself out.</summary>
    private static FlowLayoutPanel WithUnit(NumericUpDown number, string unit)
    {
        var panel = new FlowLayoutPanel { AutoSize = true, WrapContents = false, Margin = Padding.Empty, BackColor = Theme.Card };
        panel.Controls.Add(number);
        panel.Controls.Add(new Label { Text = unit, AutoSize = true, ForeColor = Theme.Subtle, Margin = new Padding(6, 6, 0, 0) });
        panel.Size = panel.PreferredSize;
        return panel;
    }

    private static void Fill(ComboBox box, string current, params Choice[] choices)
    {
        box.Items.AddRange(choices);

        var match = choices.FirstOrDefault(c => c.Value.Equals(current, StringComparison.OrdinalIgnoreCase));
        if (match is null && !string.IsNullOrEmpty(current))
        {
            // A device that is unplugged right now, or a hand-edited value: keep it selectable.
            match = new Choice(current, current);
            box.Items.Add(match);
        }

        box.SelectedItem = match ?? choices[0];
    }

    private static string Selected(ComboBox box) => (box.SelectedItem as Choice)?.Value ?? "";

    private static ComboBox Dropdown(int width) => new() { DropDownStyle = ComboBoxStyle.DropDownList, Width = width, Font = Theme.Body };

    private static NumericUpDown Number(int min, int max) => new() { Minimum = min, Maximum = max, Width = 72, Font = Theme.Body, TextAlign = HorizontalAlignment.Right };
}
