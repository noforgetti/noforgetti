using System.Text;
using System.Text.Json;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;
using Noforgetti.Ui;

namespace Noforgetti.Tests;

public sealed class UiBridgeTests : IDisposable
{
    private readonly string _vault = Directory.CreateTempSubdirectory("noforgetti-bridge-").FullName;
    private readonly List<JsonElement> _sent = [];
    private readonly FakeHost _host = new();
    private readonly AppConfig _config = new();
    private readonly UiBridge _bridge;

    public UiBridgeTests()
    {
        _config.Vault.Root = _vault;
        _bridge = new UiBridge(_config, _host, json => _sent.Add(JsonDocument.Parse(json).RootElement.Clone()), firstRun: false);
    }

    public void Dispose() => Directory.Delete(_vault, recursive: true);

    private JsonElement Last(string type) => _sent.Last(m => m.GetProperty("type").GetString() == type);

    private JsonElement Result(string id)
    {
        // Actions may finish asynchronously; the fake host does no real I/O, so a short wait is enough.
        for (var i = 0; i < 100 && !_sent.Any(m => m.GetProperty("type").GetString() == "result" && m.GetProperty("id").GetString() == id); i++) Thread.Sleep(20);
        return _sent.Last(m => m.GetProperty("type").GetString() == "result" && m.GetProperty("id").GetString() == id);
    }

    [Fact]
    public void Ready_sends_the_full_state()
    {
        _bridge.Receive("""{"type":"ready"}""");

        var state = Last("state").GetProperty("state");
        Assert.Equal("windows", state.GetProperty("app").GetProperty("platform").GetString());
        Assert.Equal(_vault, state.GetProperty("general").GetProperty("transcriptFolder").GetString());
        Assert.Equal("Ask", state.GetProperty("recording").GetProperty("startMode").GetString());
        Assert.Equal(6, state.GetProperty("speech").GetProperty("models").GetArrayLength());
        Assert.Contains("Mic A", state.GetProperty("recording").GetProperty("microphones").EnumerateArray().Select(m => m.GetProperty("label").GetString()));
    }

    [Fact]
    public void Settings_are_applied_saved_and_reported()
    {
        _bridge.Receive("""{"type":"set","key":"recording.startMode","value":"Manual"}""");
        _bridge.Receive("""{"type":"set","key":"recording.minimumSeconds","value":99999}""");
        _bridge.Receive("""{"type":"set","key":"general.autostart","value":true}""");

        Assert.Equal("Manual", _config.Recording.StartMode);
        Assert.Equal(3600, _config.Recording.MinimumMeetingSeconds);
        Assert.True(_host.Autostart);
        Assert.Equal("Manual", ConfigStore.Load().Recording.StartMode);
        Assert.Equal(3, _host.Saved);
    }

    [Fact]
    public void Automatic_ChatGPT_summaries_need_consent_first()
    {
        _bridge.Receive("""{"type":"set","key":"summary.provider","value":"ChatGPT"}""");
        _bridge.Receive("""{"type":"set","key":"summary.auto","value":true}""");
        Assert.False(_config.Summary.AutoSummarize);

        _bridge.Receive("""{"type":"action","id":"1","name":"allowBackgroundSummaries"}""");
        Assert.True(Result("1").GetProperty("ok").GetBoolean());
        Assert.True(_config.Summary.AutoSummarize);
        Assert.True(_config.Summary.ChatGptBackgroundConsent);
    }

    [Fact]
    public void History_lists_notes_and_saving_keeps_frontmatter_line_ends_and_bom()
    {
        var folder = Path.Combine(_vault, "Meetings", "2026-12");
        Directory.CreateDirectory(folder);
        var note = Path.Combine(folder, "2026-12-14 0830 Kundentermin.md");
        var original = "---\r\ntype: meeting\r\ntitle: \"Kundentermin\"\r\nsource: noforgetti\r\n---\r\n\r\n# Kundentermin\r\n\r\n## Transkript\r\n\r\n> [!info] Aufgenommen 2026-12-14 08:30–08:50 (20m)\r\n\r\n**[00:00:03] Teilnehmer:** Hallo.\r\n";
        File.WriteAllText(note, original, new UTF8Encoding(true));

        _bridge.Receive("""{"type":"action","id":"list","name":"historyList","args":{"query":"","offset":0,"limit":50}}""");
        var items = Result("list").GetProperty("data").GetProperty("items");
        Assert.Equal(1, items.GetArrayLength());
        var id = items[0].GetProperty("id").GetString()!;

        _bridge.Receive(JsonSerializer.Serialize(new { type = "action", id = "read", name = "historyNote", args = new { id } }));
        var body = Result("read").GetProperty("data").GetProperty("body").GetString()!;
        Assert.StartsWith("\n# Kundentermin", body);
        Assert.DoesNotContain("\r", body);

        _bridge.Receive(JsonSerializer.Serialize(new { type = "action", id = "save", name = "historySaveNote", args = new { id, body = body + "\nNeue Zeile.\n" } }));
        Assert.True(Result("save").GetProperty("ok").GetBoolean());

        var bytes = File.ReadAllBytes(note);
        Assert.Equal([0xEF, 0xBB, 0xBF], bytes[..3]);
        var saved = Encoding.UTF8.GetString(bytes, 3, bytes.Length - 3);
        Assert.StartsWith("---\r\ntype: meeting\r\n", saved);
        Assert.EndsWith("**[00:00:03] Teilnehmer:** Hallo.\r\n\r\nNeue Zeile.\r\n", saved);
    }

