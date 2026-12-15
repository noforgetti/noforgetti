using System.Globalization;
using System.Text.Json;
using System.Text.RegularExpressions;
using Noforgetti.Configuration;
using Noforgetti.Feedback;
using Noforgetti.History;
using Noforgetti.Infrastructure;
using Noforgetti.Summaries;
using Noforgetti.Transcription;

namespace Noforgetti.Ui;

/// <summary>
/// The core side of the main window: builds the state the web UI shows, applies settings and runs
/// actions. Transport-neutral (JSON strings in and out), so WebView2, WKWebView or WebKitGTK hosts
/// all carry it the same way. The page side is web/app/src/bridge.js.
/// Call <see cref="Receive"/> and the host's UI members on one thread (the UI thread).
/// </summary>
internal sealed partial class UiBridge
{
    private static readonly JsonSerializerOptions Json = new(JsonSerializerDefaults.Web);

    private readonly IHostServices _host;
    private readonly Action<string> _send;
    private bool _firstRun;
    private readonly string _uiLanguageAtStart;
    private AppConfig _config;
    private CancellationTokenSource? _signIn;
    private IReadOnlyList<ChatGptSummarizer.Model> _chatGptModels = [];
    private bool _loadingChatGptModels;
    private readonly Dictionary<string, IReadOnlyList<string>> _apiModels = [];
    private string? _engineBeforeDownload;

    private static bool IsInstalled(AppConfig c, string engine) =>
        SpeechModel.For(engine) is { } model ? model.IsInstalled : File.Exists(WhisperTranscriber.ModelPath(c.Transcription.Model));
    private string? _loadingApiModels;

    public UiBridge(AppConfig config, IHostServices host, Action<string> send, bool firstRun)
    {
        _config = config;
        _host = host;
        _send = send;
        _firstRun = firstRun;
        _uiLanguageAtStart = config.UiLanguage;
    }

    public AppConfig Config => _config;

    // ---- From the page -----------------------------------------------------------------------

    /// <summary>Handles one message from the page.</summary>
    public void Receive(string json)
    {
        using var document = JsonDocument.Parse(json);
        var message = document.RootElement;
        switch (Text(message, "type"))
        {
            case "ready":
                SendState();
                _ = LoadApiModelsAsync();
                // Signed in from an earlier start: the plan's models were not fetched in this one yet.
                if (_chatGptModels.Count == 0) _ = LoadChatGptModelsAsync();
                break;
            case "set":
                Set(Text(message, "key") ?? "", message.TryGetProperty("value", out var value) ? value.Clone() : default);
                break;
            case "action":
                _ = RunAsync(Text(message, "id") ?? "", Text(message, "name") ?? "",
                    message.TryGetProperty("args", out var args) ? args.Clone() : default);
                break;
        }
    }

    /// <summary>The tray asked for a page (or a note) to be shown.</summary>
    public void Navigate(string page, string? noteId = null) => Send(new { type = "navigate", page, noteId });

    /// <summary>Opens the feedback sheet (from the tray menu).</summary>
    public void OpenFeedback() => Send(new { type = "feedback" });

    /// <summary>Notes changed outside the UI (a meeting finished, a summary was written).</summary>
    public void NotifyHistoryChanged() => Send(new { type = "historyChanged" });

    /// <summary>Settings changed outside the UI, e.g. "don't ask again" on the call card.</summary>
    public void Reload(AppConfig config)
    {
        _config = config;
        SendState();
    }

    private void Send(object message) => _send(JsonSerializer.Serialize(message, Json));

    private static string? Text(JsonElement element, string name) =>
        element.ValueKind == JsonValueKind.Object && element.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.String
            ? value.GetString()
            : null;

    // ---- Settings ----------------------------------------------------------------------------

