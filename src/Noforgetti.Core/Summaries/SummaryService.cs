using System.Diagnostics;
using System.Text;
using System.Text.RegularExpressions;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;

namespace Noforgetti.Summaries;

/// <summary>
/// Summarises a Noforgetti note with a local Ollama model, the ChatGPT plan, Claude or another
/// API-key provider and writes the result into the note, between the title and the transcript,
/// like the summary at the top of a meeting protocol. Summarising again replaces that section;
/// the rest of the note stays byte-identical.
/// </summary>
internal sealed partial class SummaryService(SummaryConfig config)
{
    private bool UsesClaude => config.Provider.Equals("Claude", StringComparison.OrdinalIgnoreCase);

    private bool UsesChatGpt => config.Provider.Equals("ChatGPT", StringComparison.OrdinalIgnoreCase);

    /// <summary>
    /// Summarises the note, writes the summary into it and returns the summary text. Failures
    /// worth showing to the user are <see cref="InvalidOperationException"/>s with a localised
    /// message; cancellation throws <see cref="OperationCanceledException"/>.
    /// </summary>
    public async Task<string> SummarizeAsync(string notePath, IProgress<string>? progress, CancellationToken token)
    {
        var (text, _) = ReadNote(notePath);
        var german = IsGerman(text);
        var transcript = ExtractTranscript(text);
        if (!SpeakerLine().IsMatch(transcript))
        {
            throw new InvalidOperationException(L.T(
                "The note contains no transcript to summarise.",
                "Die Notiz enthält kein Transkript, das sich zusammenfassen ließe."));
        }

        var watch = Stopwatch.StartNew();
        string summary, source;

        if (UsesClaude)
        {
            Log.Info($"Summarising {transcript.Length} characters ({(german ? "de" : "en")}) with Claude {config.ClaudeModel}");
            progress?.Report(L.T($"Claude ({config.ClaudeModel}) is summarising the meeting…", $"Claude ({config.ClaudeModel}) fasst das Meeting zusammen …"));
            (summary, var model) = await ClaudeSummarizer.SummarizeAsync(config, Instructions(german), transcript, token).ConfigureAwait(false);
            source = $"Claude ({model})";
        }
        else if (ApiSummarizer.Find(config.Provider) is { } api)
        {
            Log.Info($"Summarising {transcript.Length} characters ({(german ? "de" : "en")}) with {api.Name} {ApiSummarizer.ModelFor(config, api)}");
            progress?.Report(L.T($"{api.Name} is summarising the meeting…", $"{api.Name} fasst das Meeting zusammen …"));
            (summary, var model) = await ApiSummarizer.SummarizeAsync(config, api, Instructions(german), transcript, token).ConfigureAwait(false);
            source = $"{api.Name} ({model})";
        }
        else if (UsesChatGpt)
        {
            Log.Info($"Summarising {transcript.Length} characters ({(german ? "de" : "en")}) with ChatGPT {config.ChatGptModel}");
            // OpenAI asks apps to say when a request uses the ChatGPT plan.
            progress?.Report(L.T("ChatGPT is summarising the meeting (using your ChatGPT plan)…", "ChatGPT fasst das Meeting zusammen (über dein ChatGPT-Abo) …"));
            (summary, var model) = await ChatGptSummarizer.SummarizeAsync(config, Instructions(german), transcript, token).ConfigureAwait(false);
            source = $"ChatGPT ({model})";
        }
        else
        {
            summary = await SummarizeWithOllamaAsync(transcript, german, progress, token).ConfigureAwait(false);
            source = $"Ollama ({config.OllamaModel})";
        }

        summary = Clean(summary);
        if (summary.Length == 0)
        {
            throw new InvalidOperationException(L.T("The model returned an empty summary.", "Das Modell hat eine leere Zusammenfassung geliefert."));
        }

        token.ThrowIfCancellationRequested();
        progress?.Report(L.T("Writing the summary into the note…", "Zusammenfassung wird in die Notiz geschrieben …"));

        // Read again: a long run can overlap with the pipeline appending the next meeting to this note.
        var (current, bom) = ReadNote(notePath);
        WriteNote(notePath, ApplySummary(current, summary, source, DateTime.Now), bom);

        Log.Info($"Summary by {source} written to {notePath} after {watch.Elapsed.TotalSeconds:0} s");
        return summary;
    }

    /// <summary>Null when the provider is reachable and the model available, otherwise a short localised error.</summary>
    public Task<string?> TestConnectionAsync(CancellationToken token) =>
        UsesClaude ? ClaudeSummarizer.TestAsync(config, token)
        : ApiSummarizer.Find(config.Provider) is { } api ? ApiSummarizer.TestAsync(config, api, token)
        : UsesChatGpt ? ChatGptSummarizer.TestAsync(config, token)
        : OllamaSummarizer.TestAsync(config, token);

    /// <summary>True when the note already has a summary section written by Noforgetti.</summary>
    public static bool HasSummary(string noteText) => FindSummary(noteText) is not null;