    [Fact]
    public void Api_providers_keep_their_own_key_and_model()
    {
        _bridge.Receive("""{"type":"set","key":"summary.provider","value":"OpenRouter"}""");
        var api = Last("state").GetProperty("state").GetProperty("summary").GetProperty("api");
        Assert.Equal("OpenRouter", api.GetProperty("name").GetString());
        Assert.Equal("openrouter/auto", api.GetProperty("model").GetString());
        Assert.False(api.GetProperty("keyStored").GetBoolean());
        _bridge.Receive("""{"type":"set","key":"summary.apiModel","value":"anthropic/claude-opus-5-5"}""");
        Assert.Equal("anthropic/claude-opus-5-5", _config.Summary.ApiModels["OpenRouter"]);

        // An own server on a closed local port: the model list fails at once, nothing leaves the PC.
        _bridge.Receive("""{"type":"set","key":"summary.provider","value":"Custom"}""");
        _bridge.Receive("""{"type":"set","key":"summary.customEndpoint","value":" http://localhost:9/v1 "}""");
        _bridge.Receive("""{"type":"action","id":"k","name":"setApiKey","args":{"key":" sk-local "}}""");
        Assert.True(Result("k").GetProperty("ok").GetBoolean());
        Assert.Equal("http://localhost:9/v1", _config.Summary.CustomEndpoint);
        Assert.Equal("sk-local", SecretStore.Unprotect(_config.Summary.ApiKeysProtected["Custom"]));

        _bridge.Receive("""{"type":"set","key":"summary.provider","value":"Claude"}""");
        _bridge.Receive("""{"type":"set","key":"summary.apiModel","value":"claude-sonnet-5-5"}""");
        Assert.Equal("claude-sonnet-5-5", _config.Summary.ClaudeModel);
        Assert.Equal("anthropic/claude-opus-5-5", ConfigStore.Load().Summary.ApiModels["OpenRouter"]);

        _bridge.Receive("""{"type":"set","key":"summary.provider","value":"Bogus"}""");
        Assert.Equal("Ollama", _config.Summary.Provider);
        Assert.Equal(JsonValueKind.Null, Last("state").GetProperty("state").GetProperty("summary").GetProperty("api").ValueKind);
    }

    [Fact]
    public void Retention_and_meeting_apps_map_onto_the_config()
    {
        _bridge.Receive("""{"type":"set","key":"recording.retention","value":"90"}""");
        Assert.True(_config.Recording.KeepAudioFiles);
        Assert.Equal(90, _config.Recording.DeleteAudioAfterDays);
        Assert.Equal(Path.Combine(_vault, "Audio"), _config.Recording.OutputDirectory);

        _bridge.Receive("""{"type":"set","key":"recording.retention","value":"forever"}""");
        Assert.Equal(0, _config.Recording.DeleteAudioAfterDays);
        Assert.Equal("forever", Last("state").GetProperty("state").GetProperty("recording").GetProperty("retention").GetString());

        _bridge.Receive("""{"type":"set","key":"recording.retention","value":"none"}""");
        Assert.False(_config.Recording.KeepAudioFiles);

        _bridge.Receive("""{"type":"set","key":"recording.app.Zoom","value":false}""");
        _bridge.Receive("""{"type":"set","key":"recording.app.Bogus","value":false}""");
        Assert.Equal(["Zoom"], _config.Detection.DisabledApps);
        var apps = Last("state").GetProperty("state").GetProperty("recording").GetProperty("apps");
        Assert.False(apps.EnumerateArray().Single(a => a.GetProperty("id").GetString() == "Zoom").GetProperty("on").GetBoolean());

        _bridge.Receive("""{"type":"set","key":"recording.app.Zoom","value":true}""");
        Assert.Empty(_config.Detection.DisabledApps);
    }

    [Fact]
    public void Unknown_actions_and_settings_are_refused_without_harm()
    {
        _bridge.Receive("""{"type":"action","id":"x","name":"formatHardDisk"}""");
        Assert.False(Result("x").GetProperty("ok").GetBoolean());

        _bridge.Receive("""{"type":"set","key":"vault.root","value":"C:\\Windows"}""");
        Assert.Equal(_vault, _config.Vault.Root);
    }

    private sealed class FakeHost : IHostServices
    {
        public int Saved;

        public string Platform => "windows";

        public bool Dark => false;

        public bool Autostart { get; set; }

        public UpdateStatus Update => new("upToDate", null, "Aktuell.");

        public DownloadStatus Download => new(false, 0, "");

        public string? PickFolder(string current) => null;

        public string? PickAudioFile() => null;

        public void Open(string pathOrUrl) { }

        public IReadOnlyList<string> PlaybackDevices() => ["Speakers A"];

        public IReadOnlyList<string> Microphones() => ["Mic A"];

        public void MoveToTrash(string path) => File.Delete(path);

        public void SetClipboard(string text, string? html = null) { }

        public void RestartApp() { }

        public string? AudioUrl(string path) => "https://audio-0.noforgetti/" + Path.GetFileName(path);

        public Task CheckForUpdatesAsync() => Task.CompletedTask;

        public void InstallUpdate() { }

        public void TranscribeFile(string path) { }

        public void SettingsSaved(AppConfig config) => Saved++;
    }
}