    private void Set(string key, JsonElement value)
    {
        string Str() => value.ValueKind == JsonValueKind.String ? value.GetString() ?? "" : value.ToString();
        bool Bool() => value.ValueKind == JsonValueKind.True;
        int Int(int min, int max) => Math.Clamp(value.ValueKind == JsonValueKind.Number ? value.GetInt32() : int.TryParse(Str(), out var n) ? n : min, min, max);

        var c = _config;
        switch (key)
        {
            case "app.update.auto": c.Updates.CheckAutomatically = Bool(); break;
            case "general.uiLanguage": c.UiLanguage = Str() is "de" or "en" ? Str() : "auto"; break;
            case "general.appearance": c.Appearance = Str() is "Light" or "Dark" ? Str() : "System"; break;
            case "general.autostart": _host.Autostart = Bool(); break;
            case "general.notifications": c.ShowNotifications = Bool(); break;
            case "recording.startMode": c.Recording.StartMode = Str() is "Always" or "Manual" ? Str() : "Ask"; break;
            case "recording.indicator": c.Recording.ShowRecordingIndicator = Bool(); break;
            case "recording.playbackDevice": c.Recording.SystemAudioDeviceName = Str(); break;
            case "recording.microphone": c.Recording.MicrophoneDeviceName = Str(); break;
            case "recording.minimumSeconds": c.Recording.MinimumMeetingSeconds = Int(0, 3600); break;
            case "recording.keepAudio":
                c.Recording.KeepAudioFiles = Bool();
                // Kept audio belongs next to the transcripts, not hidden in AppData.
                if (Bool() && string.IsNullOrWhiteSpace(c.Recording.OutputDirectory)) c.Recording.OutputDirectory = Path.Combine(c.Vault.Root, "Audio");
                break;
            case "recording.deleteAfterDays": c.Recording.DeleteAudioAfterDays = Int(0, 3650); break;
            case "recording.retention":
                // "none" = delete the audio once the note is written; "forever" = keep it; else days.
                c.Recording.KeepAudioFiles = Str() != "none";
                _audioUsage = default;
                if (Str() == "forever") c.Recording.DeleteAudioAfterDays = 0;
                else if (int.TryParse(Str(), out var days)) c.Recording.DeleteAudioAfterDays = Math.Clamp(days, 1, 3650);
                if (c.Recording.KeepAudioFiles && string.IsNullOrWhiteSpace(c.Recording.OutputDirectory)) c.Recording.OutputDirectory = Path.Combine(c.Vault.Root, "Audio");
                break;
            case var app when app.StartsWith("recording.app.", StringComparison.Ordinal) && MeetingApps.All.Any(a => a.Id == app["recording.app.".Length..]):
                c.Detection.DisabledApps.RemoveAll(id => id == app["recording.app.".Length..]);
                if (!Bool()) c.Detection.DisabledApps.Add(app["recording.app.".Length..]);
                break;
            case "speech.language": c.Transcription.Language = Str(); break;
            case "speech.engine":
            {
                // Remember the last model that is ready, so a download started by mistake can be undone.
                var before = c.Transcription.Engine;
                c.Transcription.Engine = SpeechModel.For(Str())?.Engine ?? "Whisper";
                if (IsInstalled(c, c.Transcription.Engine)) _engineBeforeDownload = null;
                else if (IsInstalled(c, before)) _engineBeforeDownload = before;
                break;
            }
            case "speech.whisperModel": if (Str().Length > 0) c.Transcription.Model = Str(); break;
            case "summary.auto":
                // OpenAI requires express consent before background use; the page asks first.
                c.Summary.AutoSummarize = Bool() && (!UsesChatGpt(c) || c.Summary.ChatGptBackgroundConsent);
                break;
            case "summary.openWhenDone": c.Summary.OpenWhenDone = Bool(); break;
            case "summary.provider":
                c.Summary.Provider = Str() is "ChatGPT" or "Claude" ? Str() : ApiSummarizer.Find(Str())?.Id ?? "Ollama";
                if (UsesChatGpt(c) && !c.Summary.ChatGptBackgroundConsent) c.Summary.AutoSummarize = false;
                _ = LoadApiModelsAsync();
                if (UsesChatGpt(c) && _chatGptModels.Count == 0) _ = LoadChatGptModelsAsync();
                break;
            case "summary.apiModel":
                if (c.Summary.Provider == "Claude") c.Summary.ClaudeModel = Str().Trim().Length > 0 ? Str().Trim() : c.Summary.ClaudeModel;
                else if (ApiSummarizer.Find(c.Summary.Provider) is { } provider) c.Summary.ApiModels[provider.Id] = Str().Trim();
                break;
            case "summary.customEndpoint":
                c.Summary.CustomEndpoint = Str().Trim();
                _apiModels.Remove("Custom");
                _ = LoadApiModelsAsync();
                break;
            case "summary.ollamaEndpoint": if (Str().Trim().Length > 0) c.Summary.OllamaEndpoint = Str().Trim(); break;
            case "summary.ollamaModel": if (Str().Trim().Length > 0) c.Summary.OllamaModel = Str().Trim(); break;
            case "summary.claudeModel": if (Str().Trim().Length > 0) c.Summary.ClaudeModel = Str().Trim(); break;
            case "summary.chatgpt.model": c.Summary.ChatGptModel = Str(); break;
            case "privacy.consentReminder": c.Privacy.ShowConsentReminder = Bool(); break;
            case "privacy.consentNotice": if (Str().Trim().Length > 0) c.Privacy.ConsentNotice = Str().Trim(); break;
            default:
                Log.Warn($"UI tried to set an unknown setting: {key}");
                SendState();
                return;
        }

        Save();
    }

    private static bool UsesChatGpt(AppConfig config) => config.Summary.Provider.Equals("ChatGPT", StringComparison.OrdinalIgnoreCase);

