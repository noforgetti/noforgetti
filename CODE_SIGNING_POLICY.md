# Code signing policy

**Status:** the Mac app is only released signed with an Apple Developer ID certificate and notarized by Apple. The Windows program is not Authenticode-signed yet. Until it is, Windows SmartScreen may warn on first start (**More info**, then **Run anyway**). Every release carries the project's own ECDSA signature either way, and the updater installs nothing without it.

The rules below apply as soon as releases are Authenticode-signed.

## What is signed

The two Windows executables of each release, `Noforgetti-<version>-x64.exe` and `Noforgetti-<version>-arm64.exe`, and the Mac app in `Noforgetti-<version>-mac.dmg`. They are built from the tagged source in this repository by the [Release workflow](.github/workflows/release.yml) on GitHub-hosted runners, never on a personal computer. The signing service only signs files that this workflow uploaded and whose product name is `Noforgetti` and whose product version is the release's version ([artifact configuration](docs/signing/signpath-artifact-configuration.xml)).

The executables contain unmodified open-source libraries (sherpa-onnx, ONNX Runtime and the Rust crates listed with their licences in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)); they are signed as part of Noforgetti, not on their own.

## Verify a download

Independently of Authenticode, each release carries one exe per architecture and a zip with the Mac app for its own updates, a `.sig` file for each (an ECDSA P-256 signature over the file followed by its version), `SHA256SUMS.txt` and `latest.json`, which tells installed copies which build is theirs. The in-app updater installs a new version only if both the SHA-256 and the signature check out against the public key built into the app. You can run the same check yourself with the public key from [`docs/signing/noforgetti-update.pub.pem`](docs/signing/noforgetti-update.pub.pem).

The hash, in any PowerShell, must match the value in `SHA256SUMS.txt` and the release notes:

```powershell
Get-FileHash .\Noforgetti-0.9.0-x64.exe -Algorithm SHA256
```

The signature, in **PowerShell 7** (`ImportFromPem` does not exist in Windows PowerShell 5.1), with the exe, its `.sig` file and the public key in the current folder:

```powershell
$pub = [Security.Cryptography.ECDsa]::Create(); $pub.ImportFromPem((Get-Content .\noforgetti-update.pub.pem -Raw))
$version = "0.9.0"
$exe = ".\Noforgetti-$version-x64.exe"   # the file you downloaded
$signed = [IO.File]::ReadAllBytes((Resolve-Path $exe)) + [Text.Encoding]::UTF8.GetBytes($version)
$sig = [Convert]::FromBase64String((Get-Content "$exe.sig" -Raw).Trim())
$pub.VerifyData([byte[]]$signed, $sig, [Security.Cryptography.HashAlgorithmName]::SHA256)   # True = genuine
```

`True` means the exe was signed with the project's private key as this version and has not been changed since.

On a Mac, macOS checks Apple's signature by itself. To see it, after moving the app:

```bash
spctl --assess --type execute --verbose=2 /Applications/Noforgetti.app
```

The answer must say `source=Notarized Developer ID`.

## Team roles

- **Committers and reviewers:** [members of the Noforgetti organisation](https://github.com/orgs/noforgetti/people). Changes from anyone else come as pull requests and are reviewed by a member before they are merged.
- **Approvers:** [owners of the Noforgetti organisation](https://github.com/orgs/noforgetti/people?query=role%3Aowner). Every signing request is approved by hand before a release is signed.

Everyone in these roles uses two-factor authentication on GitHub and with the signing service.

## Privacy

Noforgetti records and transcribes on your own computer. It contacts other systems only to download the speech models you choose, to check GitHub for updates (can be switched off), to renew a licence file, to send a transcript to a summary provider you set up yourself, and to send feedback or a crash report when you click *Send* or have allowed crash reports. Every connection, what it carries and how to turn it off is listed in the [privacy policy](docs/PRIVACY.md) and on the [website](https://noforgetti.com/help/what-goes-online/). The services you choose there have their own privacy policies.

## Report a problem

If a signed Noforgetti file behaves in a way this policy does not describe, report it privately through [GitHub security advisories](https://github.com/noforgetti/noforgetti/security/advisories/new) (see [SECURITY.md](SECURITY.md)).
