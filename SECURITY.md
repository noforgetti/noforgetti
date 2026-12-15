# Security policy

Noforgetti records conversations and installs and updates itself, so security reports are taken seriously.

## Supported versions

Only the latest release receives fixes. Installed copies update themselves unless automatic update checks were switched off.

| Version | Supported |
|---|---|
| 1.0.x (latest) | Yes |
| < 1.0 (development builds) | No |

## Reporting a vulnerability

**Please do not open a public issue.** Report privately through GitHub instead:

1. Go to the repository's **Security** tab.
2. Click **Report a vulnerability** ([direct link](https://github.com/noforgetti/noforgetti/security/advisories/new)).
3. Describe the problem, the affected version (`Noforgetti.exe --version`), steps to reproduce and the impact you see. A proof of concept helps.

Only the maintainers can see the report. We will confirm that we received it, keep you posted while we work on a fix, and credit you in the advisory if you want. Please give us a reasonable amount of time to release a fix before you disclose anything publicly.

## In scope

- The update mechanism (`latest.json` lookup, download, SHA-256 and ECDSA signature checks, hand-over to the installer)
- The remote-control switches (`--start-recording`, `--stop-recording`, `--toggle-recording`) and the after-note hook (`Notes.AfterNoteCommand`)
- The installer and uninstaller (`--install`, `--uninstall`, registry entries, file operations)
- Anything that could expose recordings, transcripts or settings to other users or programs
- Anything that sends data off the PC that the documentation does not mention
- Parsing of `config.json`, audio files and downloaded model files

## Out of scope

- The SmartScreen *unknown publisher* warning. The exe has no Authenticode signature; verify its release signature or SHA-256 instead.
- Legal questions about recording consent. See [docs/PRIVACY.md](docs/PRIVACY.md).
- Vulnerabilities in Windows, Teams or third-party libraries themselves. Please report those upstream; tell us if Noforgetti needs to update a dependency.

## Known limitations

These are known and documented, but reports that improve on them are welcome:

- **The exe has no Authenticode signature**, so Windows cannot show a verified publisher. Releases are instead signed with the project's own ECDSA P-256 key; see [Verify release signatures](docs/GUIDE.md#verify-release-signatures).
- **Update integrity.** An update is only run if its SHA-256 matches and its signature verifies against the public key built into the installed app. A compromised GitHub account alone cannot push a malicious update; a leaked signing key could. The private key is kept offline and only stored as an encrypted repository secret for the Release workflow.
- **The after-note hook runs whatever command is in `config.json`**, with the user's rights. Anyone who can write to `%APPDATA%\Noforgetti\config.json` can already run code as that user, so this does not cross a privilege boundary, but keep it in mind on shared machines.
- **Model downloads** are fetched over HTTPS from Hugging Face and GitHub and come from pinned commits; only Omnilingual, which comes as an archive, is also checked against fixed SHA-256 hashes.
- **Local data is not encrypted** by Noforgetti. Notes, audio and logs rely on Windows file permissions and, ideally, disk encryption such as BitLocker.