    /// <summary>Saves and tells the app. Meetings remembered on the call card meanwhile are kept.</summary>
    private void Save(bool keepRememberedFromDisk = true)
    {
        if (keepRememberedFromDisk && ConfigStore.Exists)
        {
            var onDisk = ConfigStore.Load().Recording;
            _config.Recording.AlwaysRecordTitles = onDisk.AlwaysRecordTitles;
            _config.Recording.NeverRecordTitles = onDisk.NeverRecordTitles;
        }

        ConfigStore.Save(_config);
        _host.SettingsSaved(_config);
        SendState();
    }

    // ---- State -------------------------------------------------------------------------------

    public void SendState() => Send(new { type = "state", state = BuildState() });

    internal object BuildState()
    {
        var c = _config;
        var self = Choice("", L.T("Default device", "Standardgerät"));
        var unused = ModelStorage.Unused(c.Transcription.Engine, c.Transcription.Model);
        var download = _host.Download;

        return new
        {
            app = new
            {
                version = AppVersion,
                platform = _host.Platform,
                language = L.German ? "de" : "en",
                dark = c.Appearance switch { "Light" => false, "Dark" => true, _ => _host.Dark },
                firstRun = _firstRun,
                websiteUrl = Project.Website,
                projectUrl = Project.Repository,
                update = new { _host.Update.Status, _host.Update.Version, _host.Update.Text, auto = c.Updates.CheckAutomatically },
                restartNeeded = c.UiLanguage != _uiLanguageAtStart,
                features = new { rename = false },
            },
            general = new
            {
                transcriptFolder = c.Vault.Root,
                uiLanguage = c.UiLanguage,
                appearance = c.Appearance,
                autostart = _host.Autostart,
                notifications = c.ShowNotifications,
            },
            recording = new
            {
                startMode = c.Recording.StartMode,
                rememberedAlways = c.Recording.AlwaysRecordTitles.Count,
                rememberedNever = c.Recording.NeverRecordTitles.Count,
                indicator = c.Recording.ShowRecordingIndicator,
                playbackDevice = c.Recording.SystemAudioDeviceName,
                microphone = c.Recording.MicrophoneDeviceName,
                playbackDevices = WithCurrent([self, .. _host.PlaybackDevices().Select(d => Choice(d, d))], c.Recording.SystemAudioDeviceName),
                microphones = WithCurrent([self, .. _host.Microphones().Select(d => Choice(d, d))], c.Recording.MicrophoneDeviceName),
                minimumSeconds = c.Recording.MinimumMeetingSeconds,
                keepAudio = c.Recording.KeepAudioFiles,
                deleteAfterDays = c.Recording.DeleteAudioAfterDays,
                retention = !c.Recording.KeepAudioFiles ? "none" : c.Recording.DeleteAudioAfterDays <= 0 ? "forever" : c.Recording.DeleteAudioAfterDays.ToString(CultureInfo.InvariantCulture),
                retentions = WithCurrent(
                [
                    Choice("none", L.T("Delete once transcribed", "Nach dem Transkribieren löschen")),
                    Choice("7", L.T("7 days", "7 Tage")),
                    Choice("30", L.T("30 days", "30 Tage")),
                    Choice("90", L.T("90 days", "90 Tage")),
                    Choice("365", L.T("1 year", "1 Jahr")),
                    Choice("forever", L.T("Keep forever", "Für immer behalten")),
                ], c.Recording.KeepAudioFiles && c.Recording.DeleteAudioAfterDays > 0 ? c.Recording.DeleteAudioAfterDays.ToString(CultureInfo.InvariantCulture) : ""),
                audioUsage = AudioUsage(c),
                apps = MeetingApps.All.Select(app => new
                {
                    id = app.Id,
                    name = app.Name,
                    where = app.Processes is null ? L.T("In the browser", "Im Browser") : app.BrowserTitle is null ? L.T("App", "App") : L.T("App and browser", "App und Browser"),
                    on = c.Detection.IsOn(app),
                    phone = app.Phone,
                }).ToArray(),
                detectedApps = L.T(
                    "Browsers: Edge, Chrome, Firefox, Brave, Opera, Vivaldi and Arc. Other apps: start the recording by hand from the tray menu.",
                    "Browser: Edge, Chrome, Firefox, Brave, Opera, Vivaldi und Arc. Andere Apps: Aufnahme von Hand über das Symbolmenü starten."),
            },
            speech = new
            {
                language = c.Transcription.Language,
                languages = (ChoiceItem[])[.. MeetingLanguages.Select(code => Choice(code, LanguageName(code))), Choice("auto", L.T("Detect automatically", "Automatisch erkennen"))],
                languageNote = LanguageNote(),
                engine = SpeechModel.For(c.Transcription.Engine)?.Engine ?? "Whisper",
                models = Models(),
                whisperModel = c.Transcription.Model,
                whisperModels = WithCurrent([Choice("LargeV3Turbo", "Large V3 Turbo · 1,5 GB"), Choice("Small", "Small · 466 MB")], c.Transcription.Model),
                download = new { active = download.Active, percent = download.Percent, text = download.Text, speed = download.Speed, cancellable = _engineBeforeDownload is not null },
                storage = new { unusedCount = unused.Count, unusedSize = ModelStorage.FormatSize(unused.Sum(ModelStorage.SizeOf)) },
            },
            summary = new
            {
                auto = c.Summary.AutoSummarize,
                openWhenDone = c.Summary.OpenWhenDone,
                provider = c.Summary.Provider,
                ollamaEndpoint = c.Summary.OllamaEndpoint,
                ollamaModel = c.Summary.OllamaModel,
                claudeModel = c.Summary.ClaudeModel,
                claudeKeyStored = !string.IsNullOrEmpty(c.Summary.ClaudeApiKeyProtected),
                api = ApiState(c.Summary),
                chatgpt = new
                {
                    signedInAs = ChatGptAccount.SignedInAs,
                    signingIn = _signIn is not null,
                    model = c.Summary.ChatGptModel,
                    models = WithCurrent([Choice("", L.T("Automatic", "Automatisch")), .. _chatGptModels.Select(m => Choice(m.Slug, m.Name))], c.Summary.ChatGptModel),
                    backgroundConsent = c.Summary.ChatGptBackgroundConsent,
                },
            },
            privacy = new { consentReminder = c.Privacy.ShowConsentReminder, consentNotice = c.Privacy.ConsentNotice },
            texts = new { selfSpeaker = c.Transcription.SelfSpeakerLabel, othersSpeaker = c.Transcription.OthersSpeakerLabel },
        };
    }

