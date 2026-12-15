## What and why

<!-- What does this change, and which problem does it solve? Link the issue: "Fixes #123".
     One topic per pull request, please: two fixes are easier to review as two PRs. -->

## How it was tested

<!-- Unit tests, --selftest / --transcribe runs, a real Teams call, screenshots of UI changes. -->

## Checklist

- [ ] `dotnet build` shows no new warnings and `dotnet test` passes
- [ ] `.\build.ps1` succeeds and reports no files next to the exe
- [ ] Audio, detection or transcription changes were tried with `--selftest` / `--transcribe`
- [ ] New UI text has English and German side by side (`L.T(...)` in C#, `T(...)` in `web/`); UI changes were checked with `--screenshot` in both languages
- [ ] Changes under `web/` come with the rebuilt bundle (`npm run build` in `web/editor` and `web/app`; CI checks this)
- [ ] New or changed settings are documented in `docs/GUIDE.md` **and** `docs/ANLEITUNG.md`
- [ ] `CHANGELOG.md` has an entry under `[Unreleased]`
- [ ] Nothing new is sent off the PC, and nothing hides that a call is being recorded
- [ ] Screenshots, logs and examples contain no real names, meeting titles or customer data
