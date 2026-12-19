## What and why

<!-- What does this change, and which problem does it solve? Link the issue: "Fixes #123".
     One topic per pull request, please: two fixes are easier to review as two PRs. -->

## How it was tested

<!-- Unit tests, scripts/e2e.ps1 or e2e.sh, --selftest / --transcribe runs, a real call, screenshots of UI changes. -->

## Checklist

- [ ] `cargo test -p noforgetti-core` passes and `cargo build -p noforgetti` has no new warnings
- [ ] Audio, detection or transcription changes were tried end to end (`scripts/e2e.*`, `--selftest`, `--transcribe`)
- [ ] New UI text has English and German side by side (`t("English", "Deutsch")`); UI changes were looked at in light and dark and in both languages
- [ ] New or changed settings are in the deployment guide (`site/pages/deploy.*.md`) if IT may fix them, and in the help page that describes them
- [ ] `CHANGELOG.md` has an entry under `[Unreleased]`
- [ ] Nothing new is sent off the computer, and nothing hides that a call is being recorded
- [ ] Screenshots, logs and examples contain no real names, meeting titles or customer data
- [ ] I license my contribution under the MIT licence in [NOTICE.md](https://github.com/noforgetti/noforgetti/blob/main/NOTICE.md#contributions), so it can ship in Noforgetti under the GPL