    private static string AppVersion =>
        typeof(UiBridge).Assembly.GetName().Version is { } v ? $"{v.Major}.{v.Minor}.{v.Build}" : "";

    internal sealed record ChoiceItem(string Value, string Label);

    private static ChoiceItem Choice(string value, string label) => new(value, label);

    /// <summary>A value that is not in the list (unplugged device, hand-edited config) stays selectable.</summary>
    private static ChoiceItem[] WithCurrent(ChoiceItem[] choices, string current) =>
        current.Length == 0 || choices.Any(choice => choice.Value == current) ? choices : [.. choices, Choice(current, current)];

    private static readonly string[] MeetingLanguages = ["de", "en", "fr", "es", "it", "nl", "pl", "pt", "ru", "uk", "tr", "ar", "hi", "zh", "ja", "ko"];

    private static string LanguageName(string code)
    {
        var name = CultureInfo.GetCultureInfo(code).NativeName;
        return char.ToUpper(name[0], CultureInfo.CurrentCulture) + name[1..];
    }

    private string LanguageNote()
    {
        var code = _config.Transcription.Language;
        var model = SpeechModel.For(_config.Transcription.Engine);
        return model switch
        {
            { DetectsAmong: true } when model.LanguageFor(code) == "auto" =>
                L.T($"{model.Name} recognises Chinese, Cantonese, Japanese, Korean and English by itself. Other languages it cannot transcribe.",
                    $"{model.Name} erkennt Chinesisch, Kantonesisch, Japanisch, Koreanisch und Englisch selbst. Andere Sprachen kann es nicht."),
            { DetectsLanguage: true } => L.T($"{model.Name} recognises the language by itself and ignores this setting.",
                                             $"{model.Name} erkennt die Sprache selbst und braucht diese Einstellung nicht."),
            not null when model.LanguageFor(code) != code =>
                L.T($"{model.Name} needs a fixed language it knows, so it uses {LanguageName(model.LanguageFor(code))}.",
                    $"{model.Name} braucht eine feste Sprache, die es kennt, und nutzt deshalb {LanguageName(model.LanguageFor(code))}."),
            _ when code == "auto" => L.T("Whisper detects the language. Setting it is more reliable.", "Whisper erkennt die Sprache. Fest eingestellt ist es zuverlässiger."),
            _ => L.T("Everything is written in this language.", "Alles wird in dieser Sprache geschrieben."),
        };
    }

    private static object[] Models()
    {
        object Model(SpeechModel model, string badge, int accuracy, int speed, string description) => new
        {
            engine = model.Engine,
            name = model.Engine == "Cohere" ? "Cohere Transcribe" : model.Engine,
            badge,
            description,
            accuracy,
            speed,
            size = ModelStorage.FormatSize(model.SizeMb * 1_000_000L),
            installed = model.IsInstalled,
        };

