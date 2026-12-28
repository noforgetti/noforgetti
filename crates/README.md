# The code

Noforgetti for Windows and macOS from one Rust codebase (Linux later). [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md) explains how the parts fit together.

| Crate | What |
|---|---|
| `core` | Everything that is not a window: recording (two 16 kHz tracks), call detection, transcription (sherpa-onnx), notes, summaries, settings, organisation rules, updates, licence, MCP server. No UI. |
| `desktop` | The app: GPUI Kit window, icon next to the clock or in the menu bar, call card and pill, installer, command line. |

Code that only one system needs sits behind `cfg(windows)` or `cfg(target_os = "macos")` in its own place (for example the system audio in `core/src/recorder/system_*.rs`), so work on Windows and on the Mac rarely touches the same lines.

## Build and test

On Windows the build needs the Visual Studio Build Tools (C++ workload and a Windows SDK). `rustc` does not find them in a plain shell, and the shader compiler `fxc.exe` of the Windows SDK must be known to GPUI. `scripts/rust-env.ps1` does both for the current PowerShell session (it loads `vcvars64.bat`, adds `%USERPROFILE%\.cargo\bin` and sets `GPUI_FXC_PATH`). Run cargo from PowerShell: Git Bash's `link.exe` shadows MSVC's. On a Mac Apple's command line tools are enough (`xcode-select --install`).

```powershell
. .\scripts\rust-env.ps1                # Windows only, once per shell
cargo test -p noforgetti-core           # unit tests, any system; no audio device, network or big model needed
cargo run -p noforgetti                 # the app
cargo build -p noforgetti --features driver   # debug build that GPUI Kit's test driver can click through
```

End to end:

```powershell
pwsh -File scripts\e2e.ps1              # Windows: a synthetic call, its note, recovery after a crash
pwsh -File scripts\e2e-update.ps1       # Windows: install, signed update, forged update, uninstall
scripts/e2e.sh                          # macOS: the synthetic call, its note, recovery after a crash
scripts/e2e-system-audio.sh <app>       # macOS: what the Mac really plays ends up in the note
scripts/e2e-update.sh <app>             # macOS: disk image, signed update, forged update, removal
```

The e2e scripts need no microphone and no person: two text-to-speech voices are the call (`NOFORGETTI_FAKE_AUDIO`), [GPUI Kit's driver](https://gpui-kit.com) clicks through the window, and the script checks the status line and the note. They need the Parakeet model in the normal model folder or in the one named by `-Models`.

## Environment variables for tests

| Variable | Moves or switches |
|---|---|
| `NOFORGETTI_DATA_DIR` | Settings, logs, recordings and (as `notes`) the default notes folder |
| `NOFORGETTI_MODELS_DIR` | The speech models |
| `NOFORGETTI_MACHINE_DIR` | The folder for `policy.json` and `license.json` |
| `NOFORGETTI_FAKE_AUDIO` | Two WAV files that play as the microphone and the call |
| `NOFORGETTI_INSTALL_DIR`, `NOFORGETTI_START_MENU_DIR`, `NOFORGETTI_TEST_REGISTRY` | A throwaway installation (debug builds) |
| `NOFORGETTI_UPDATE_BASE`, `NOFORGETTI_UPDATE_PUBKEY_FILE` | A local update server and key (debug builds only; release builds ignore them) |

| `NOFORGETTI_NO_MICROPHONE` | Leaves the microphone alone, so a test of what the computer plays records nobody in the room |

## On the Mac

`scripts/mac-bundle.sh` puts the program into `Noforgetti.app`, `scripts/mac-package.sh` packs that into a disk image and the zip for updates. macOS ties the permissions for microphone and system audio to the bundle id and the signature: with the ad hoc signature of a plain build it forgets them every time, so sign test builds with an identity that stays (`NOFORGETTI_SIGN_IDENTITY`), and start them with `open`, or macOS asks on behalf of the terminal.
