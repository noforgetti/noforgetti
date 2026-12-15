using Noforgetti.Infrastructure;

namespace Noforgetti.Configuration;

/// <summary>User-editable settings, persisted as JSON in %APPDATA%\Noforgetti\config.json.</summary>
public sealed class AppConfig
{
    public VaultConfig Vault { get; set; } = new();
    public DetectionConfig Detection { get; set; } = new();
    public RecordingConfig Recording { get; set; } = new();
    public TranscriptionConfig Transcription { get; set; } = new();
    public NotesConfig Notes { get; set; } = new();
    public PrivacyConfig Privacy { get; set; } = new();
    public UpdatesConfig Updates { get; set; } = new();
    public SummaryConfig Summary { get; set; } = new();

    /// <summary>Show a tray balloon when recording starts/stops and when a note is written.</summary>
    public bool ShowNotifications { get; set; } = true;

    /// <summary>Language of the app and of new notes: "auto" (Windows display language), "de" or "en". Applies at the next start.</summary>
    public string UiLanguage { get; set; } = "auto";

    /// <summary>"System" (follows Windows, also when it changes), "Light" or "Dark".</summary>
    public string Appearance { get; set; } = "System";
}

public sealed class UpdatesConfig
{
    /// <summary>Ask GitHub once a day whether a newer release exists. Sends no personal data.</summary>
    public bool CheckAutomatically { get; set; } = true;
}

public sealed class PrivacyConfig
{
    /// <summary>When recording starts, remind the user to tell the other participants.</summary>
    public bool ShowConsentReminder { get; set; } = true;

    /// <summary>Text the tray menu copies to the clipboard, ready to paste into the meeting chat.</summary>
    public string ConsentNotice { get; set; } = L.T(
        "Heads-up: I'm recording this call and transcribing it locally on my PC, for my own notes only. Is that OK with everyone?",
        "Kurzer Hinweis: Ich zeichne dieses Gespräch auf und lasse es nur für meine Notizen lokal auf meinem Rechner transkribieren. Ist das für alle in Ordnung?");
}

public sealed class VaultConfig
{
    /// <summary>Absolute path to the Obsidian vault root.</summary>
    public string Root { get; set; } = "";

    /// <summary>
    /// Path of the note relative to <see cref="Root"/>. Supported tokens:
    /// {date:FORMAT}, {time:FORMAT}, {title}.
    /// </summary>
    public string NotePathTemplate { get; set; } = DefaultNotePathTemplate;

    /// <summary>One note per call: the time of the call start is part of the name.</summary>
    public const string DefaultNotePathTemplate = @"Meetings\{date:yyyy-MM}\{date:yyyy-MM-dd HHmm} {title}.md";

    /// <summary>The early preview default, which put every call with the same title on one day into one note.</summary>
    public const string LegacyNotePathTemplate = @"Meetings\{date:yyyy-MM}\{date:yyyy-MM-dd} {title}.md";

    /// <summary>Append a new section when the target note already exists (otherwise a suffix is added).</summary>
    public bool AppendToExistingNote { get; set; } = true;
}

public sealed class DetectionConfig
{
    /// <summary>Desktop apps (process names) whose microphone use counts as a call: <see cref="MeetingApps.All"/>.</summary>
    public string ProcessNamePattern { get; set; } = DefaultProcessNamePattern;

    public const string DefaultProcessNamePattern =
        @"^(ms-teams|Teams|Teams1|Zoom|CiscoCollabHost|webexmta|atmgr|GoTo|3CXSoftphone|3CXDMCC\.3CX|PhoneExperienceHost|Microsoft\.YourPhone|WhatsApp\.Root|WhatsApp|slack|RingCentral|Dialpad|AircallWorkspace|SwyxIt!|Cloudya|CiscoJabber|Zoiper5|Zoiper|MicroSIP|Linphone|Signal|Telegram|Discord)$";

    /// <summary>The early preview default (Teams only).</summary>
    public const string LegacyProcessNamePattern = "^(ms-teams|Teams|Teams1)$";

    /// <summary>The default before phone and chat apps (Teams, Zoom, Webex).</summary>
    public const string PreviousProcessNamePattern = "^(ms-teams|Teams|Teams1|Zoom|CiscoCollabHost|webexmta|atmgr)$";

    /// <summary>Also detect calls in a web browser: Teams, Google Meet, Zoom, Webex, 3CX and WhatsApp on the web.</summary>
    public bool DetectBrowserMeetings { get; set; } = true;