        return
        [
            Model(SpeechModel.Parakeet, L.T("Recommended", "Empfohlen"), 4, 5, L.T(
                "Fast on any PC, also with 8 GB of RAM, and never invents text. Recognises 25 European languages by itself, even when the meeting switches. Not for Chinese, Japanese, Korean or Arabic.",
                "Schnell auf jedem PC, auch mit 8 GB Arbeitsspeicher, und erfindet keinen Text. Erkennt 25 europäische Sprachen selbst, auch wenn das Meeting wechselt. Nicht für Chinesisch, Japanisch, Koreanisch oder Arabisch.")),
            Model(SpeechModel.Cohere, L.T("Most accurate", "Am genauesten"), 5, 2, L.T(
                "The most faithful wording, especially in German. Locked to the meeting language (14 languages), so it never switches. About 4× slower than Parakeet; needs 16 GB of RAM.",
                "Die genaueste Wortwahl, gerade auf Deutsch. Fest auf die Meeting-Sprache eingestellt (14 Sprachen), wechselt also nie. Etwa 4-mal langsamer als Parakeet, braucht 16 GB Arbeitsspeicher.")),
            Model(SpeechModel.Canary, L.T("Language locked", "Sprache fest"), 4, 2, L.T(
                "Locked to German, English, Spanish or French, half the size of Cohere. Tends to smooth over unclear passages instead of leaving gaps.",
                "Fest auf Deutsch, Englisch, Spanisch oder Französisch eingestellt, halb so groß wie Cohere. Glättet undeutliche Stellen eher, statt Lücken zu lassen.")),
            Model(SpeechModel.SenseVoice, L.T("Asian languages", "Asiatische Sprachen"), 4, 5, L.T(
                "For Chinese, Cantonese, Japanese and Korean, with English in between. Detects the language itself, small and very fast, with punctuation. By Alibaba's Tongyi Lab (SenseVoice).",
                "Für Chinesisch, Kantonesisch, Japanisch und Koreanisch, Englisch dazwischen geht. Erkennt die Sprache selbst, klein und sehr schnell, mit Satzzeichen. Von Alibabas Tongyi Lab (SenseVoice).")),
            Model(SpeechModel.Omnilingual, L.T("1,600 languages", "1.600 Sprachen"), 3, 3, L.T(
                "For the languages the others miss: Arabic, Hindi, Turkish, Persian, Thai, Vietnamese and more. Never invents text, but writes lower case without punctuation. Needs about 2 GB of RAM. By Meta (Omnilingual ASR).",
                "Für Sprachen, die die anderen nicht können: Arabisch, Hindi, Türkisch, Persisch, Thai, Vietnamesisch und viele mehr. Erfindet keinen Text, schreibt aber klein und ohne Satzzeichen. Braucht etwa 2 GB Arbeitsspeicher. Von Meta (Omnilingual ASR).")),
            new
            {
                engine = "Whisper",
                name = "Whisper",
                badge = L.T("Graphics card", "Grafikkarte"),
                description = L.T(
                    "Knows 99 languages, with punctuation. Quick with a graphics card, slow without. Set the meeting language: on its own it can switch language or invent text on a bad connection.",
                    "Kennt 99 Sprachen, mit Satzzeichen. Mit Grafikkarte schnell, ohne langsam. Stell die Meeting-Sprache fest ein: Allein kann es bei schlechter Verbindung die Sprache wechseln oder Text erfinden."),
                accuracy = 3,
                speed = 3,
                size = "1,5 GB",
                installed = File.Exists(WhisperTranscriber.ModelPath("LargeV3Turbo")),
            },
        ];
    }

    // ---- Actions -----------------------------------------------------------------------------

