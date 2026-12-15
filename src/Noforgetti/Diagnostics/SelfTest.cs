using System.Globalization;
using System.Runtime.Versioning;
using System.Text;
using Noforgetti.Configuration;
using Noforgetti.Detection;
using Noforgetti.Infrastructure;
using Noforgetti.Recording;
using Noforgetti.Transcription;
using NAudio.CoreAudioApi;

namespace Noforgetti.Diagnostics;

/// <summary>
/// Command-line diagnostics. These exist so the audio and Whisper plumbing can be verified
/// without sitting through a real meeting.
/// </summary>
[SupportedOSPlatform("windows")]
internal static class SelfTest
{
    private static readonly StringBuilder Report = new();

    public static string ReportPath { get; } =
        Path.Combine(Path.GetTempPath(), "noforgetti-selftest.txt");

    public static async Task<int> RunAsync(string[] args)
    {
        var exitCode = 0;

        try
        {
            if (args[0].Equals("--version", StringComparison.OrdinalIgnoreCase))
            {
                WriteVersion();
                return 0;
            }

            if (args[0] is "--help" or "--?")
            {
                WriteUsage();
                return 0;
            }

            if (args[0].Equals("--screenshot", StringComparison.OrdinalIgnoreCase))
            {
                var language = args.Length > 2 ? args[2] : "en";
                L.UseLanguage(language);
                RenderSettingsScreenshot(args.Length > 1 ? args[1] : Environment.CurrentDirectory, language);
                return 0;
            }

            if (args[0].Equals("--open-window", StringComparison.OrdinalIgnoreCase))
            {
                // Uses whatever NOFORGETTI_DATA_DIR points to, so screenshots can run on invented notes.
                using var updates = new UpdateService();
                var host = new Platform.WindowsHost(updates, _ => { }, () => { }, () => { }, _ => { }, () => new Ui.DownloadStatus(false, 0, ""));
                UI.AppWindow.RunStandalone(ConfigStore.Load(), host, args.Length > 1 ? args[1] : "history", args.Length > 2 ? args[2] : null);
                return 0;
            }

            if (args[0].Equals("--open-note", StringComparison.OrdinalIgnoreCase) && args.Length > 1)
            {
                var path = Path.GetFullPath(args[1]);
                var entry = new History.MeetingEntry(path, Path.GetFileNameWithoutExtension(path), File.GetLastWriteTime(path), TimeSpan.Zero, [], "", "", false);
                UI.NoteWindow.RunStandalone(entry, ConfigStore.Load(), args.Length > 2 ? args[2] : null);
                return 0;
            }

            if (args[0].Equals("--export-icon", StringComparison.OrdinalIgnoreCase) && args.Length > 1)
            {
                ExportIcon(args[1]);
                return 0;
            }

            var config = ConfigStore.Load();

            if (args[0].Equals("--transcribe", StringComparison.OrdinalIgnoreCase))
            {
                if (args.Length < 2)
                {
                    Write("Usage: Noforgetti.exe --transcribe <audio-file> [Parakeet|Cohere|Canary|SenseVoice|Omnilingual|Whisper]");
                    exitCode = 2;
                }
                else
                {
                    if (args.Length > 2) config.Transcription.Engine = args[2];
                    await TranscribeAsync(config, args[1]).ConfigureAwait(false);
                }
            }
            else if (args[0].Equals("--summarize", StringComparison.OrdinalIgnoreCase))
            {
                if (args.Length < 2)
                {
                    Write("Usage: Noforgetti.exe --summarize <note.md> [Ollama|ChatGPT|Claude|OpenRouter|OpenAI|Gemini|Mistral|Groq|DeepSeek|xAI|Custom]");
                    exitCode = 2;
                }
                else
                {
                    // Writes the summary into the note, like "Summarise" in the history.
                    if (args.Length > 2) config.Summary.Provider = args[2];
                    var summary = await new Summaries.SummaryService(config.Summary)
                        .SummarizeAsync(args[1], new Progress<string>(Write), CancellationToken.None).ConfigureAwait(false);
                    Write(summary);
                }
            }
            else
            {
                var seconds = args.Length > 1 && int.TryParse(args[1], out var parsed) ? parsed : 6;
                await RunSelfTestAsync(config, seconds).ConfigureAwait(false);
            }
        }
        catch (Exception ex)
        {
            Write($"FAILED: {ex}");
            exitCode = 1;
        }

        File.WriteAllText(ReportPath, Report.ToString(), Encoding.UTF8);
        Write($"(report written to {ReportPath})");
        return exitCode;
    }