    /// <summary>Browsers (process names) whose microphone use is checked against <see cref="BrowserMeetingTitlePattern"/>.</summary>
    public string BrowserProcessPattern { get; set; } = "^(msedge|chrome|firefox|brave|opera|vivaldi|arc)$";

    /// <summary>
    /// A browser that uses the microphone counts as a meeting when one of its windows has a title
    /// like this. Checked only to start: the meeting tab may stop being the visible one later.
    /// </summary>
    public string BrowserMeetingTitlePattern { get; set; } = DefaultBrowserMeetingTitlePattern;

    public const string DefaultBrowserMeetingTitlePattern = @"Microsoft Teams|^Meet\s*[-–—]|Google Meet|\bZoom\b|\bWebex\b|\b3CX\b|\bWhatsApp\b";

    /// <summary>The default before phone and chat apps.</summary>
    public const string PreviousBrowserMeetingTitlePattern = @"Microsoft Teams|^Meet\s*[-–—]|Google Meet|\bZoom\b|\bWebex\b";

    /// <summary>IDs from <see cref="MeetingApps.All"/> that are switched off. Empty = every app is on.</summary>
    public List<string> DisabledApps { get; set; } = [];

    /// <summary>The desktop processes to watch: the switched-on apps, unless the pattern was edited by hand.</summary>
    public string ActiveProcessPattern() => ProcessNamePattern != DefaultProcessNamePattern
        ? ProcessNamePattern
        : Join(MeetingApps.All.Where(IsOn).Select(app => app.Processes), anchored: true);

    /// <summary>The browser titles that count as a meeting: the switched-on apps, unless edited by hand.</summary>
    public string ActiveBrowserTitlePattern() => BrowserMeetingTitlePattern != DefaultBrowserMeetingTitlePattern
        ? BrowserMeetingTitlePattern
        : Join(MeetingApps.All.Where(IsOn).Select(app => app.BrowserTitle), anchored: false);

    public bool IsOn(MeetingApp app) => !DisabledApps.Contains(app.Id, StringComparer.OrdinalIgnoreCase);

    private static string Join(IEnumerable<string?> parts, bool anchored)
    {
        var alternatives = parts.OfType<string>().ToList();
        if (alternatives.Count == 0) return MeetingApps.Nothing;
        var joined = string.Join("|", alternatives);
        return anchored ? $"^({joined})$" : joined;
    }

    /// <summary>Seconds between detection polls.</summary>
    public int PollSeconds { get; set; } = 2;

    /// <summary>Consecutive positive polls required before recording starts (debounce).</summary>
    public int StartAfterConsecutiveHits { get; set; } = 2;

    /// <summary>Consecutive negative polls required before recording stops (debounce).</summary>
    public int StopAfterConsecutiveMisses { get; set; } = 6;

    /// <summary>Detect via the WASAPI capture-endpoint audio session list.</summary>
    public bool UseAudioSessions { get; set; } = true;

    /// <summary>Detect via the Windows microphone privacy "in use" registry markers.</summary>
    public bool UseMicrophoneConsentRegistry { get; set; } = true;

    /// <summary>
    /// Regex matched against each pipe-separated segment of a Teams window caption. Matching
    /// segments are boilerplate (shell tabs, the "Meeting join" stage prefix) rather than the
    /// meeting title. Empty = use the built-in list.
    /// </summary>
    public string IgnoredWindowTitlePattern { get; set; } = "";
}

public sealed class RecordingConfig
{
    /// <summary>Where WAV files are written. Empty = %APPDATA%\Noforgetti\recordings.</summary>
    public string OutputDirectory { get; set; } = "";

    public bool RecordSystemAudio { get; set; } = true;
    public bool RecordMicrophone { get; set; } = true;

    /// <summary>Keep the audio after a note has been written, compressed to .m4a.</summary>
    public bool KeepAudioFiles { get; set; } = false;

    /// <summary>Delete kept audio older than this many days. 0 = keep forever.</summary>
    public int DeleteAudioAfterDays { get; set; } = 30;

    /// <summary>Recordings shorter than this are discarded (filters out accidental blips).</summary>
    public int MinimumMeetingSeconds { get; set; } = 30;

    /// <summary>
    /// What happens when a call starts: "Ask" (record in the background and ask on a small card),
    /// "Always" or "Manual" (only when started by hand). Titles in the two lists below win.
    /// </summary>
    public string StartMode { get; set; } = "Ask";

    /// <summary>Meeting titles that are recorded without asking ("don't ask again", answered yes).</summary>
    public List<string> AlwaysRecordTitles { get; set; } = [];