    private async Task RunAsync(string id, string name, JsonElement args)
    {
        void Progress(string text, int? percent = null) => Send(new { type = "progress", id, text, percent });
        void Done(bool ok = true, string? message = null, object? data = null) => Send(new { type = "result", id, ok, message, data });
        string Arg(string key) => Text(args, key) ?? "";

        try
        {
            switch (name)
            {
                case "pickTranscriptFolder":
                {
                    var path = _host.PickFolder(_config.Vault.Root);
                    if (path is null)
                    {
                        Done(false);
                        break;
                    }

                    _config.Vault.Root = path;
                    Save();
                    Done(data: new { path });
                    break;
                }
                case "openFolder":
                {
                    var target = Arg("which") switch
                    {
                        "recordings" => string.IsNullOrWhiteSpace(_config.Recording.OutputDirectory) ? Paths.DefaultRecordingsDir : _config.Recording.OutputDirectory,
                        "log" => Log.CurrentLogFile,
                        "settings" => Paths.ConfigFile,
                        _ => MeetingIndex.NotesRoot(_config) ?? _config.Vault.Root,
                    };
                    if (Arg("which") is "recordings" or "transcripts" or "") Directory.CreateDirectory(target);
                    _host.Open(target);
                    Done();
                    break;
                }
                case "openUrl":
                    if (Uri.TryCreate(Arg("url"), UriKind.Absolute, out var uri) && uri.Scheme is "https" or "mailto") _host.Open(uri.AbsoluteUri);
                    Done();
                    break;
                case "feedbackPrepare":
                    Done(data: new
                    {
                        facts = FeedbackService.Facts(_config, AppVersion).Select(f => new { label = f.Label, value = f.Value }),
                        direct = FeedbackService.Dsn is not null,
                        ideas = FeedbackService.IdeasBoard,
                    });
                    break;
                case "feedbackSend":
                {
                    var message = Arg("message");
                    if (message.Trim().Length == 0)
                    {
                        Done(false, L.T("Please write a few words first.", "Schreib bitte zuerst ein paar Worte."));
                        break;
                    }

                    var facts = FeedbackService.Facts(_config, AppVersion);
                    if (FeedbackService.Dsn is null)
                    {
                        // Not set up in this build: the GitHub bug form, filled in with the same text and facts.
                        _host.Open(FeedbackService.BugFormUrl(message, facts));
                        Done(data: new { opened = true });
                        break;
                    }

                    Progress(L.T("Sending…", "Wird gesendet …"));
                    var includeLog = args.ValueKind == JsonValueKind.Object && args.TryGetProperty("includeLog", out var log) && log.ValueKind == JsonValueKind.True;
                    var error = await FeedbackService.SendAsync(Arg("kind") == "praise" ? "praise" : "problem", message, Arg("email"), facts, includeLog);
                    Done(error is null, error);
                    break;
                }
                case "feedbackIdea":
                    _host.Open(FeedbackService.NewIdeaUrl(Arg("title")));
                    Done();
                    break;
                case "finishOnboarding":
                    _firstRun = false;
                    SendState();
                    Done();
                    break;
                case "restartApp":
                    Done();
                    _host.RestartApp();
                    break;
                case "resetRememberedMeetings":
                    _config.Recording.AlwaysRecordTitles = [];
                    _config.Recording.NeverRecordTitles = [];
                    Save(keepRememberedFromDisk: false);
                    Done();
                    break;
                case "cancelDownload":
                    ModelDownloads.Cancel();
                    if (_engineBeforeDownload is { } previous)
                    {
                        Log.Info($"Model download cancelled; back to {previous}.");
                        _config.Transcription.Engine = previous;
                        _engineBeforeDownload = null;
                        Save(); // rebuilds the pipeline on the ready model, which also clears the status
                    }

                    Done();
                    break;
                case "deleteUnusedModels":
                {
                    var deleted = await Task.Run(() => ModelStorage.DeleteUnused(_config.Transcription.Engine, _config.Transcription.Model));
                    SendState();
                    Done(data: new { deleted });
                    break;
                }
                case "testSummaryConnection":
                {
                    var error = await new SummaryService(_config.Summary).TestConnectionAsync(CancellationToken.None);
                    Done(error is null, error ?? L.T("Works. Summaries are ready to go.", "Funktioniert. Zusammenfassungen sind startklar."));
                    break;
                }
                case "setApiKey":
                {
                    // For the provider shown; Claude keeps its own field. An empty key removes the stored one.
                    var key = Arg("key").Trim();
                    var stored = key.Length == 0 ? "" : SecretStore.Protect(key);
                    if (_config.Summary.Provider == "Claude") _config.Summary.ClaudeApiKeyProtected = stored;
                    else if (ApiSummarizer.Find(_config.Summary.Provider) is { } provider)
                    {
                        if (stored.Length == 0) _config.Summary.ApiKeysProtected.Remove(provider.Id);
                        else _config.Summary.ApiKeysProtected[provider.Id] = stored;
                        _apiModels.Remove(provider.Id);
                    }

                    Save();
                    Done();
                    _ = LoadApiModelsAsync();
                    break;
                }
                case "chatgptSignIn":
                    await SignInAsync(Progress, Done);
                    break;
                case "chatgptCancelSignIn":
                    _signIn?.Cancel();
                    Done();
                    break;
                case "chatgptSignOut":
                {
                    var confirmed = await ChatGptAccount.SignOutAsync(CancellationToken.None);
                    _chatGptModels = [];
                    SendState();
                    Done(data: new { confirmed });
                    break;
                }
                case "allowBackgroundSummaries":
                    _config.Summary.ChatGptBackgroundConsent = true;
                    _config.Summary.AutoSummarize = true;
                    Save();
                    Done();
                    break;
                case "checkForUpdates":
                    await _host.CheckForUpdatesAsync();
                    SendState();
                    Done();
                    break;
                case "installUpdate":
                    Done();
                    _host.InstallUpdate();
                    break;
                case "copyConsentNotice":
                    _host.SetClipboard(_config.Privacy.ConsentNotice);
                    Done();
                    break;
                case "historyList":
                    Done(data: History(Arg("query"), Number(args, "offset", 0), Number(args, "limit", 50)));
                    break;
                case "historyNote":
                {
                    var (body, _, _, _) = ReadNote(Arg("id"));
                    var entry = MeetingIndex.Load(_config).FirstOrDefault(e => e.NotePath == Arg("id"));
                    Done(data: new { body, path = Arg("id"), item = entry is null ? null : Item(entry) });
                    break;
                }
                case "historySaveNote":
                {
                    var (_, frontmatter, bom, crlf) = ReadNote(Arg("id"));
                    var body = Arg("body");
                    SummaryService.WriteNote(Arg("id"), frontmatter + (crlf ? body.Replace("\n", "\r\n") : body), bom);
                    Done();
                    break;
                }
                case "historySummarize":
                    await new SummaryService(_config.Summary).SummarizeAsync(Arg("id"), new Progress<string>(text => Progress(text)), CancellationToken.None);
                    NotifyHistoryChanged();
                    Done(message: L.T("Summary added", "Zusammenfassung ergänzt"));
                    break;
                case "historyCopyTranscript":
                    _host.SetClipboard(MeetingIndex.TranscriptText(Arg("id")));
                    Done();
                    break;
                case "historyDelete":
                {
                    var entry = MeetingIndex.Load(_config).FirstOrDefault(e => e.NotePath == Arg("id"));
                    foreach (var file in (entry?.Segments.SelectMany(s => s.AudioFiles) ?? []).Prepend(Arg("id")).Where(File.Exists))
                    {
                        _host.MoveToTrash(file);
                    }

                    Log.Info("Deleted a meeting from the history.");
                    Done();
                    break;
                }
                case "historyOpenFile":
                    _host.Open(Arg("id"));
                    Done();
                    break;
                case "historyTranscribeFile":
                {
                    var file = _host.PickAudioFile();
                    if (file is not null) _host.TranscribeFile(file);
                    Done(file is not null);
                    break;
                }
                default:
                    Done(false, $"Unknown action {name}.");
                    break;
            }
        }
        catch (Exception ex) when (ex is not OutOfMemoryException)
        {
            // Localized messages (InvalidOperationException) go to the user as they are; the rest is logged.
            if (ex is not InvalidOperationException and not OperationCanceledException) Log.Error($"UI action {name} failed", ex);
            Done(false, ex is OperationCanceledException ? L.T("Cancelled.", "Abgebrochen.") : ex.Message);
        }
    }

