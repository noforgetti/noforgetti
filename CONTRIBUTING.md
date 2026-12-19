# Contributing to Noforgetti

Thanks for helping. Bug reports, ideas, docs fixes and code are all welcome.

Two principles decide most design questions:

1. **Everything stays on the user's computer unless they choose otherwise.** No telemetry, no accounts. By default the only network calls are the speech model download and the update check against GitHub. Audio and transcription never leave the computer; a transcript goes out only when the user picks an online provider for summaries, and the app says so. Proposals that send anything elsewhere without such an explicit choice will not be merged.
2. **Recording is never hidden.** The icon, the call card, the consent reminder and the notifications exist on purpose. Do not add anything that disguises that a call is being recorded.

Please also read the [Code of Conduct](CODE_OF_CONDUCT.md). Security problems go through [SECURITY.md](SECURITY.md), not public issues.

## Development setup

- Windows 10 or 11 (x64 or ARM64), or macOS 14.4 or later on Apple silicon (macOS support is in progress)
- [Rust](https://rustup.rs), stable, edition 2024
- Windows: Visual Studio Build Tools with the C++ workload and the Windows SDK. `rustc` does not find them by itself in a plain shell and the shader compiler `fxc.exe` must be known to GPUI. `scripts\rust-env.ps1` does both for the current PowerShell session.
- A headset or microphone and speakers, if you touch recording or detection

```powershell
git clone https://github.com/noforgetti/noforgetti.git
cd noforgetti
. .\scripts\rust-env.ps1               # Windows: MSVC tools and GPUI_FXC_PATH for this shell
cargo test -p noforgetti-core           # unit tests: no audio device, no network, no big models
cargo run -p noforgetti                 # the app (a debug build)
```

Things to know:

- **Run cargo from PowerShell, not Git Bash.** Git's `link.exe` shadows MSVC's and the link step fails.
- A source build and an installed copy share the single-instance lock and the data folder (`%APPDATA%\Noforgetti`). Quit the installed Noforgetti first, or point your build elsewhere: `NOFORGETTI_DATA_DIR` moves settings, logs and recordings (and the default notes folder), `NOFORGETTI_MODELS_DIR` the speech models, `NOFORGETTI_MACHINE_DIR` the folder for `policy.json` and `license.json`.
- `crates/core` is the platform-neutral library, `crates/desktop` the GPUI app. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains both and the reasons behind the odd-looking workarounds. Read it before changing detection, recording or transcription.
- Code that only one operating system needs goes behind `#[cfg(windows)]` or `#[cfg(target_os = "macos")]` in its own module, so the two platforms rarely touch the same lines.

## Verifying changes

Unit tests live next to the code (`#[cfg(test)]`). Prefer tests that need no audio device and no network, so they run in CI; tests that do need a model or a device are `#[ignore]` and you run them yourself. `cargo test -p noforgetti-core` must pass.

Changes to recording, detection, transcription or the window should also be tried end to end. The scripts play a synthetic call (two text-to-speech voices as the "devices", `NOFORGETTI_FAKE_AUDIO`), click through the window with GPUI Kit's driver (a debug build with `--features driver`) and check the note:

```powershell
pwsh -File scripts\e2e.ps1            # Windows: a call, its note, and recovery after a crash
pwsh -File scripts\e2e-update.ps1     # install, signed update, forged update, uninstall (in a temp folder)
scripts/e2e.sh                         # macOS: the same call
```

The scripts need the Parakeet model and `silero_vad.onnx` (taken from the normal model folder, or `-Models <folder>`). They write to a temp folder, never to your real notes. The built app also checks itself:

```powershell
noforgetti.exe --selftest 10           # devices, call detection, a 10 s two-track recording
noforgetti.exe --transcribe <file>     # a file through the configured model, into a test folder
```

For window changes, look at the result in light and dark, in German and English, and at the smallest window (760 x 560): `scripts\window-shot.ps1 <process id> <folder>` takes a screenshot of a running window. The README pictures show invented calls; if your change alters the window, say so in the pull request and a maintainer renews them.

## Code conventions

- Rust 2024, small and readable. Comment the *why*, especially for workarounds; do not narrate what the code plainly does.
- Settings live in `crates/core/src/config.rs`: a field with a default, so older and newer versions can read each other's file. A change takes effect at once; there is no Save button.
- Log with the `log` crate. Logs never contain keys, tokens, names from calls or transcript text.
- Keep public APIs of `noforgetti-core` small and documented: the app and other modules call them.
- Commit messages: a short imperative subject ("Stop the mic probe from firing on unrelated programs"), then a body that explains why.

## User-facing text: always both languages

Every string a user can see goes through `t("English", "Deutsch")` from `noforgetti_core::i18n`, with both texts side by side at the call site, so a missing translation cannot happen:

```rust
let label = t("Transcribing", "Wird transkribiert");
```

German uses the informal *du* and plain wording. It says "Gespräch", not "Meeting" (only the group name "Meeting-Apps" keeps it), and "Rechner", not "PC". Log messages and error texts meant for developers stay English only.

## Adding a setting

1. Add the field with its default and a doc comment to `crates/core/src/config.rs`. Its name is what an organisation's rule uses (`group.setting`, see `crates/core/src/policy.rs`).
2. If ordinary users need it, show it in the window (`crates/desktop/src/ui/settings*.rs`), with a locked state when a rule fixes it.
3. If IT may want to fix it, add it to the table in [the deployment guide](site/pages/deploy.en.md) and its German twin `deploy.de.md`; describe what users see in the matching help page under `site/pages/`.
4. Add a line under `[Unreleased]` in [CHANGELOG.md](CHANGELOG.md).

The website, including the help and the IT guide, is built from `site/` (`node site/build.mjs <folder>` writes it; it needs only Node.js 24 and stops on a missing translation or a dead link).

## Pull requests

Keep a PR to one topic. Before you open it, tick the boxes in the [template](.github/PULL_REQUEST_TEMPLATE.md): tests green, both languages, docs and changelog, nothing new sent off the computer, and no real names, meeting titles or customer data in screenshots, logs or examples.

CI builds and tests every pull request on Windows (x64 and ARM64) and macOS, including pull requests from forks. Those runs get no repository secrets, and none are needed. For a first contribution GitHub may hold the run until a maintainer approves it.

When you open a pull request you license your contribution under the MIT licence in Annex B of the [Noforgetti Licence](LICENSE) (section 7): everyone, including the maintainer, may use it without payment, and it may ship as part of Noforgetti under the project's terms (free for you below 250 people, a [Business licence](COMMERCIAL-LICENSE.md) otherwise). You keep your copyright and your name stays in the history. There is no CLA and no sign-off line to add. The source is public but the licence does not let others pass it on, so please contribute here rather than in a fork.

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

Dependabot opens grouped pull requests once a week ([`.github/dependabot.yml`](.github/dependabot.yml)): Cargo crates and GitHub Actions. Updates to `sherpa-onnx` (pinned to an exact version on purpose), `cpal` or the GPUI crates deserve an end-to-end run (`scripts\e2e.ps1`) and a `--transcribe` before merging.

## Releasing

Maintainers only. Noforgetti uses [semantic versioning](https://semver.org): `MAJOR.MINOR.PATCH`, with an optional pre-release suffix such as `1.1.0-beta.1` (offered only to people who switched on beta updates). `version` under `[workspace.package]` in `Cargo.toml` is the source of truth and is compiled into the program: when a commit that raises it reaches `main`, the [Release workflow](.github/workflows/release.yml) publishes that version. Every other push to `main` leaves the releases alone, and a version ending in `-dev` is never released.

1. Make sure the `[Unreleased]` section of `CHANGELOG.md` lists what changed. It becomes the release notes, so write it for users.
2. Run the release script on a clean, up-to-date `main`:

   ```powershell
   .\release.ps1 X.Y.Z -FromUnreleased
   ```

   It refuses to run with uncommitted changes, with a version that is not higher than the current one, or when the tag `vX.Y.Z` already exists locally or on GitHub. `-FromUnreleased` turns the `[Unreleased]` entries into `## [X.Y.Z] - <today>`, leaves an empty `[Unreleased]` heading on top and updates the compare links at the bottom; without it, the script expects a `## [X.Y.Z]` section you wrote yourself. It then writes `X.Y.Z` into `Cargo.toml` and `Cargo.lock`, runs `cargo test -p noforgetti-core` (and reverts everything if it fails; `-SkipTests` skips it) and commits `Release X.Y.Z`. Nothing is pushed and nothing is tagged.
3. Push the commit:

   ```powershell
   git push origin main
   ```

   If `main` is protected, push a branch and merge it through a pull request instead. The release starts when the merge lands.

4. The Release workflow finds a version without a tag and releases it. It checks the changelog section, runs the tests, builds one exe per architecture (x64 and arm64) named and stamped with the version, verifies them, Authenticode-signs them if that is configured, signs each for the updater, creates the annotated tag `vX.Y.Z` on the commit it built and publishes the GitHub release as the latest one. Its notes are the changelog section plus [`.github/release-notes-template.md`](.github/release-notes-template.md) (download, SmartScreen, verification and consent text). Assets: `Noforgetti-X.Y.Z-x64.exe` and `Noforgetti-X.Y.Z-arm64.exe`, a `.sig` for each, `SHA256SUMS.txt` and `latest.json`. If WinGet is set up, the [WinGet workflow](.github/workflows/winget.yml) then opens a pull request at `microsoft/winget-pkgs`.

Only one release runs at a time, and a running release is never cancelled. If a run fails, fix the cause and re-run it: a failed publish deletes the tag again, so the re-run does not skip the version. If you protect tags with a ruleset, allow GitHub Actions to create `v*` tags.

Installed copies read `latest.json` from the *latest* release (drafts and pre-releases are never offered) and find the new version within a day. They install it only if the SHA-256 matches and the signature verifies against the public key compiled into the app.

### Test builds

*Actions → Release → Run workflow* builds the chosen branch as a **draft pre-release** tagged `vX.Y.Z-test`. The version comes from `Cargo.toml` unless you enter one. The run does the same tests, build and signing as a real release, but the draft is never marked latest and gets no `latest.json`, and its tag only exists if someone publishes the draft, so installed copies never see it. A missing changelog section gives placeholder notes instead of failing, and without `UPDATE_SIGNING_KEY` the build is simply unsigned. The next test run of the same version replaces the draft. The run's build artifact contains the exe, `SHA256SUMS.txt` and, if signed, a `.sig` for each exe and the `latest.json` a real release would publish.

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

Without an Authenticode signature SmartScreen warns about the exe on first start, and Smart App Control on Windows 11 blocks it. The Release workflow can sign the executables in one of two ways, set up by secrets and variables: **SignPath** (its free Foundation programme is for OSI open-source projects only, which Noforgetti is not; a paid SignPath plan works the same way) or **Azure Artifact Signing** (about $10 a month). Both sign **before** the workflow hashes the files and signs them for the updater, so `SHA256SUMS.txt`, the `.sig` files and `latest.json` all describe the files that ship. Afterwards it checks the signatures with `Get-AuthenticodeSignature` (valid and timestamped) and runs the signed x64 exe once.

A signature does not end the SmartScreen warning at once: Windows trusts a new publisher after some releases and downloads. Keep the same way of signing, so that trust carries over to each new version.

**SignPath Foundation** (free, open source only). The certificate belongs to SignPath Foundation, so Windows shows it as the publisher. Its [conditions](https://signpath.org/terms) require an OSI open-source licence, which Noforgetti does not have; the rest holds: public source, releases built only by this workflow, [`CODE_SIGNING_POLICY.md`](CODE_SIGNING_POLICY.md) linked from the README, the website and every release. The project must already be released, so apply after 1.0.

1. Everyone with write access turns on two-factor authentication on GitHub and SignPath.
2. Apply at [signpath.org](https://signpath.org/apply) with the repository link.
3. Once accepted: in the SignPath project, add GitHub as trusted build system, paste [`docs/signing/signpath-artifact-configuration.xml`](docs/signing/signpath-artifact-configuration.xml) as the default artifact configuration, and create a CI user with permission to submit to the `release-signing` policy.
4. Set the `SIGNPATH_API_TOKEN` secret and the `SIGNPATH_ORGANIZATION_ID` variable.

From then on each release stops at the signing step until an approver clicks *Approve* in SignPath (they get an email); that is one click per version, a rule of the free programme. After four hours without approval the run fails and can be re-run. Test builds are never sent to SignPath.

**Azure Artifact Signing** (paid). The publisher shown is the organisation Microsoft verifies. In the EU it is open to registered organisations only.

1. Create a signing account and a public-trust certificate profile in Azure. Identity validation is for the legal entity behind the project, so the certificate subject, and the publisher shown by Windows and SmartScreen, is that entity.
2. Create an app registration with a client secret and give it the *Certificate Profile Signer* role on the signing account.
3. Set the three `AZURE_*` secrets and the three `TRUSTED_SIGNING_*` variables.

Configure one way completely or not at all: with nothing set, releases are not Authenticode-signed and the run says so in a notice. With only some values, or with both ways set, the release fails instead of silently shipping unsigned. Once releases are signed, update the SmartScreen notes in `README.md`, `README.de.md`, the release notes template, the website (`site/pages/help-start.*.md`, `help-trouble.*.md`, `deploy.*.md`) and the status line in `CODE_SIGNING_POLICY.md`.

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
