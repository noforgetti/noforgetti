using System.Runtime.InteropServices;
using Noforgetti.Notes;

namespace Noforgetti.Tests;

public class AfterNoteHookTests
{
    [Fact]
    public void Splits_off_the_program_and_quotes_each_placeholder()
    {
        var (file, arguments) = AfterNoteHook.Build(
            @"powershell -NoProfile -File C:\Scripts\summarize.ps1 -Note {note} -Title {title} -Date {date}",
            @"C:\Notes\2026-12-14 Weekly.md", "Weekly", "2026-12-14");

        Assert.Equal("powershell", file);
        Assert.Equal(
            @"-NoProfile -File C:\Scripts\summarize.ps1 -Note ""C:\Notes\2026-12-14 Weekly.md"" -Title ""Weekly"" -Date ""2026-12-14""",
            arguments);
    }

    [Fact]
    public void Accepts_a_quoted_program_path_with_spaces()
    {
        var (file, arguments) = AfterNoteHook.Build(@"""C:\Program Files\Tool\tool.exe"" {note}", @"C:\n.md", "t", "d");

        Assert.Equal(@"C:\Program Files\Tool\tool.exe", file);
        Assert.Equal(@"""C:\n.md""", arguments);
    }

    [Theory]
    [InlineData(@"Budget"" & calc & """)]                 // breaking out of quotes into cmd syntax
    [InlineData(@"%PATH% ^& whoami | evil")]             // cmd metacharacters and variable expansion
    [InlineData(@"trailing backslash \")]               // would otherwise escape the closing quote
    [InlineData(@"C:\dir\""quoted\"" \\ end\\")]          // backslash runs before quotes
    [InlineData(@"Ünïcödé – „Titel“")]
    public void A_hostile_meeting_title_comes_back_as_exactly_one_unchanged_argument(string title)
    {
        var (_, arguments) = AfterNoteHook.Build("tool.exe {title}", @"C:\n.md", title, "d");

        // CommandLineToArgvW is how the started program will split its command line.
        var parsed = SplitCommandLine("tool.exe " + arguments);

        Assert.Equal(["tool.exe", title], parsed);
    }

    private static string[] SplitCommandLine(string commandLine)
    {
        var pointer = CommandLineToArgvW(commandLine, out var count);
        try
        {
            var result = new string[count];
            for (var i = 0; i < count; i++)
            {
                result[i] = Marshal.PtrToStringUni(Marshal.ReadIntPtr(pointer, i * IntPtr.Size))!;
            }

            return result;
        }
        finally
        {
            LocalFree(pointer);
        }
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr CommandLineToArgvW(string commandLine, out int count);

    [DllImport("kernel32.dll")]
    private static extern IntPtr LocalFree(IntPtr memory);
}