    private static int Number(JsonElement args, string name, int fallback) =>
        args.ValueKind == JsonValueKind.Object && args.TryGetProperty(name, out var value) && value.TryGetInt32(out var number) ? number : fallback;

    private async Task SignInAsync(Action<string, int?> progress, Action<bool, string?, object?> done)
    {
        if (_signIn is not null)
        {
            done(false, L.T("A sign-in is already open in the browser.", "Im Browser läuft schon eine Anmeldung."), null);
            return;
        }

        _signIn = new CancellationTokenSource();
        SendState();
        progress(L.T("Finish signing in in your browser…", "Schließe die Anmeldung in deinem Browser ab …"), null);
        try
        {
            var account = await ChatGptAccount.SignInAsync(_signIn.Token);
            var welcome = ChatGptAccount.TakeWelcome();
            await LoadChatGptModelsAsync();
            done(true, null, new { account, welcome });
        }
        finally
        {
            _signIn.Dispose();
            _signIn = null;
            SendState();
        }
    }

    // Listing the audio folder on every state would be wasteful during a download; once in 30 s is plenty.
    private (DateTime At, string Text) _audioUsage;

    /// <summary>"2,3 GB in 41 files" for the recordings that are kept; empty when there are none.</summary>
    private string AudioUsage(AppConfig c)
    {
        if (DateTime.UtcNow - _audioUsage.At < TimeSpan.FromSeconds(30)) return _audioUsage.Text;

        var folder = string.IsNullOrWhiteSpace(c.Recording.OutputDirectory) ? Paths.DefaultRecordingsDir : c.Recording.OutputDirectory;
        var text = "";
        try
        {
            if (Directory.Exists(folder))
            {
                var files = new DirectoryInfo(folder).EnumerateFiles()
                    .Where(f => f.Extension.Equals(".m4a", StringComparison.OrdinalIgnoreCase) || f.Name.EndsWith(".kept.wav", StringComparison.OrdinalIgnoreCase))
                    .ToList();
                if (files.Count > 0)
                {
                    var size = ModelStorage.FormatSize(files.Sum(f => f.Length));
                    text = L.T($"Kept recordings: {size} in {files.Count} files.", $"Aufbewahrte Aufnahmen: {size} in {files.Count} Dateien.");
                }
            }
        }
        catch (IOException)
        {
            // a vanished network drive: show nothing rather than fail the whole state
        }

        _audioUsage = (DateTime.UtcNow, text);
        return text;
    }

    /// <summary>What the "API key" card shows for the chosen provider (Claude included).</summary>
    private object? ApiState(SummaryConfig s)
    {
        var api = ApiSummarizer.Find(s.Provider);
        if (api is null && s.Provider != "Claude") return null;