    private static async Task RunSelfTestAsync(AppConfig config, int seconds)
    {
        Section("Configuration");
        Write($"Config file      : {Paths.ConfigFile}");
        Write($"Vault root       : '{config.Vault.Root}' (exists: {Directory.Exists(config.Vault.Root)})");
        Write($"Note template    : {config.Vault.NotePathTemplate}");
        Write($"Speech model     : {config.Transcription.ModelLabel}");

        Section("Audio devices");
        Write("Playback:");
        foreach (var name in DeviceLocator.ListDevices(DataFlow.Render)) Write($"  - {name}");
        Write("Capture:");
        foreach (var name in DeviceLocator.ListDevices(DataFlow.Capture)) Write($"  - {name}");

        Write($"Selected playback: {Describe(DeviceLocator.FindRender(config.Recording.SystemAudioDeviceName))}");
        Write($"Selected mic     : {Describe(DeviceLocator.FindCapture(config.Recording.MicrophoneDeviceName))}");

        Section("Call detection");
        using var audioProbe = new AudioSessionProbe(config.Detection.ActiveProcessPattern());
        var registryProbe = new MicrophoneConsentProbe(config.Detection.ActiveProcessPattern());
        Write($"Pattern              : {config.Detection.ActiveProcessPattern()}");
        Write($"Audio-session probe  : {audioProbe.IsCallActive()}");
        Write($"Mic-consent probe    : {registryProbe.IsCallActive()}");
        Write($"Resolved title       : {MeetingTitleResolver.Resolve(config.Detection.ActiveProcessPattern(), config.Detection.IgnoredWindowTitlePattern)}");

        Section($"Recording {seconds}s");
        var recordingConfig = new RecordingConfig
        {
            OutputDirectory = Path.Combine(Path.GetTempPath(), "noforgetti-selftest"),
            KeepAudioFiles = true,
            MinimumMeetingSeconds = 0,
        };

        using var recorder = new MeetingRecorder(recordingConfig);
        recorder.Start("SelfTest");

        // While we hold the microphone open, both probes should see *this* process.
        // That proves the detection plumbing works without needing a live Teams call.
        await Task.Delay(TimeSpan.FromSeconds(2)).ConfigureAwait(false);
        using (var selfAudioProbe = new AudioSessionProbe("Noforgetti"))
        {
            Write($"Probe self-check (audio session): {selfAudioProbe.IsCallActive()}");
        }

        Write($"Probe self-check (mic consent)  : {new MicrophoneConsentProbe("Noforgetti").IsCallActive()}");

        await Task.Delay(TimeSpan.FromSeconds(Math.Max(1, seconds - 2))).ConfigureAwait(false);
        Write($"Mic signal       : {recorder.MicHasSignal}");
        Write($"Crash safety     : {DescribeLiveWav(recordingConfig.OutputDirectory)}");
        var result = recorder.Stop();

        if (result is null)
        {
            Write("No recording produced.");
            return;
        }

        Write($"Duration: {result.Duration.TotalSeconds:0.0}s");
        ReportTrack("System", result.SystemAudioPath);
        ReportTrack("Microphone", result.MicrophonePath);

        Section("Conversion");
        foreach (var file in result.AudioFiles)
        {
            var target = Path.ChangeExtension(file, ".16k.wav");
            var converted = AudioConverter.Convert(file, target);
            Write(converted is null
                ? $"{Path.GetFileName(file)} -> conversion FAILED"
                : $"{Path.GetFileName(file)} -> {converted.Duration.TotalSeconds:0.0}s, " +
                  $"{converted.Envelope.Length} windows, peak RMS {converted.Envelope.DefaultIfEmpty(0).Max():0.0000}");
        }

        Section("Compression");
        foreach (var file in result.AudioFiles)
        {
            var wavKb = new FileInfo(file).Length / 1024;
            var kept = AudioCompressor.Compress(file);
            Write(kept == file
                ? $"{Path.GetFileName(file)} -> compression FAILED, WAV kept"
                : $"{Path.GetFileName(file)} ({wavKb} KB) -> {Path.GetFileName(kept)} ({new FileInfo(kept!).Length / 1024} KB), WAV deleted: {!File.Exists(file)}");
        }

        Write("");
        Write("Self-test complete. Speak during the recording window to verify the mic track has signal.");
    }

