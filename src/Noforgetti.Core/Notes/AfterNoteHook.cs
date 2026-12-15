using System.Diagnostics;
using System.Text;
using Noforgetti.Infrastructure;

namespace Noforgetti.Notes;

/// <summary>
/// Runs the user's Notes.AfterNoteCommand once a note is written, e.g. a script that has the
/// transcript summarised or filed somewhere. Meeting titles come from whoever organised the call,
/// so they are never spliced into a shell command line: the command runs without cmd.exe, each
/// placeholder becomes one properly quoted argument, and the values are also passed as
/// environment variables.
/// </summary>
internal static class AfterNoteHook
{
    public static void Run(string commandTemplate, string notePath, string title, DateTimeOffset startedAt)
    {
        if (string.IsNullOrWhiteSpace(commandTemplate)) return;

        var date = startedAt.ToString("yyyy-MM-dd");
        var (fileName, arguments) = Build(commandTemplate, notePath, title, date);

        _ = Task.Run(async () =>
        {
            try
            {
                var start = new ProcessStartInfo(fileName, arguments)
                {
                    UseShellExecute = false,
                    CreateNoWindow = true,
                    RedirectStandardOutput = true,
                    RedirectStandardError = true,
                    WorkingDirectory = Path.GetDirectoryName(notePath) ?? Environment.CurrentDirectory,
                };
                start.Environment["NOFORGETTI_NOTE"] = notePath;
                start.Environment["NOFORGETTI_TITLE"] = title;
                start.Environment["NOFORGETTI_DATE"] = date;

                using var process = Process.Start(start) ?? throw new InvalidOperationException("The process did not start.");
                var output = process.StandardOutput.ReadToEndAsync();
                var error = process.StandardError.ReadToEndAsync();
                await Task.WhenAll(output, error, process.WaitForExitAsync()).ConfigureAwait(false);

                var text = (output.Result + error.Result).Trim();
                if (text.Length > 2000) text = text[..2000] + "…";
                Log.Info($"After-note command exited with code {process.ExitCode}.{(text.Length > 0 ? " Output: " + text : "")}");
            }
            catch (Exception ex)
            {
                Log.Warn($"After-note command '{fileName}' failed: {ex.Message}");
            }
        });
    }

    /// <summary>Splits off the program and fills {note}, {title} and {date} as quoted arguments.</summary>
    internal static (string FileName, string Arguments) Build(string template, string notePath, string title, string date)
    {
        template = template.Trim();

        string fileName;
        string rest;
        if (template.StartsWith('"'))
        {
            var end = template.IndexOf('"', 1);
            fileName = end < 0 ? template[1..] : template[1..end];
            rest = end < 0 ? "" : template[(end + 1)..];
        }
        else
        {
            var space = template.IndexOf(' ');
            fileName = space < 0 ? template : template[..space];
            rest = space < 0 ? "" : template[(space + 1)..];
        }

        var arguments = rest.Trim()
            .Replace("{note}", Quote(notePath), StringComparison.OrdinalIgnoreCase)
            .Replace("{title}", Quote(title), StringComparison.OrdinalIgnoreCase)
            .Replace("{date}", Quote(date), StringComparison.OrdinalIgnoreCase);

        return (fileName, arguments);
    }

    /// <summary>Quotes one argument so CommandLineToArgvW gives it back unchanged.</summary>
    internal static string Quote(string value)
    {
        var builder = new StringBuilder("\"");
        var backslashes = 0;

        foreach (var c in value)
        {
            if (c == '\\')
            {
                backslashes++;
                continue;
            }

            if (c == '"')
            {
                builder.Append('\\', backslashes * 2 + 1).Append('"');
            }
            else
            {
                builder.Append('\\', backslashes).Append(c);
            }

            backslashes = 0;
        }

        return builder.Append('\\', backslashes * 2).Append('"').ToString();
    }
}