    private async Task<string> SummarizeWithOllamaAsync(string transcript, bool german, IProgress<string>? progress, CancellationToken token)
    {
        var chunks = SplitTranscript(transcript, OllamaSummarizer.ChunkLength(config.OllamaContextTokens));
        Log.Info($"Summarising {transcript.Length} characters ({(german ? "de" : "en")}) in {chunks.Count} part(s) with Ollama {config.OllamaModel}");

        if (chunks.Count == 1)
        {
            progress?.Report(L.T($"{config.OllamaModel} is summarising the meeting…", $"{config.OllamaModel} fasst das Meeting zusammen …"));
            return await OllamaSummarizer.ChatAsync(config, Instructions(german), transcript, token).ConfigureAwait(false);
        }

        // Map-reduce: summarise each part, then combine the part summaries, so long meetings fit the context window.
        var parts = new List<string>();
        for (var i = 0; i < chunks.Count; i++)
        {
            progress?.Report(L.T($"Summarising part {i + 1} of {chunks.Count}…", $"Teil {i + 1} von {chunks.Count} wird zusammengefasst …"));
            var part = await OllamaSummarizer.ChatAsync(config, PartInstructions(german), chunks[i], token).ConfigureAwait(false);
            parts.Add($"{(german ? "Teil" : "Part")} {i + 1}:\n{part.Trim()}");
        }

        progress?.Report(L.T("Combining the parts…", "Teile werden zusammengeführt …"));
        return await OllamaSummarizer.ChatAsync(config, Instructions(german), string.Join("\n\n", parts), token).ConfigureAwait(false);
    }

    // Noforgetti writes notes in the Windows display language; older notes only show it in the speaker labels.
    internal static bool IsGerman(string noteText) => GermanTranscriptHeading().IsMatch(noteText) || GermanSpeaker().IsMatch(noteText);

    /// <summary>The note without frontmatter and without an earlier summary: what the model gets to read.</summary>
    internal static string ExtractTranscript(string noteText)
    {
        var body = Frontmatter().Replace(noteText, "", 1);
        if (FindSummary(body) is { } summary) body = body.Remove(summary.Start, summary.End - summary.Start);
        return body.Trim();
    }

    /// <summary>Splits at line breaks into parts of at most <paramref name="maxLength"/> characters (a single longer line stays whole).</summary>
    internal static IReadOnlyList<string> SplitTranscript(string transcript, int maxLength)
    {
        if (transcript.Length <= maxLength) return [transcript];

        var chunks = new List<string>();
        var current = new StringBuilder();
        foreach (var line in transcript.ReplaceLineEndings("\n").Split('\n'))
        {
            if (current.Length + line.Length + 1 > maxLength && current.Length > 0)
            {
                chunks.Add(current.ToString());
                current.Clear();
            }
            current.Append(line).Append('\n');
        }
        if (current.Length > 0) chunks.Add(current.ToString());
        return chunks;
    }

    /// <summary>
    /// Replaces Noforgetti's summary section, or inserts one right before the transcript heading.
    /// Everything else in the note is left exactly as it was, line endings included.
    /// </summary>
    internal static string ApplySummary(string noteText, string summary, string source, DateTime now)
    {
        var german = IsGerman(noteText);
        var nl = noteText.Contains("\r\n") ? "\r\n" : "\n";
        var footer = german
            ? $"_Automatisch erstellt mit {source} am {now:yyyy-MM-dd HH:mm}. Bitte vor dem Weitergeben prüfen._"
            : $"_Generated by {source} on {now:yyyy-MM-dd HH:mm}. Please review before sharing._";
        var block = string.Join(nl, german ? "## Zusammenfassung" : "## Summary", "", summary.Trim().ReplaceLineEndings(nl), "", footer) + nl;

        if (FindSummary(noteText) is { } existing)
        {
            return noteText[..existing.Start] + block + noteText[existing.End..];
        }

        var transcript = TranscriptHeading().Match(noteText);
        if (transcript.Success) return noteText.Insert(transcript.Index, block + nl);

        // A note without a transcript heading (written by hand): append, as the example scripts did.
        return noteText + (noteText.EndsWith('\n') ? nl : nl + nl) + block;
    }

    /// <summary>
    /// A "## Summary"/"## Zusammenfassung" heading counts as ours only when our footer line
    /// follows before the next level-2 heading; the section runs up to and including that footer.
    /// </summary>
    private static (int Start, int End)? FindSummary(string noteText)
    {
        foreach (Match heading in SummaryHeading().Matches(noteText))
        {
            var after = heading.Index + heading.Length;
            var footer = SummaryFooter().Match(noteText, after);
            if (!footer.Success) return null;

            var next = SectionHeading().Match(noteText, after);
            if (!next.Success || next.Index > footer.Index) return (heading.Index, footer.Index + footer.Length);
        }
        return null;
    }

    private static string Clean(string summary)
    {
        summary = ThinkBlock().Replace(summary, "");
        // A level-1/2 heading from the model would end the section early, so re-summarising could no longer find it.
        return TopLevelHeading().Replace(summary, "###").Trim();
    }