    /// <summary>Renders the first-run settings window to a PNG, for the docs and for layout checks.</summary>
    private static void RenderSettingsScreenshot(string directory, string language)
    {
        Directory.CreateDirectory(directory);

        // Neutral values: screenshots end up in a public README.
        // NOFORGETTI_STRESS=1 swaps in long titles, paths and text to check that nothing overlaps.
        var stress = Environment.GetEnvironmentVariable("NOFORGETTI_STRESS") == "1";
        var config = new AppConfig();
        config.Vault.Root = stress
            ? @"C:\Users\Anna-Katharina Müller-Lüdenscheidt\OneDrive - Müller & Söhne Gebäudetechnik GmbH\Dokumente\Besprechungen\Noforgetti"
            : @"C:\Users\Anna\Documents\Noforgetti";
        config.Summary.Provider = "ChatGPT";

        using var form = new UI.MainWindow(config, firstRun: false)
        {
            StartPosition = FormStartPosition.Manual,
            Location = new Point(-32000, -32000),
            ShowInTaskbar = false,
        };
        form.History.ShowDemo(stress ? StressMeetings() : DemoMeetings());

        form.Shown += (_, _) =>
        {
            foreach (var page in Enum.GetValues<UI.MainPage>())
            {
                form.ShowPage(page);
                Application.DoEvents();

                using var bitmap = new Bitmap(form.Width, form.Height);
                form.DrawToBitmap(bitmap, new Rectangle(Point.Empty, form.Size));

                var name = $"window-{language}-{page.ToString().ToLowerInvariant()}.png";
                bitmap.Save(Path.Combine(directory, name), System.Drawing.Imaging.ImageFormat.Png);
                Write($"Screenshot written to {Path.Combine(directory, name)}");
            }

            form.Close();
        };

        form.ShowDialog();

        RenderForm(new UI.SetupWindow(installedVersion: null), Path.Combine(directory, $"setup-{language}.png"));
        RenderForm(new UI.UninstallWindow(@"C:\Users\Anna\Documents\Noforgetti", 2_300_000_000), Path.Combine(directory, $"uninstall-{language}.png"));
        var cardTitle = stress ? "Quartalsplanung Vertrieb DACH mit Müller & Söhne Gebäudetechnik GmbH – Nachbesprechung 🚀" : L.T("Customer call – network drives", "Kundentermin – Netzlaufwerke");
        RenderForm(new UI.CallCard(cardTitle, ask: true, offerConsentNotice: true), Path.Combine(directory, $"card-{language}.png"));
        RenderForm(new UI.CallCard(cardTitle, ask: false, offerConsentNotice: true), Path.Combine(directory, $"pill-{language}.png"));
        RenderMenu(Path.Combine(directory, $"menu-{language}.png"));
        RenderTrayIcons(Path.Combine(directory, "tray-icons.png"));
        RenderForm(new UI.NoticeCard(L.T("Meeting note saved", "Meeting-Notiz gespeichert"), cardTitle, UI.NoticeKind.Info, L.T("Open", "Öffnen"), () => { }), Path.Combine(directory, $"notice-{language}.png"));
        RenderForm(new UI.NoticeCard(L.T("Summary failed", "Zusammenfassung fehlgeschlagen"), string.Concat(Enumerable.Repeat(L.T("ChatGPT usage limit reached. Review your plan or Noforgetti's limit at https://chatgpt.com/settings/usage. ", "ChatGPT-Nutzungslimit erreicht. Prüfe dein Abo oder das Limit für Noforgetti unter https://chatgpt.com/settings/usage. "), 3)), UI.NoticeKind.Warning, L.T("Settings", "Einstellungen"), () => { }), Path.Combine(directory, $"notice-error-{language}.png"));
    }