    /// <summary>Meeting titles that are never recorded ("don't ask again", answered no).</summary>
    public List<string> NeverRecordTitles { get; set; } = [];

    /// <summary>Small indicator with timer, stop and discard at the screen edge while recording.</summary>
    public bool ShowRecordingIndicator { get; set; } = true;

    /// <summary>Safety valve so a stuck detector cannot fill the disk.</summary>
    public double MaxMeetingHours { get; set; } = 6;

    /// <summary>Substring of the playback device name to capture. Empty = default device.</summary>
    public string SystemAudioDeviceName { get; set; } = "";

    /// <summary>Substring of the microphone device name to capture. Empty = default comms device.</summary>
    public string MicrophoneDeviceName { get; set; } = "";
}

public sealed class TranscriptionConfig
{
    public bool Enabled { get; set; } = true;

    /// <summary>
    /// "Parakeet" (25 European languages, detected by itself; ignores Language), "Cohere" (14
    /// languages, uses Language), "Canary" (de/en/es/fr, uses Language) or "Whisper" (uses Model
    /// and Language).
    /// </summary>
    public string Engine { get; set; } = "Parakeet";

    /// <summary>The sherpa-onnx model for Engine, or null for Whisper.</summary>
    [System.Text.Json.Serialization.JsonIgnore]
    internal Transcription.SpeechModel? Sherpa => Transcription.SpeechModel.For(Engine);

    /// <summary>Human-readable model name for notes and logs.</summary>
    [System.Text.Json.Serialization.JsonIgnore]
    public string ModelLabel => Sherpa?.Name
        ?? (Model.EndsWith(".bin", StringComparison.OrdinalIgnoreCase) ? Path.GetFileNameWithoutExtension(Model) : $"Whisper {Model}");

    /// <summary>
    /// Whisper ggml model: Tiny, TinyEn, Base, BaseEn, Small, SmallEn, Medium, MediumEn, LargeV3,
    /// LargeV3Turbo, or the full path to your own ggml .bin file (e.g. a language fine-tune).
    /// </summary>
    public string Model { get; set; } = "LargeV3Turbo";

    /// <summary>Meeting language code for Whisper, Cohere and Canary, or "auto" (Whisper detects it; the others use the app language).</summary>
    public string Language { get; set; } = L.German ? "de" : "en";

    /// <summary>0 = use half the logical processors.</summary>
    public int Threads { get; set; } = 0;

    public string SelfSpeakerLabel { get; set; } = L.T("Me", "Ich");
    public string OthersSpeakerLabel { get; set; } = L.T("Participants", "Teilnehmer");

    /// <summary>Consecutive segments from the same speaker closer than this are merged into one paragraph.</summary>
    public double MergeGapSeconds { get; set; } = 4;

    /// <summary>Segments whose loudest 100 ms window is quieter than this RMS are dropped as silence hallucinations.</summary>
    public double SilenceRmsThreshold { get; set; } = 0.004;

    /// <summary>Segments whose average token probability is below this are dropped.</summary>
    public double MinimumProbability { get; set; } = 0.25;

    /// <summary>
    /// Drop microphone lines that merely repeat what the participants track already said at the
    /// same moment. This is what happens when the meeting is played through speakers instead of
    /// a headset: the microphone re-records everyone else and they get transcribed twice.
    /// </summary>
    public bool SuppressMicrophoneEcho { get; set; } = true;

    /// <summary>How far apart the two tracks' segment boundaries may be and still be compared.</summary>
    public double EchoToleranceSeconds { get; set; } = 2.5;

    /// <summary>Fraction of a microphone line's words that must also appear in the overlapping participants audio.</summary>
    public double EchoSimilarityThreshold { get; set; } = 0.6;
}

public sealed class NotesConfig
{
    public bool IncludeFrontmatter { get; set; } = true;
    public bool IncludeTimestamps { get; set; } = true;
    public string[] Tags { get; set; } = ["meeting", "teams", "auto-transcribed"];

    /// <summary>Extra text inserted directly under the heading (e.g. a Dataview or callout snippet).</summary>
    public string HeaderSnippet { get; set; } = "";

    /// <summary>
    /// Program to run after each note, e.g. a summary script. {note}, {title} and {date} become
    /// quoted arguments (do not add quotes yourself); they are also in the environment variables
    /// NOFORGETTI_NOTE, NOFORGETTI_TITLE and NOFORGETTI_DATE. Runs hidden, without cmd.exe.
    /// Example: powershell -NoProfile -File "C:\Scripts\summarize.ps1" -Note {note}
    /// </summary>
    public string AfterNoteCommand { get; set; } = "";
}
