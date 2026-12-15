# Contributing to Noforgetti

Thanks for helping. Bug reports, ideas, docs fixes and code are all welcome.

Two principles decide most design questions:

1. **Everything stays on the user's PC unless they choose otherwise.** No telemetry, no accounts. By default the only network calls are the speech model download and the update check against GitHub. Audio and transcription never leave the PC; a transcript goes out only when the user picks a cloud provider for summaries, and the app says so. Proposals that send anything elsewhere without such an explicit choice will not be merged.
2. **Recording is never hidden.** The tray icon, the consent reminder and the notifications exist on purpose. Do not add anything that disguises that a call is being recorded.

Please also read the [Code of Conduct](CODE_OF_CONDUCT.md). Security problems go through [SECURITY.md](SECURITY.md), not public issues.

## Development setup

- Windows 10 or 11, x64
- [.NET 10 SDK](https://dotnet.microsoft.com/download)
- Any editor with .NET 10 support (Visual Studio, Rider, VS Code with the C# Dev Kit)
- A headset or microphone and speakers, if you touch recording or detection
- [Node.js](https://nodejs.org) 24, only if you change the window UI in `web/`

```powershell
git clone https://github.com/noforgetti/noforgetti.git
cd noforgetti
dotnet build                                  # fast inner loop
dotnet run --project src\Noforgetti        # runs the tray app (Debug: no install offer)
dotnet test                                   # unit tests in tests\Noforgetti.Tests
.\build.ps1                                   # self-contained publish\Noforgetti-<version>-x64.exe (-Runtime all adds arm64)
```

Things to know:

- A source build and an installed copy share the single-instance lock and `%APPDATA%\Noforgetti` (settings, logs, models). Quit the installed Noforgetti before running yours, and expect your dev build to use your real settings.
- Debug builds skip the *Install / Run without installing* dialog. Release builds show it whenever the exe is not running from `%LOCALAPPDATA%\Programs\Noforgetti`.
- `build.ps1` is always self-contained on purpose: single-file compression only works for self-contained publishes, so a framework-dependent build comes out larger. It also deletes `bin\<Config>` and `obj\<Config>` first so an old `-Version` stamp cannot leak into the new exe.
- A running `Noforgetti.exe` locks `publish\`. Quit it before building.
- The window UI is a small web app: `web/app` (main window) and `web/editor` (note view). It is committed already built in `src/Noforgetti/App` and `src/Noforgetti/Editor` and embedded as it is, so a .NET build needs no Node.js. After changing anything under `web/`, run `npm ci` and `npm run build` in `web/editor`, then in `web/app`, and commit the rebuilt files with your change. CI rebuilds them and fails if they differ from what is committed.

Architecture, threading and the reasons behind the odd-looking workarounds are in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Read it before changing detection, recording or transcription.

## Verifying changes

Unit tests (xUnit) live in `tests\Noforgetti.Tests` and can see the app's `internal` types. Prefer tests that need no audio device and no network, so they also run in CI.

Audio and transcription changes must be checked by actually running the CLI harness:

```powershell
Noforgetti.exe --selftest 10          # devices, both detection probes, a 10 s two-track recording, compression
Noforgetti.exe --transcribe <file>    # conversion + configured engine + note preview in a sandbox folder
```

Synthesised speech makes a quick test file:

```powershell
Add-Type -AssemblyName System.Speech
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
$s.SetOutputToWaveFile("$env:TEMP\t.wav"); $s.Speak("This is a test sentence."); $s.Dispose()
```

For UI changes, render the settings window in both languages and look at every page:

```powershell
Noforgetti.exe --screenshot docs\images en
Noforgetti.exe --screenshot docs\images de
```

The README's banner, screenshots and feature bento are made from the real window with invented meetings. If your change alters the window, say so in the pull request and a maintainer renews them.

## Code conventions

- Comment the *why*, especially for workarounds. Don't narrate what the code plainly does.
- Configuration is the extension point. Prefer a new `AppConfig` property with a sensible default and a `///` doc comment over hard-coded behaviour.
- Keep the pipeline single-consumer. `MeetingPipeline` reads a `Channel<RecordingResult>` so transcription never runs concurrently with itself.
- Log through `Infrastructure.Log`, never `Console.WriteLine`, outside `SelfTest`. Log messages are English.
- Formatting follows `.editorconfig`.
- Commit messages: a short imperative subject ("Stop the mic-consent probe from firing on unrelated programs"), then a body that explains why.

## User-facing text: always both languages

Every string a user can see goes through `L.T` with the English and the German text side by side at the call site:

```csharp
ShowBalloon(
    L.T("Recording started", "Aufnahme gestartet"),
    status,
    ToolTipIcon.Info);

var label = L.T($"Transcribing “{title}”", $"Transkribiere „{title}“");
```

- `L.German` is decided once at startup from the *App language* setting (`UiLanguage`), which defaults to the Windows display language. There are no resource files, so the two texts cannot drift apart.
- German uses the informal *du*, plain wording and German quotation marks („…“).
- Defaults in `AppConfig` that use `L.T` (speaker labels, Whisper language, consent sentence) are written to `config.json` when it is first created. Existing users keep their saved value.
- Log messages and exception texts meant for developers stay English only.
- The web UI in `web/` works the same way with `T("English", "Deutsch")`.

## Adding a setting

1. Add the property with its default and a doc comment to `Configuration/AppConfig.cs`.
2. If ordinary users need it, show it in the window: state and setter in `src/Noforgetti.Core/Ui/UiBridge.cs` (the page side talks to it through `web/app/src/bridge.js`), the control on the page in `web/app/src/pages/`, then `npm run build` in `web/app`. Both languages.
3. Document it in the configuration reference of **both** [docs/GUIDE.md](docs/GUIDE.md#configuration-reference) and [docs/ANLEITUNG.md](docs/ANLEITUNG.md#alle-einstellungen).
4. Add a line under `[Unreleased]` in [CHANGELOG.md](CHANGELOG.md).

## Pull requests

Keep a PR to one topic. Before you open it:

- [ ] `dotnet build` has no new warnings and `dotnet test` passes
- [ ] `.\build.ps1` succeeds and reports no files next to the exe
- [ ] Audio, detection or transcription changes were tried with `--selftest` / `--transcribe`
- [ ] New UI text uses `L.T("English", "Deutsch")` (C#) or `T("English", "Deutsch")` (`web/`)
- [ ] Changes under `web/` come with the rebuilt bundle
- [ ] Behaviour or setting changes are reflected in `docs/GUIDE.md` **and** `docs/ANLEITUNG.md`
- [ ] `CHANGELOG.md` has an entry under `[Unreleased]`
- [ ] Screenshots, logs and examples contain no real names, meeting titles or customer data

CI builds and tests every pull request on Windows, including pull requests from forks. Those runs get no repository secrets, and none are needed. For a first contribution GitHub may hold the run until a maintainer approves it.

By opening a pull request you agree that your contribution is published under the project's [MIT licence](LICENSE), the same licence you received the code under. There is no CLA and no sign-off line to add.

## Labels and good first issues

New to the code? Issues labelled [`good first issue`](https://github.com/noforgetti/noforgetti/labels/good%20first%20issue) are small and clearly scoped; [`help wanted`](https://github.com/noforgetti/noforgetti/labels/help%20wanted) marks agreed changes that anyone may pick up. Leave a comment on the issue before you start, so two people don't build the same thing.

Maintainers label issues and pull requests with these. GitHub's generated release notes are grouped by them ([`.github/release.yml`](.github/release.yml)), so give every pull request a label before merging it.

| Label | Use it for |
|---|---|
| `bug` | Something does not work as documented. The bug report form sets it. |
| `enhancement` | A new feature or an improvement, usually an idea from [Discussions](https://github.com/noforgetti/noforgetti/discussions/categories/ideas) that got enough votes. |
| `idea` | Set by the Ideas discussion form. |
| `good first issue` | Small and self-contained, no deep knowledge of audio or transcription needed. Name the files involved in the issue. |
| `help wanted` | Agreed on and open for anyone to pick up. |
| `documentation` | README, `docs/`, this file, code comments. |
| `translation` | English or German UI texts and their wording. |
| `dependencies` | Package and action updates. Dependabot sets it. |

A new GitHub repository already has `bug`, `documentation`, `enhancement`, `good first issue` and `help wanted`, and Dependabot creates `dependencies` with its first pull request. Only `translation` has to be created once:

```powershell
gh label create translation --description "English or German UI texts and their wording" --color 0E8A16
```

### Dependency updates

Dependabot opens grouped pull requests once a week ([`.github/dependabot.yml`](.github/dependabot.yml)): NuGet packages, the npm packages of `web/app` and `web/editor` together, and GitHub Actions. The Whisper.net packages always move together, because the managed package and its native runtimes must match.

The npm pull request usually fails CI at first, because the committed bundles still contain the old packages. Check out its branch, run `npm ci` and `npm run build` in `web/editor` and `web/app`, look at the window, then commit `src/Noforgetti/App` and `src/Noforgetti/Editor` and push. Updates to sherpa-onnx, Whisper.net or NAudio deserve a `--selftest` and a `--transcribe` run before merging.

## Releasing

Maintainers only. Noforgetti uses [semantic versioning](https://semver.org): `MAJOR.MINOR.PATCH`, no pre-release suffixes (the version also becomes the Win32 file version). `<Version>` in `src\Noforgetti\Noforgetti.csproj` is the source of truth: when a commit that raises it reaches `main`, the [Release workflow](.github/workflows/release.yml) publishes that version. Every other push to `main` leaves the releases alone.

1. Make sure the `[Unreleased]` section of `CHANGELOG.md` lists what changed. It becomes the release notes, so write it for users.
2. Run the release script on a clean, up-to-date `main`:

   ```powershell
   .\release.ps1 X.Y.Z -FromUnreleased
   ```

   It refuses to run with uncommitted changes, with a version that is not higher than the current one, or when the tag `vX.Y.Z` already exists locally or on GitHub. `-FromUnreleased` turns the `[Unreleased]` entries into `## [X.Y.Z] - <today>`, leaves an empty `[Unreleased]` heading on top and updates the compare links at the bottom; without it, the script expects a `## [X.Y.Z]` section you wrote yourself. It then writes `X.Y.Z` into `<Version>`, runs `dotnet test` (and reverts everything if they fail; `-SkipTests` skips them) and commits `Release X.Y.Z`. Nothing is pushed and nothing is tagged.
3. Push the commit:

   ```powershell
   git push origin main
   ```

   If `main` is protected, push a branch and merge it through a pull request instead. The release starts when the merge lands.

4. The Release workflow finds a version without a tag and releases it. It checks the changelog section, runs the tests, builds one exe per architecture (x64 and arm64) named and stamped with the version, verifies them, Authenticode-signs them if that is configured, signs each for the updater, creates the annotated tag `vX.Y.Z` on the commit it built and publishes the GitHub release as the latest one. Its notes are the changelog section plus [`.github/release-notes-template.md`](.github/release-notes-template.md) (download, SmartScreen, verification and consent text). Assets: `Noforgetti-X.Y.Z-x64.exe` and `Noforgetti-X.Y.Z-arm64.exe`, a `.sig` for each, `SHA256SUMS.txt` and `latest.json`. If WinGet is set up, the [WinGet workflow](.github/workflows/winget.yml) then opens a pull request at `microsoft/winget-pkgs`.

Only one release runs at a time, and a running release is never cancelled. If a run fails, fix the cause and re-run it: a failed publish deletes the tag again, so the re-run does not skip the version. If you protect tags with a ruleset, allow GitHub Actions to create `v*` tags.

Installed copies read `latest.json` from the *latest* release (drafts and pre-releases are never offered) and find the new version within a day. They install it only if the SHA-256 matches and the signature verifies against the public key compiled into the app.

### Test builds

*Actions → Release → Run workflow* builds the chosen branch as a **draft pre-release** tagged `vX.Y.Z-test`. The version comes from the csproj unless you enter one. The run does the same tests, build and signing as a real release, but the draft is never marked latest and gets no `latest.json`, and its tag only exists if someone publishes the draft, so installed copies never see it. A missing changelog section gives placeholder notes instead of failing, and without `UPDATE_SIGNING_KEY` the build is simply unsigned. The next test run of the same version replaces the draft. The run's build artifact contains the exe, `SHA256SUMS.txt` and, if signed, a `.sig` for each exe and the `latest.json` a real release would publish.

### Secrets and variables

Set under *Settings → Secrets and variables → Actions*. Only `UPDATE_SIGNING_KEY` is required; everything else switches on an optional step, and the workflows pass without it.

| Name | Kind | Enables |
|---|---|---|
| `UPDATE_SIGNING_KEY` | Secret, **required** | The updater signatures (one `.sig` per exe, `latest.json`). See [below](#the-update-signing-key). Without it a release fails before the build. |
| `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` | Secrets | Authenticode signing: the app registration (service principal) that may sign with the certificate profile. |
| `TRUSTED_SIGNING_ENDPOINT` | Variable | Authenticode signing: the signing account's regional endpoint, e.g. `https://weu.codesigning.azure.net/`. |
| `TRUSTED_SIGNING_ACCOUNT` | Variable | Authenticode signing: the signing account name. |
| `TRUSTED_SIGNING_PROFILE` | Variable | Authenticode signing: the certificate profile name. |
| `SIGNPATH_API_TOKEN` | Secret | Authenticode signing through SignPath instead of Azure: the API token of a CI user that may submit signing requests. |
| `SIGNPATH_ORGANIZATION_ID` | Variable | Authenticode signing through SignPath: the organisation ID. `SIGNPATH_PROJECT_SLUG` and `SIGNPATH_POLICY_SLUG` are optional (defaults `Noforgetti` and `release-signing`). |
| `WINGET_TOKEN` | Secret | WinGet submissions: a classic personal access token with the `public_repo` scope (fine-grained tokens do not work). |
| `RELEASE_TOKEN` | Secret | Publishes the release as the maintainer instead of `github-actions`: a fine-grained personal access token of the maintainer's account with *Contents: Read and write* on this repository. WinGet then starts from the release event. |

### Authenticode signing (optional)

Without an Authenticode signature SmartScreen warns about the exe on first start, and Smart App Control on Windows 11 blocks it. The Release workflow can sign the executables in one of two ways, set up by secrets and variables: **SignPath Foundation** (free for open source, the planned way) or **Azure Artifact Signing** (about $10 a month). Both sign **before** the workflow hashes the files and signs them for the updater, so `SHA256SUMS.txt`, the `.sig` files and `latest.json` all describe the files that ship. Afterwards it checks the signatures with `Get-AuthenticodeSignature` (valid and timestamped) and runs the signed x64 exe once.

A signature does not end the SmartScreen warning at once: Windows trusts a new publisher after some releases and downloads. Keep the same way of signing, so that trust carries over to each new version.

**SignPath Foundation** (free). The certificate belongs to SignPath Foundation, so Windows shows it as the publisher. Its [conditions](https://signpath.org/terms) are met by this repository: MIT licence, public source, releases built only by this workflow, [`CODE_SIGNING_POLICY.md`](CODE_SIGNING_POLICY.md) linked from the README, the website and every release. The project must already be released, so apply after 1.0.

1. Everyone with write access turns on two-factor authentication on GitHub and SignPath.
2. Apply at [signpath.org](https://signpath.org/apply) with the repository link.
3. Once accepted: in the SignPath project, add GitHub as trusted build system, paste [`docs/signing/signpath-artifact-configuration.xml`](docs/signing/signpath-artifact-configuration.xml) as the default artifact configuration, and create a CI user with permission to submit to the `release-signing` policy.
4. Set the `SIGNPATH_API_TOKEN` secret and the `SIGNPATH_ORGANIZATION_ID` variable.

From then on each release stops at the signing step until an approver clicks *Approve* in SignPath (they get an email); that is one click per version, a rule of the free programme. After four hours without approval the run fails and can be re-run. Test builds are never sent to SignPath.

**Azure Artifact Signing** (paid). The publisher shown is the organisation Microsoft verifies. In the EU it is open to registered organisations only.

1. Create a signing account and a public-trust certificate profile in Azure. Identity validation is for the legal entity behind the project, so the certificate subject, and the publisher shown by Windows and SmartScreen, is that entity.
2. Create an app registration with a client secret and give it the *Certificate Profile Signer* role on the signing account.
3. Set the three `AZURE_*` secrets and the three `TRUSTED_SIGNING_*` variables.

Configure one way completely or not at all: with nothing set, releases are not Authenticode-signed and the run says so in a notice. With only some values, or with both ways set, the release fails instead of silently shipping unsigned. Once releases are signed, update the SmartScreen notes in `README.md`, `README.de.md`, `docs/GUIDE.md`, `docs/ANLEITUNG.md`, the release notes template and the status line in `CODE_SIGNING_POLICY.md`.

### WinGet (optional)

The WinGet workflow submits each published release to `microsoft/winget-pkgs` as `Noforgetti.Noforgetti`, using [WinGet Releaser](https://github.com/vedantmgoyal9/winget-releaser). It can only update a package that already exists, so set it up once:

1. Submit the first version by hand with [wingetcreate](https://github.com/microsoft/winget-create):

   ```powershell
   wingetcreate new https://github.com/noforgetti/noforgetti/releases/download/vX.Y.Z/Noforgetti-X.Y.Z-x64.exe https://github.com/noforgetti/noforgetti/releases/download/vX.Y.Z/Noforgetti-X.Y.Z-arm64.exe
   ```

   Use `Noforgetti.Noforgetti` as the package identifier and **Noforgetti** as the publisher (publisher URL `https://noforgetti.com/`). The exe is its own installer: installer type **`exe`**, scope **`user`**, and **`--install --silent`** as both silent switches (`Silent` and `SilentWithProgress`). It installs into `%LOCALAPPDATA%\Programs\Noforgetti` without admin rights and registers in *Apps & features* as `Noforgetti` with its version as `DisplayVersion`, which is what `winget upgrade` compares.
2. Fork `microsoft/winget-pkgs` under the account that owns this repository.
3. Add the `WINGET_TOKEN` secret.

From then on every release opens a pull request there. Later versions take installer type, scope and switches from the previous manifest. The Release workflow calls the WinGet workflow directly, because GitHub starts no workflows for releases created with `GITHUB_TOKEN`; a release you publish by hand triggers it on its own, and *Actions → WinGet → Run workflow* resubmits a tag. Without `WINGET_TOKEN` the workflow is skipped with a notice.

### The update signing key

- Releases are signed with an ECDSA P-256 key. The public half is [`docs/signing/noforgetti-update.pub.pem`](docs/signing/noforgetti-update.pub.pem) and is also built into the app.
- The private half is stored as the repository secret **`UPDATE_SIGNING_KEY`** (PKCS#8 PEM). The maintainer keeps the original offline. Without the secret the Release workflow fails, by design: an unsigned release would never be installed by the updater.
- **Never commit a private key.** `.gitignore` blocks `*.pem` except `docs/signing/*.pub.pem`.
- Rotating the key means shipping a release with the new public key, signed with the **old** key, before any release is signed with the new one. Otherwise installed copies can no longer update themselves.