    /// <summary>
    /// Writes Assets\Noforgetti.ico from the same drawing code as the tray icon, so exe, window and
    /// tray never drift apart. PNG-compressed entries, one per size Windows asks for.
    /// </summary>
    private static void ExportIcon(string path)
    {
        int[] sizes = [16, 20, 24, 28, 32, 40, 48, 64, 96, 128, 256];
        var images = sizes.Select(size =>
        {
            using var bitmap = TrayIcons.DrawMark(size);
            using var png = new MemoryStream();
            bitmap.Save(png, System.Drawing.Imaging.ImageFormat.Png);
            return png.ToArray();
        }).ToArray();

        using var file = File.Create(path);
        using var writer = new BinaryWriter(file);
        writer.Write((short)0);            // reserved
        writer.Write((short)1);            // type: icon
        writer.Write((short)sizes.Length);
        var offset = 6 + 16 * sizes.Length;
        for (var i = 0; i < sizes.Length; i++)
        {
            writer.Write((byte)(sizes[i] >= 256 ? 0 : sizes[i]));   // 0 means 256
            writer.Write((byte)(sizes[i] >= 256 ? 0 : sizes[i]));
            writer.Write((byte)0);         // no palette
            writer.Write((byte)0);
            writer.Write((short)1);        // planes
            writer.Write((short)32);       // bits per pixel
            writer.Write(images[i].Length);
            writer.Write(offset);
            offset += images[i].Length;
        }

        foreach (var image in images) writer.Write(image);
        Write($"Icon written to {path} ({sizes.Length} sizes)");
    }

    /// <summary>The tray menu as people see it (same renderer, same entries).</summary>
    /// <summary>
    /// Every tray state (ready, recording, transcribing, paused, problem) at every tray size, each
    /// enlarged to the same cell without smoothing, on a light, a dark and a violet taskbar; then
    /// the app icon at all its sizes on light and dark ground.
    /// </summary>
    private static void RenderTrayIcons(string path)
    {
        int[] sizes = [16, 20, 24, 28, 32, 40, 48, 64];
        Pipeline.AppState[] states = [Pipeline.AppState.Idle, Pipeline.AppState.Recording, Pipeline.AppState.Transcribing, Pipeline.AppState.Paused, Pipeline.AppState.Error];
        Color[] taskbars = [Color.FromArgb(0xEE, 0xEE, 0xEE), Color.FromArgb(0x1F, 0x1F, 0x1F), Color.FromArgb(0x29, 0x1B, 0x39)];
        const int cell = 64, pad = 6;
        int[] iconSizes = [16, 20, 24, 28, 32, 40, 48, 64, 96, 128, 256];
        var width = Math.Max(states.Length * sizes.Length * (cell + pad), iconSizes.Sum() + iconSizes.Length * pad) + pad;
        using var sheet = new Bitmap(width, taskbars.Length * (cell + pad) + 2 * (256 + pad) + pad);
        using (var g = Graphics.FromImage(sheet))
        {
            g.Clear(Color.White);
            g.InterpolationMode = System.Drawing.Drawing2D.InterpolationMode.NearestNeighbor;
            g.PixelOffsetMode = System.Drawing.Drawing2D.PixelOffsetMode.Half;
            for (var row = 0; row < taskbars.Length; row++)
            {
                var y = pad + row * (cell + pad);
                using var bar = new SolidBrush(taskbars[row]);
                g.FillRectangle(bar, 0, y - pad / 2, width, cell + pad);
                var x = pad;
                foreach (var state in states)
                {
                    foreach (var size in sizes)
                    {
                        using var icon = Infrastructure.TrayIcons.Draw(state, size, taskbars[row]);
                        g.DrawImage(icon, new Rectangle(x, y, cell, cell));
                        x += cell + pad;
                    }
                }
            }

            var top = pad + taskbars.Length * (cell + pad);
            foreach (var ground in new[] { Color.FromArgb(0xF6, 0xF3, 0xF8), Color.FromArgb(0x21, 0x16, 0x2B) })
            {
                using var fill = new SolidBrush(ground);
                g.FillRectangle(fill, 0, top, width, 256 + pad);
                var x = pad;
                foreach (var size in iconSizes)
                {
                    using var mark = Infrastructure.TrayIcons.DrawMark(size);
                    g.DrawImageUnscaled(mark, x, top + (256 - size) / 2);
                    x += size + pad;
                }

                top += 256 + pad;
            }
        }

        sheet.Save(path, System.Drawing.Imaging.ImageFormat.Png);
        Write($"Screenshot written to {path}");
    }

