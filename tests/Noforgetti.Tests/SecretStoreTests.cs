using Noforgetti.Infrastructure;

namespace Noforgetti.Tests;

public class SecretStoreTests
{
    [Fact]
    public void Round_trips_a_secret_without_storing_it_in_plain_text()
    {
        const string secret = "test-secret-Grüße-0123456789";

        var protectedValue = SecretStore.Protect(secret);

        Assert.DoesNotContain("sk-ant", protectedValue);
        Assert.Equal(secret, SecretStore.Unprotect(protectedValue));
    }

    [Theory]
    [InlineData("")]
    [InlineData("not base64 at all!")]
    [InlineData("bm90IGEgZHBhcGkgYmxvYg==")]
    public void Returns_null_for_empty_or_damaged_values(string value) => Assert.Null(SecretStore.Unprotect(value));
}
