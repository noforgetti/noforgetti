# Security policy

Noforgetti records conversations and installs and updates itself, so security reports are taken seriously.

## Supported versions

Only the latest release receives fixes. Installed copies update themselves unless automatic update checks were switched off.

| Version | Supported |
|---|---|
| 1.0.x (latest) | Yes |

## Reporting a vulnerability

**Please do not open a public issue.** Report privately through GitHub instead:

1. Go to the repository's **Security** tab.
2. Click **Report a vulnerability** ([direct link](https://github.com/noforgetti/noforgetti/security/advisories/new)).
3. Describe the problem, the affected version (`Noforgetti.exe --version`, or *Settings → Info*), steps to reproduce and the impact you see. A proof of concept helps.

If you cannot use GitHub, write to [hello@noforgetti.com](mailto:hello@noforgetti.com) (the address in the site's [security.txt](https://noforgetti.com/.well-known/security.txt)) and do not put details of the flaw in the first message.

Only the maintainers can see the report. We will confirm that we received it, keep you posted while we work on a fix, and credit you in the advisory if you want. Please give us a reasonable amount of time to release a fix before you disclose anything publicly.

## In scope

- The update mechanism (`latest.json` lookup, download, SHA-256 and ECDSA signature checks, hand-over to the installer)
- The remote-control switches (`--start-recording`, `--stop-recording`, `--toggle-recording`, `--show-live`) and the channel to a running copy, the after-note command (`general.after_note_command`) and the MCP server (`--mcp`)
- Installing, updating and removing (`--install`, `--uninstall`, registry entries, the login item, replacing the app on a Mac)
- Reading the organisation's rules (registry, `policy.json`) and the licence file, and its signature check
- Anything that could expose recordings, transcripts, keys or settings to other users or programs
- Anything that sends data off the computer that the [documentation](docs/PRIVACY.md) does not mention
- Parsing of `settings.json`, audio and video files (the decoders handle files from outside) and downloaded model files

## Out of scope

- The SmartScreen *unknown publisher* warning while the program has no Authenticode signature; verify the release signature or SHA-256 instead (see the [code signing policy](CODE_SIGNING_POLICY.md)).
- Legal questions about recording consent. See [docs/PRIVACY.md](docs/PRIVACY.md).
- Vulnerabilities in Windows, macOS, Teams or third-party libraries themselves. Please report those upstream; tell us if Noforgetti needs to update a dependency.

## Known limitations

These are known and documented, but reports that improve on them are welcome:

- **The program has no Authenticode signature yet** (see [CODE_SIGNING_POLICY.md](CODE_SIGNING_POLICY.md)). Releases are instead signed with the project's own ECDSA P-256 key.
- **Update integrity.** On a Mac the new app must also carry the same Apple signature as the one that runs. An update is only run if its SHA-256 matches and its signature verifies against the public key built into the installed app. A compromised GitHub account alone cannot push a malicious update; a leaked signing key could. Outside the maintainer's own computer the private key exists only as an encrypted repository secret for the Release workflow.
- **The after-note command runs whatever command is in `settings.json`**, with the user's rights. Anyone who can write to that file (in `%APPDATA%\Noforgetti` or `~/Library/Application Support/Noforgetti`) can already run code as that user, so this does not cross a privilege boundary, but keep it in mind on shared machines. Call titles never go through a shell.
- **Rules from `policy.json`** count only as far as the machine folder (`C:\ProgramData\Noforgetti`, on a Mac `/Library/Application Support/Noforgetti`) is writable by administrators alone; deployments must not give users write access to it.
- **Model downloads** come over HTTPS from Hugging Face and GitHub, from pinned commits, and every file is checked against a fixed SHA-256 and size.
- **Local data is not encrypted** by Noforgetti, except API keys and sign-in tokens, which are encrypted for the signed-in user (DPAPI on Windows, a key in the login keychain on a Mac). Notes, audio and logs rely on file permissions and, ideally, disk encryption such as BitLocker or FileVault.