    private static void RenderMenu(string path)
    {
        using var menu = new ContextMenuStrip();
        UI.MenuRenderer.Apply(menu);
        menu.Items.AddRange(
        [
            new ToolStripMenuItem(L.T("Open Noforgetti", "Noforgetti öffnen")) { Font = new Font(UI.Theme.Body, FontStyle.Bold) },
            new ToolStripMenuItem(L.T("Watching for calls", "Wartet auf Calls")) { Enabled = false },
            new ToolStripSeparator(),
            new ToolStripMenuItem(L.T("Start recording now", "Aufnahme jetzt starten")),
            new ToolStripMenuItem(L.T("Pause automatic recording", "Automatik pausieren")) { Checked = true },
            new ToolStripMenuItem(L.T("Copy consent notice for the chat", "Hinweis für Teilnehmer kopieren")),
            new ToolStripMenuItem(L.T("Open last note", "Letzte Notiz öffnen")),
            new ToolStripSeparator(),
            new ToolStripMenuItem(L.T("Exit", "Beenden")),
        ]);
        menu.Show(new Point(-32000, -32000));
        menu.Items[4].Select(); // show the hover highlight too
        Application.DoEvents();
        using var bitmap = new Bitmap(menu.Width, menu.Height);
        menu.DrawToBitmap(bitmap, new Rectangle(Point.Empty, menu.Size));
        bitmap.Save(path, System.Drawing.Imaging.ImageFormat.Png);
        menu.Close();
        Write($"Screenshot written to {path}");
    }

    private static void RenderForm(Form form, string path)
    {
        using (form)
        {
            form.StartPosition = FormStartPosition.Manual;
            form.Location = new Point(-32000, -32000);
            form.ShowInTaskbar = false;
            form.Shown += (_, _) =>
            {
                Application.DoEvents();
                using var bitmap = new Bitmap(form.Width, form.Height);
                form.DrawToBitmap(bitmap, new Rectangle(Point.Empty, form.Size));
                bitmap.Save(path, System.Drawing.Imaging.ImageFormat.Png);
                Write($"Screenshot written to {path}");
                form.Close();
            };
            form.ShowDialog();
        }
    }

    /// <summary>Worst cases for the layout: very long titles, umlauts, emoji, many segments, no speech.</summary>
    private static IEnumerable<History.MeetingEntry> StressMeetings()
    {
        var day = new DateTime(2026, 12, 14);
        History.MeetingSegment Segment(int hour, int minutes) =>
            new(day.AddHours(hour), TimeSpan.FromMinutes(minutes), ["demo_system.m4a", "demo_mic.m4a"]);

        yield return new History.MeetingEntry("s1.md",
            "Quartalsplanung Vertrieb DACH mit Müller & Söhne Gebäudetechnik GmbH – Nachbesprechung der offenen Punkte aus dem Workshop vom Dienstag 🚀",
            day.AddHours(9), TimeSpan.FromMinutes(187),
            [Segment(9, 60), Segment(10, 60), Segment(11, 60), Segment(12, 7)],
            string.Concat(Enumerable.Repeat("Teilnehmer: Wir müssen die Rahmenvereinbarung bis Ende Januar verlängern, sonst läuft die Wartung für die Lüftungsanlagen in den Standorten Nord, Süd und West aus. ", 4)),
            "Parakeet TDT 0.6B Ultra", HasSummary: true);
        yield return new History.MeetingEntry("s2.md",
            "Kurz", day.AddHours(8), TimeSpan.FromSeconds(40), [Segment(8, 1)], "", "Parakeet TDT 0.6B Ultra", HasSummary: false);
        yield return new History.MeetingEntry("s3.md",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            day.AddDays(-30), TimeSpan.FromMinutes(5), [Segment(-700, 5)],
            "Ich:Einwortohneleerzeichendaslängeristalsdiezeileundtrotzdemnichtüberstehendarfwasauchimmerpassiertbleibtimrahmenbitte", "Whisper LargeV3Turbo", HasSummary: true);
    }