    internal static (string Text, bool Bom) ReadNote(string path)
    {
        if (!File.Exists(path)) throw new InvalidOperationException(L.T($"Note not found: {path}", $"Notiz nicht gefunden: {path}"));

        var bytes = File.ReadAllBytes(path);
        var bom = bytes.AsSpan().StartsWith(Encoding.UTF8.Preamble);
        try
        {
            // Strict decoding: rewriting a non-UTF-8 note would silently replace characters.
            return (new UTF8Encoding(false, throwOnInvalidBytes: true).GetString(bytes, bom ? 3 : 0, bytes.Length - (bom ? 3 : 0)), bom);
        }
        catch (DecoderFallbackException)
        {
            throw new InvalidOperationException(L.T("The note is not UTF-8 text and was left unchanged.", "Die Notiz ist kein UTF-8-Text und wurde nicht verändert."));
        }
    }

    internal static void WriteNote(string path, string text, bool bom)
    {
        // Write beside the note and swap it in, so a crash or a full disk cannot leave half a note behind.
        var temp = path + ".summary.tmp";
        try
        {
            File.WriteAllText(temp, text, new UTF8Encoding(bom));
            File.Move(temp, path, overwrite: true);
        }
        finally
        {
            if (File.Exists(temp)) File.Delete(temp);
        }
    }

    private static string Instructions(bool german) => german ? GermanInstructions : EnglishInstructions;

    private static string PartInstructions(bool german) => german
        ? "Fasse diesen Teil eines Meeting-Transkripts in Stichpunkten zusammen: Themen, Entscheidungen, Aufgaben mit Verantwortlichen, offene Fragen. Erfinde nichts. Antworte auf Deutsch."
        : "Summarise this part of a meeting transcript as bullet points: topics, decisions, action items with owners, open questions. Do not invent anything. Answer in English.";

    private const string GermanInstructions = """
        Du bekommst das Transkript eines Teams-Meetings. "Ich" ist die Person, die das Meeting aufgenommen hat, "Teilnehmer" sind alle anderen.
        Das Transkript stammt aus einer automatischen Spracherkennung: Einzelne Wörter, Namen und Fachbegriffe können falsch erkannt sein, manche Passagen fehlen. Erschließe die Bedeutung aus dem Zusammenhang, erfinde aber nichts, was nicht gesagt wurde. Wenn etwas unklar bleibt, schreib das.
        Antworte auf Deutsch in Markdown mit genau diesen Abschnitten und lass einen Abschnitt weg, wenn es dazu nichts gibt:
        ### Kurzfassung
        2 bis 4 Sätze.
        ### Entscheidungen
        ### Aufgaben
        Als Checkliste "- [ ] Wer: Was (bis wann, falls genannt)".
        ### Offene Fragen
        Keine Einleitung und kein Schlusssatz.
        """;

    private const string EnglishInstructions = """
        You receive the transcript of a Teams meeting. "Me" is the person who recorded it, "Participants" are everyone else.
        The transcript comes from automatic speech recognition: single words, names and terms may be misheard and some passages may be missing. Infer the meaning from context, but do not invent anything that was not said. If something stays unclear, say so.
        Answer in English, in Markdown, with exactly these sections, leaving out a section when there is nothing for it:
        ### Short summary
        2 to 4 sentences.
        ### Decisions
        ### Action items
        As a checklist "- [ ] Who: What (by when, if mentioned)".
        ### Open questions
        No introduction and no closing sentence.
        """;

    [GeneratedRegex(@"\A---\r?\n.*?\r?\n---[ \t]*(?:\r?\n|\z)", RegexOptions.Singleline)]
    private static partial Regex Frontmatter();

    [GeneratedRegex(@"^## Transkript\b", RegexOptions.Multiline)]
    private static partial Regex GermanTranscriptHeading();

    [GeneratedRegex(@"\*\*(?:\[[^\]]*\] )?(?:Ich|Teilnehmer):\*\*")]
    private static partial Regex GermanSpeaker();

    [GeneratedRegex(@"\*\*(?:\[[^\]]*\] )?[^*\r\n]+:\*\*")]
    private static partial Regex SpeakerLine();

    [GeneratedRegex(@"^## (?:Transcript|Transkript)[ \t]*\r?$", RegexOptions.Multiline)]
    private static partial Regex TranscriptHeading();

    [GeneratedRegex(@"^## (?:Summary|Zusammenfassung)[ \t]*(?:\r?\n|\z)", RegexOptions.Multiline)]
    private static partial Regex SummaryHeading();

    [GeneratedRegex(@"^_(?:Generated by|Automatisch erstellt mit) .*_[ \t]*(?:\r?\n|\z)", RegexOptions.Multiline)]
    private static partial Regex SummaryFooter();

    [GeneratedRegex(@"^## ", RegexOptions.Multiline)]
    private static partial Regex SectionHeading();

    [GeneratedRegex(@"^#{1,2}(?=[ \t])", RegexOptions.Multiline)]
    private static partial Regex TopLevelHeading();

    [GeneratedRegex(@"<think>.*?</think>", RegexOptions.Singleline)]
    private static partial Regex ThinkBlock();
}
