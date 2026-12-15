namespace Noforgetti.Configuration;

/// <summary>Optional meeting summary, written into the note above the transcript.</summary>
public sealed class SummaryConfig
{
    /// <summary>Summarise every meeting automatically right after its note is written.</summary>
    public bool AutoSummarize { get; set; } = false;

    /// <summary>Open the note in the default editor for .md files once its summary is written.</summary>
    public bool OpenWhenDone { get; set; } = false;

    /// <summary>
    /// "Ollama" (a local model, nothing leaves the PC), "ChatGPT" (the user's ChatGPT plan via
    /// Sign in with ChatGPT; the transcript is sent to OpenAI), "Claude" (Anthropic's API with an
    /// API key) or one of the API-key providers in ApiSummarizer.Providers (OpenRouter, OpenAI,
    /// Gemini, Mistral, Groq, DeepSeek, xAI, Custom); the transcript goes to that provider.
    /// </summary>
    public string Provider { get; set; } = "Ollama";

    /// <summary>ChatGPT model slug; empty = the first model OpenAI offers for the plan.</summary>
    public string ChatGptModel { get; set; } = "";

    /// <summary>
    /// The user agreed that automatic summaries may use their ChatGPT plan in the background.
    /// OpenAI's terms require express consent for that.
    /// </summary>
    public bool ChatGptBackgroundConsent { get; set; } = false;

    /// <summary>Base address of the Ollama server.</summary>
    public string OllamaEndpoint { get; set; } = "http://localhost:11434";

    /// <summary>Ollama model name, as shown by "ollama list".</summary>
    public string OllamaModel { get; set; } = "qwen2.5:7b";

    /// <summary>Context window requested from Ollama (num_ctx). Longer transcripts are summarised in parts.</summary>
    public int OllamaContextTokens { get; set; } = 32768;

    /// <summary>Claude model ID.</summary>
    public string ClaudeModel { get; set; } = "claude-opus-5-5";

    /// <summary>
    /// Anthropic API key, encrypted for the current Windows user (DPAPI, base64). Empty = use
    /// ANTHROPIC_API_KEY or an "ant auth login" profile. Never put the key here in plain text.
    /// </summary>
    public string ClaudeApiKeyProtected { get; set; } = "";

    /// <summary>Model per API-key provider (key: provider ID such as "OpenRouter"). Missing = its default.</summary>
    public Dictionary<string, string> ApiModels { get; set; } = [];

    /// <summary>API key per provider, encrypted like <see cref="ClaudeApiKeyProtected"/>. Never in plain text.</summary>
    public Dictionary<string, string> ApiKeysProtected { get; set; } = [];

    /// <summary>Base address of an own OpenAI-compatible server, e.g. http://localhost:1234/v1 (LM Studio).</summary>
    public string CustomEndpoint { get; set; } = "";
}
