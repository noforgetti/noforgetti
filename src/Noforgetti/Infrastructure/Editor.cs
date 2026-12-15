using System.ComponentModel;
using System.Diagnostics;

namespace Noforgetti.Infrastructure;

/// <summary>Opens a note in whatever the user opens .md files with.</summary>
internal static class Editor
{
    public static void Open(string path)
    {
        try
        {
            Process.Start(new ProcessStartInfo(path) { UseShellExecute = true });
        }
        catch (Win32Exception)
        {
            // No program is registered for .md on this PC.
            Process.Start(new ProcessStartInfo("notepad.exe", $"\"{path}\"") { UseShellExecute = true });
        }
    }
}