        var model = api is null ? s.ClaudeModel : ApiSummarizer.ModelFor(s, api);
        var models = api is not null && _apiModels.TryGetValue(api.Id, out var list) ? list : [];
        return new
        {
            providers = (ChoiceItem[])[Choice("Claude", "Claude (Anthropic)"), .. ApiSummarizer.Providers.Select(p => Choice(p.Id, p.Name))],
            name = api?.Name ?? "Claude",
            keyStored = api is null ? s.ClaudeApiKeyProtected.Length > 0 : s.ApiKeysProtected.ContainsKey(api.Id),
            keyUrl = api is null ? "https://console.anthropic.com/settings/keys" : api.KeyUrl,
            keyHint = api is null ? "sk-ant-…" : api.KeyHint,
            keyOptional = api is null || api.Id == "Custom",
            custom = api?.Id == "Custom",
            endpoint = s.CustomEndpoint,
            model,
            models = models.Count == 0 ? [] : WithCurrent([.. models.Select(m => Choice(m, m))], model),
            loadingModels = api is not null && _loadingApiModels == api.Id,
        };
    }

    /// <summary>The models of the chosen API provider, fetched once it has a key (or, for an own server, an address).</summary>
    private async Task LoadApiModelsAsync()
    {
        if (ApiSummarizer.Find(_config.Summary.Provider) is not { } api || _apiModels.ContainsKey(api.Id) || _loadingApiModels is not null) return;
        if (api.Id == "Custom" ? _config.Summary.CustomEndpoint.Length == 0 : !_config.Summary.ApiKeysProtected.ContainsKey(api.Id)) return;

        _loadingApiModels = api.Id;
        SendState();
        try
        {
            _apiModels[api.Id] = await ApiSummarizer.ListModelsAsync(_config.Summary, api, CancellationToken.None);
        }
        catch (InvalidOperationException ex)
        {
            // The model stays a text field; "Test connection" tells the user what is wrong.
            Log.Warn($"Could not list the models of {api.Name}: {ex.Message}");
        }
        finally
        {
            _loadingApiModels = null;
        }

        SendState();
        // The user may have switched to another provider meanwhile.
        if (ApiSummarizer.Find(_config.Summary.Provider) is { } now && now.Id != api.Id) _ = LoadApiModelsAsync();
    }

    /// <summary>The models the plan offers, fetched once after sign-in (or when the page needs them).</summary>
    public async Task LoadChatGptModelsAsync()
    {
        if (_loadingChatGptModels || ChatGptAccount.SignedInAs is null) return;
        _loadingChatGptModels = true;
        try
        {
            _chatGptModels = await ChatGptSummarizer.ListModelsAsync(CancellationToken.None);
            SendState();
        }
        catch (InvalidOperationException ex)
        {
            Log.Warn($"Could not list ChatGPT models: {ex.Message}");
        }
        finally
        {
            _loadingChatGptModels = false;
        }
    }

    // ---- History -----------------------------------------------------------------------------

    private object History(string query, int offset, int limit)
    {
        var entries = MeetingIndex.Load(_config).Where(e => Matches(e, query)).ToList();

        return new
        {
            total = entries.Count,
            items = entries.Skip(Math.Max(0, offset)).Take(Math.Clamp(limit, 1, 200)).Select(Item).ToArray(),
        };
    }

    /// <summary>Title and excerpt first; otherwise the whole note, so "what did they say about the deadline" finds it.</summary>
    private static bool Matches(MeetingEntry entry, string query)
    {
        if (query.Length == 0) return true;
        if (entry.Title.Contains(query, StringComparison.CurrentCultureIgnoreCase) || entry.Excerpt.Contains(query, StringComparison.CurrentCultureIgnoreCase)) return true;

        try
        {
            return File.ReadAllText(entry.NotePath).Contains(query, StringComparison.CurrentCultureIgnoreCase);
        }
        catch (IOException)
        {
            return false;
        }
    }

    private object Item(MeetingEntry e) => new
    {
        id = e.NotePath,
        title = e.Title,
        start = e.Start.ToString("s", CultureInfo.InvariantCulture),
        durationSeconds = (int)e.Duration.TotalSeconds,
        segments = e.Segments.Count,
        excerpt = e.Excerpt,
        hasSummary = e.HasSummary,
        state = "done",
        progress = (object?)null,
        audio = e.Segments
            .Select((segment, index) => new { segment = index, tracks = segment.AudioFiles.Select(_host.AudioUrl).OfType<string>().ToArray() })
            .Where(s => s.tracks.Length > 0)
            .ToArray(),
    };

    [GeneratedRegex(@"\A---\r?\n.*?\r?\n---\r?\n", RegexOptions.Singleline)]
    private static partial Regex Frontmatter();

    /// <summary>The note without its metadata block (kept for writing back), with "\n" line ends.</summary>
    private static (string Body, string Frontmatter, bool Bom, bool Crlf) ReadNote(string path)
    {
        var (text, bom) = SummaryService.ReadNote(path);
        var match = Frontmatter().Match(text);
        var frontmatter = match.Success ? match.Value : "";
        return (text[frontmatter.Length..].Replace("\r\n", "\n"), frontmatter, bom, text.Contains("\r\n"));
    }
}
