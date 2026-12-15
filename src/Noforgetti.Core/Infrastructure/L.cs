using System.Globalization;
using System.Text.Json;

namespace Noforgetti.Infrastructure;

/// <summary>
/// User-facing text in English and German. Both languages sit side by side at the call site, so
/// nothing can drift out of sync. The language is the one chosen in the settings, or the Windows
/// display language when set to automatic.
/// </summary>
internal static class L
{
    private static bool? _german;

    public static bool German => _german ??= CultureInfo.CurrentUICulture.TwoLetterISOLanguageName.Equals("de", StringComparison.OrdinalIgnoreCase);

    public static string T(string english, string german) => German ? german : english;

    /// <summary>"de", "en" or anything else for the Windows language. Call before any text is created.</summary>
    public static void UseLanguage(string? language)
    {
        if (language is "de" or "en")
        {
            var culture = new CultureInfo(language == "de" ? "de-DE" : "en-US");
            CultureInfo.DefaultThreadCurrentUICulture = culture;
            CultureInfo.DefaultThreadCurrentCulture = culture;
            CultureInfo.CurrentUICulture = culture;
            CultureInfo.CurrentCulture = culture;
        }

        _german = null;
    }

    /// <summary>Reads UiLanguage from the settings file without building the config (which already uses text).</summary>
    public static string? ConfiguredLanguage()
    {
        try
        {
            if (!File.Exists(Paths.ConfigFile)) return null;

            using var document = JsonDocument.Parse(File.ReadAllText(Paths.ConfigFile), new JsonDocumentOptions
            {
                CommentHandling = JsonCommentHandling.Skip,
                AllowTrailingCommas = true,
            });

            foreach (var property in document.RootElement.EnumerateObject())
            {
                if (property.NameEquals("UiLanguage") && property.Value.ValueKind == JsonValueKind.String) return property.Value.GetString();
            }
        }
        catch
        {
            // A broken settings file is reported later by ConfigStore; the language just stays automatic.
        }

        return null;
    }
}