    /// <summary>Invented meetings for the history screenshot; nothing real ends up in the docs.</summary>
    private static IEnumerable<History.MeetingEntry> DemoMeetings()
    {
        var day = new DateTime(2026, 12, 14);
        History.MeetingSegment Segment(int hour, int minute, int minutes) =>
            new(day.AddHours(hour).AddMinutes(minute), TimeSpan.FromMinutes(minutes), ["demo_system.m4a", "demo_mic.m4a"]);

        yield return new History.MeetingEntry("demo-1.md",
            L.T("Product team weekly", "Weekly Produktteam"), day.AddHours(10), TimeSpan.FromMinutes(32),
            [Segment(10, 0, 32)],
            L.T("Me: Let's start with the release. Participants: The build is green, only the docs are missing. Me: Then we ship on Thursday…",
                "Ich: Dann fangen wir mit dem Release an. Teilnehmer: Der Build ist grün, nur die Doku fehlt noch. Ich: Dann liefern wir am Donnerstag aus…"),
            "Parakeet TDT 0.6B Ultra", HasSummary: true);
        yield return new History.MeetingEntry("demo-2.md",
            L.T("Customer call – network drives", "Kundentermin – Netzlaufwerke"), day.AddHours(8).AddMinutes(30), TimeSpan.FromMinutes(48),
            [Segment(8, 30, 20), Segment(9, 5, 28)],
            L.T("Participants: Since Monday the drives S and P are missing for two colleagues. Me: Are they in the right group?…",
                "Teilnehmer: Seit Montag fehlen bei zwei Kollegen die Laufwerke S und P. Ich: Sind die beiden in der richtigen Gruppe?…"),
            "Parakeet TDT 0.6B Ultra", HasSummary: false);
        yield return new History.MeetingEntry("demo-3.md",
            L.T("1:1 with Lisa", "1:1 mit Lisa"), day.AddDays(-1).AddHours(16), TimeSpan.FromMinutes(18),
            [Segment(-8, 0, 18)],
            L.T("Me: How did the onboarding go? Participants: Good, the checklist helped a lot…",
                "Ich: Wie lief das Onboarding? Teilnehmer: Gut, die Checkliste hat sehr geholfen…"),
            "Parakeet TDT 0.6B Ultra", HasSummary: true);
    }

    /// <summary>Reads the WAV that is still being recorded, as startup recovery would after a crash.</summary>
    private static string DescribeLiveWav(string directory)
    {
        var live = Directory.GetFiles(directory, "*.wav").OrderByDescending(File.GetLastWriteTimeUtc).FirstOrDefault();
        if (live is null) return "no WAV found";

        try
        {
            using var stream = new FileStream(live, FileMode.Open, FileAccess.Read, FileShare.ReadWrite);
            using var reader = new NAudio.Wave.WaveFileReader(stream);
            return $"{Path.GetFileName(live)} readable mid-recording, {reader.TotalTime.TotalSeconds:0.0}s";
        }
        catch (Exception ex)
        {
            return $"FAILED: {ex.Message}";
        }
    }

    private static async Task TranscribeAsync(AppConfig config, string path)
    {
        Section($"Transcribing {path}");
        if (!File.Exists(path))
        {
            Write("File not found.");
            return;
        }

        var temp = Path.Combine(Path.GetTempPath(), $"ms-selftest-{Guid.NewGuid():N}.wav");
        var converted = AudioConverter.Convert(path, temp);
        if (converted is null)
        {
            Write("Conversion failed.");
            return;
        }

        Write($"Converted: {converted.Duration.TotalSeconds:0.0}s @16kHz mono, " +
              $"peak RMS {converted.Envelope.DefaultIfEmpty(0).Max():0.0000}");

        using var transcriber = ITranscriber.Create(config.Transcription);
        var progress = new Progress<string>(Write);
        var started = DateTime.UtcNow;

        var segments = await transcriber
            .TranscribeAsync(converted, "Speaker", progress, CancellationToken.None)
            .ConfigureAwait(false);

        Write($"Model '{config.Transcription.ModelLabel}' produced {segments.Count} segment(s) " +
              $"in {(DateTime.UtcNow - started).TotalSeconds:0.0}s.");

        foreach (var segment in segments)
        {
            Write($"  [{segment.Start:hh\\:mm\\:ss}-{segment.End:hh\\:mm\\:ss}] {segment.Text}");
        }

        WriteSampleNote(config, path, converted.Duration, segments);

        try
        {
            File.Delete(temp);
        }
        catch
        {
            // Temp cleanup is best effort.
        }
    }

