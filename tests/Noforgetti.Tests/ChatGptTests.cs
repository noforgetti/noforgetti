using System.Text;
using Noforgetti.Summaries;

namespace Noforgetti.Tests;

public class ChatGptTests
{
    private static Stream Sse(params string[] events) =>
        new MemoryStream(Encoding.UTF8.GetBytes(string.Concat(events.Select(e => $"event: x\ndata: {e}\n\n"))));

    [Fact]
    public void Pkce_challenge_is_base64url_sha256_without_padding()
    {
        // Value computed independently with .NET's SHA256 in PowerShell.
        Assert.Equal("S1eZ-f9w2UXT38VD3weDc4JFPjK2tShFsMPlMovb3gQ", ChatGptAccount.Challenge("dBjftJeZ4CVP-mJ92K9pdKbbrhdD3x9vUJnXDSl7JuA"));
    }

    [Fact]
    public void Only_the_callback_path_is_accepted()
    {
        var query = ChatGptAccount.ParseCallback("GET /auth/callback?code=abc&state=s%2F1&client_id=oaiapp_1 HTTP/1.1");
        Assert.NotNull(query);
        Assert.Equal("abc", query["code"]);
        Assert.Equal("s/1", query["state"]);
        Assert.Equal("oaiapp_1", query["client_id"]);

        Assert.Null(ChatGptAccount.ParseCallback("GET /favicon.ico HTTP/1.1"));
        Assert.Null(ChatGptAccount.ParseCallback("GET /callback?code=abc HTTP/1.1"));
        Assert.Null(ChatGptAccount.ParseCallback(""));
    }

    [Fact]
    public void Jwt_payload_is_decoded_with_base64url_and_missing_padding()
    {
        var payload = Convert.ToBase64String(Encoding.UTF8.GetBytes("{\"email\":\"anna@example.com\",\"nonce\":\"n?>\"}"))
            .TrimEnd('=').Replace('+', '-').Replace('/', '_');
        var claims = ChatGptAccount.DecodeJwt($"header.{payload}.signature");

        Assert.Equal("anna@example.com", claims.GetProperty("email").GetString());
        Assert.Throws<FormatException>(() => ChatGptAccount.DecodeJwt("not-a-jwt"));
    }

    [Fact]
    public async Task Stream_text_is_returned_only_after_completed()
    {
        var text = await ChatGptSummarizer.ReadStreamAsync(Sse(
            "{\"type\":\"response.created\"}",
            "{\"type\":\"response.output_text.delta\",\"delta\":\"## Ent\"}",
            "{\"type\":\"response.output_text.delta\",\"delta\":\"scheidungen\"}",
            "{\"type\":\"response.completed\",\"response\":{}}"), CancellationToken.None);

        Assert.Equal("## Entscheidungen", text);
    }

    [Fact]
    public async Task A_stream_that_stops_early_never_yields_a_half_summary()
    {
        var error = await Assert.ThrowsAsync<InvalidOperationException>(() => ChatGptSummarizer.ReadStreamAsync(Sse(
            "{\"type\":\"response.output_text.delta\",\"delta\":\"Halbe Zusa\"}"), CancellationToken.None));
        Assert.DoesNotContain("Halbe", error.Message);
    }

    [Fact]
    public async Task Failed_incomplete_refused_and_empty_streams_are_errors()
    {
        var limit = await Assert.ThrowsAsync<InvalidOperationException>(() => ChatGptSummarizer.ReadStreamAsync(Sse(
            "{\"type\":\"response.failed\",\"response\":{\"error\":{\"code\":\"subscription_sharing_usage_limit_exceeded\",\"message\":\"limit\"}}}"), CancellationToken.None));
        Assert.Contains("chatgpt.com/settings/usage", limit.Message);

        await Assert.ThrowsAsync<InvalidOperationException>(() => ChatGptSummarizer.ReadStreamAsync(Sse(
            "{\"type\":\"response.incomplete\",\"response\":{\"incomplete_details\":{\"reason\":\"max_output_tokens\"}}}"), CancellationToken.None));
        await Assert.ThrowsAsync<InvalidOperationException>(() => ChatGptSummarizer.ReadStreamAsync(Sse(
            "{\"type\":\"response.refusal.delta\",\"delta\":\"No.\"}", "{\"type\":\"response.completed\"}"), CancellationToken.None));
        await Assert.ThrowsAsync<InvalidOperationException>(() => ChatGptSummarizer.ReadStreamAsync(Sse(
            "{\"type\":\"response.completed\"}"), CancellationToken.None));
        await Assert.ThrowsAsync<InvalidOperationException>(() => ChatGptSummarizer.ReadStreamAsync(Sse(
            "{\"type\":\"error\",\"error\":{\"code\":\"server_error\",\"message\":\"boom\"}}"), CancellationToken.None));
    }

    [Fact]
    public void Error_bodies_are_read_in_both_shapes_and_as_plain_text()
    {
        Assert.Equal(("subscription_sharing_user_not_eligible", "nope"),
            ChatGptSummarizer.ReadError("{\"error\":{\"code\":\"subscription_sharing_user_not_eligible\",\"message\":\"nope\"}}"));
        Assert.Equal((null, "Region not supported"), ChatGptSummarizer.ReadError("{\"detail\":\"Region not supported\"}"));
        Assert.Equal((null, "<html>bad gateway</html>"), ChatGptSummarizer.ReadError("<html>bad gateway</html>"));
    }

    [Fact]
    public void Known_error_codes_get_their_own_explanation()
    {
        Assert.Contains("Business", ChatGptSummarizer.Failure(403, "subscription_sharing_user_not_eligible", null).Message);
        Assert.Contains("boom", ChatGptSummarizer.Failure(500, null, "boom").Message);
        Assert.Contains("HTTP 502", ChatGptSummarizer.Failure(502, null, null).Message);
    }

    [Fact]
    public void Model_list_shows_only_listed_models_in_order()
    {
        var models = ChatGptSummarizer.ParseModels("""
            {"models":[
              {"slug":"gpt-a","display_name":"GPT A","visibility":"list"},
              {"slug":"gpt-hidden","display_name":"Hidden","visibility":"hide"},
              {"slug":"gpt-b"},
              {"display_name":"no slug"}
            ]}
            """);

        Assert.Equal(["gpt-a", "gpt-b"], models.Select(m => m.Slug));
        Assert.Equal("gpt-b", models[1].Name);
        Assert.Empty(ChatGptSummarizer.ParseModels("{}"));
    }
}
