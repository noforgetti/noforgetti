# Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

**Status:** planned. The project applies to SignPath Foundation after its first release. Until it is accepted, releases are not Authenticode-signed and Windows SmartScreen may warn on first start; the [release notes](https://github.com/noforgetti/noforgetti/releases) say which releases are signed.

## What is signed

The two executables of each release, `Noforgetti-<version>-x64.exe` and `Noforgetti-<version>-arm64.exe`. They are built from the tagged source in this repository by the [Release workflow](.github/workflows/release.yml) on GitHub-hosted runners, never on a personal computer. SignPath only signs files that this workflow uploaded and whose product name is `Noforgetti` and whose product version is the release's version ([artifact configuration](docs/signing/signpath-artifact-configuration.xml)).

The executables bundle unmodified open-source libraries (the .NET runtime, sherpa-onnx, ONNX Runtime, Whisper.net, NAudio, the WebView2 loader and others, listed with their licences in the [credits](docs/GUIDE.md#credits)); they are signed as part of Noforgetti, not on their own.

Independently of this, each release carries an ECDSA signature from the project's own key, which the app checks before it installs an update ([how to verify](docs/GUIDE.md#verify-release-signatures)).

## Team roles

- **Committers and reviewers:** [members of the Noforgetti organisation](https://github.com/orgs/noforgetti/people). Changes from anyone else come as pull requests and are reviewed by a member before they are merged.
- **Approvers:** [owners of the Noforgetti organisation](https://github.com/orgs/noforgetti/people?query=role%3Aowner). Every signing request is approved by hand in SignPath before a release is signed.

Everyone in these roles uses two-factor authentication on GitHub and SignPath.

## Privacy

Noforgetti records and transcribes on your own PC. It contacts other systems only to download the speech model you choose, to check GitHub for updates (can be switched off), to send a transcript to a summary provider you set up yourself, and to send feedback or an error report when you click *Send*. Every connection, what it carries and how to turn it off is listed in the [privacy policy](docs/PRIVACY.md). The services you choose there (for example a summary provider) have their own privacy policies.

## Report a problem

If a signed Noforgetti file behaves in a way this policy does not describe, report it privately through [GitHub security advisories](https://github.com/noforgetti/noforgetti/security/advisories/new) (see [SECURITY.md](SECURITY.md)).
