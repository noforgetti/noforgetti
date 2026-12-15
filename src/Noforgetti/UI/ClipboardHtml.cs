using System.Runtime.Versioning;
using System.Text;

namespace Noforgetti.UI;

/// <summary>Puts text on the clipboard, optionally with HTML (CF_HTML) so Outlook and Teams keep the formatting.</summary>
[SupportedOSPlatform("windows")]
internal static class ClipboardHtml
{
    public static void Set(string text, string? html)
    {
        var data = new DataObject();
        data.SetData(DataFormats.UnicodeText, text);
        if (!string.IsNullOrEmpty(html)) data.SetData(DataFormats.Html, Wrap(html));
        Clipboard.SetDataObject(data, copy: true);
    }

    /// <summary>CF_HTML needs byte offsets of the fragment in a header in front of the document.</summary>
    internal static string Wrap(string html)
    {
        const string Header = "Version:0.9\r\nStartHTML:{0:D10}\r\nEndHTML:{1:D10}\r\nStartFragment:{2:D10}\r\nEndFragment:{3:D10}\r\n";
        const string Start = "<!--StartFragment-->";
        var document = $"<html><body>{Start}{html}<!--EndFragment--></body></html>";
        var headerLength = string.Format(Header, 0, 0, 0, 0).Length;
        var startFragment = headerLength + Encoding.UTF8.GetByteCount(document[..(document.IndexOf(Start, StringComparison.Ordinal) + Start.Length)]);
        var endFragment = headerLength + Encoding.UTF8.GetByteCount(document[..document.IndexOf("<!--EndFragment-->", StringComparison.Ordinal)]);
        return string.Format(Header, headerLength, headerLength + Encoding.UTF8.GetByteCount(document), startFragment, endFragment) + document;
    }
}