    /// <summary>Renders the note into a throwaway vault so formatting can be checked safely.</summary>
    private static void WriteSampleNote(
        AppConfig config,
        string sourcePath,
        TimeSpan duration,
        IReadOnlyList<TranscriptSegment> segments)
    {
        Section("Note preview");

        var sandbox = Path.Combine(Path.GetTempPath(), "noforgetti-selftest", "vault");
        Directory.CreateDirectory(sandbox);

        var preview = new AppConfig
        {
            Vault = new VaultConfig { Root = sandbox, NotePathTemplate = config.Vault.NotePathTemplate },
            Notes = config.Notes,
            Recording = config.Recording,
            Transcription = config.Transcription,
        };

        var startedAt = DateTimeOffset.Now - duration;
        var recording = new RecordingResult(
            Path.GetFileNameWithoutExtension(sourcePath),
            startedAt,
            startedAt + duration,
            sourcePath,
            null) { IsManualImport = true };

        var notePath = new Notes.NoteWriter(preview).Write(recording, segments);
        Write($"Written to {notePath}");
        Write("");
        Write(File.ReadAllText(notePath));
    }

    private static void ReportTrack(string label, string? path)
    {
        if (path is null)
        {
            Write($"{label}: not captured");
            return;
        }

        Write($"{label}: {new FileInfo(path).Length / 1024.0:0} KB — {path}");
    }

    private static string Describe(MMDevice? device)
    {
        if (device is null) return "<none>";

        using (device)
        {
            return device.FriendlyName;
        }
    }

    private static void Section(string title)
    {
        Write("");
        Write($"=== {title} ===");
    }

    /// <summary>
    /// Prints build identity without touching audio devices or config, so it doubles as a
    /// cheap "does this executable actually run here?" check for the build script.
    /// </summary>
    private static void WriteVersion()
    {
        var assembly = typeof(SelfTest).Assembly;
        var version = assembly.GetName().Version?.ToString() ?? "unknown";
        var runtime = System.Runtime.InteropServices.RuntimeInformation.FrameworkDescription;
        var arch = System.Runtime.InteropServices.RuntimeInformation.ProcessArchitecture;

        Console.WriteLine($"Noforgetti {version} ({runtime}, {arch})");
    }

    private static void WriteUsage()
    {
        Console.WriteLine("Noforgetti — records calls (Teams, Zoom, Google Meet, Webex, 3CX, WhatsApp and many more) and writes transcripts as Markdown notes.");
        Console.WriteLine();
        Console.WriteLine("  Noforgetti.exe                    Start in the system tray (normal use).");
        Console.WriteLine("  Noforgetti.exe --version          Print version and exit.");
        Console.WriteLine("  Noforgetti.exe --selftest [secs]  Check devices and detection, record, compress.");
        Console.WriteLine("  Noforgetti.exe --transcribe <f> [model]  Transcribe an audio file (model: Parakeet, Cohere, Canary, SenseVoice, Omnilingual, Whisper).");
        Console.WriteLine("  Noforgetti.exe --summarize <note> [provider]  Summarise a note into itself (provider: Ollama, ChatGPT, Claude or an API-key provider such as OpenRouter).");
        Console.WriteLine("  Noforgetti.exe --start-recording  Start recording in the running instance.");
        Console.WriteLine("  Noforgetti.exe --stop-recording   Stop recording in the running instance.");
        Console.WriteLine("  Noforgetti.exe --toggle-recording Start or stop recording in the running instance.");
        Console.WriteLine("  Noforgetti.exe --install [--silent]    Install or update for the current user.");
        Console.WriteLine("  Noforgetti.exe --uninstall [--silent]  Remove Noforgetti (transcripts stay).");
        Console.WriteLine("  Noforgetti.exe --screenshot <dir> <de|en>  Render the settings window to PNGs.");
        Console.WriteLine();
        Console.WriteLine(@"Config and logs live in %APPDATA%\Noforgetti.");
    }

    private static void Write(string line)
    {
        Report.AppendLine(line);
        Console.WriteLine(line);
    }
}
