## Download and install

| Your computer | File | Size |
|---|---|---|
| Most Windows PCs (Intel or AMD) | **`Noforgetti-{{VERSION}}-x64.exe`** | {{SIZE_X64}} MB |
| Windows on ARM (for example Snapdragon laptops) | **`Noforgetti-{{VERSION}}-arm64.exe`** | {{SIZE_ARM64}} MB |
| Mac with Apple silicon (M1 or newer), macOS 14.6 or later | **`Noforgetti-{{VERSION}}-mac.dmg`** | {{SIZE_MAC}} MB |

**A computer without internet?** Take `Noforgetti-{{VERSION}}-windows-offline.zip` or `Noforgetti-{{VERSION}}-mac-offline.zip`: the app and its speech models in one folder. Unpack it, bring the folder over on a USB stick and open Noforgetti in it. Nothing goes online there, not even once. [How it works](https://noforgetti.com/help/offline/)

Not sure which one for Windows? Take x64: it runs on every Windows 10 and 11 PC, on ARM emulated. Noforgetti then moves itself to the faster ARM build with the next update.

**On Windows**

1. Download the file for your PC below. It is one file, nothing else needed.
2. Double-click it. If Windows SmartScreen says *Windows protected your PC*, click **More info**, then **Run anyway**.
3. Answer **Yes** to the question whether to install (or to update, if an older version is installed). Noforgetti installs for your user only, without admin rights, into `%LOCALAPPDATA%\Programs\Noforgetti`, and starts with Windows. **No** just runs this copy.

**On the Mac**

1. Open the `.dmg` and drag Noforgetti into the Applications folder.
2. Open it from there. It sits in the menu bar at the top.
3. macOS asks whether Noforgetti may use the microphone and record the sound of the call. Both are needed: your words and those of the others.

The first start asks a few questions, among them what should happen when a call starts. The speech model downloads once in the background; the sidebar shows the progress.

Free for everyone and open source under the GNU GPL 3.0; companies that want help by email and an invoice can take a support package ([prices](https://noforgetti.com/business/#packages)).

Already installed? Noforgetti finds this version by itself within a day and offers it. The update is installed only after its checksum and signature have been verified, and never during a call.

## Verify your download

| File | SHA-256 |
|---|---|
| `Noforgetti-{{VERSION}}-x64.exe` | `{{SHA_X64}}` |
| `Noforgetti-{{VERSION}}-arm64.exe` | `{{SHA_ARM64}}` |
| `Noforgetti-{{VERSION}}-mac.dmg` | `{{SHA_MAC}}` |

```powershell
Get-FileHash .\Noforgetti-{{VERSION}}-x64.exe -Algorithm SHA256
```

```bash
shasum -a 256 Noforgetti-{{VERSION}}-mac.dmg
```

The hash must match the value above and `SHA256SUMS.txt`. Each `.sig` file is an ECDSA P-256 signature you can check against the project's public key; see [Verify release signatures](https://github.com/noforgetti/noforgetti/blob/main/CODE_SIGNING_POLICY.md#verify-a-download). How the programs are signed: [Code signing policy](https://github.com/noforgetti/noforgetti/blob/main/CODE_SIGNING_POLICY.md).

> **Consent:** recording a call without the consent of everyone on it is a criminal offence in Germany (§ 201 StGB) and restricted in many other countries. Tell the participants; Noforgetti has a ready-made notice for the chat.

<details>
<summary><b>Deutsch</b></summary>

**Welche Datei?** Für die meisten PCs (Intel oder AMD) `Noforgetti-{{VERSION}}-x64.exe`, für Windows on ARM (etwa Laptops mit Snapdragon) `Noforgetti-{{VERSION}}-arm64.exe`. Im Zweifel x64: Das läuft auf jedem PC mit Windows 10 oder 11, auf ARM emuliert, und wechselt beim nächsten Update selbst auf die schnellere ARM-Version. Für den Mac mit Apple-Chip (M1 oder neuer, ab macOS 14.6) `Noforgetti-{{VERSION}}-mac.dmg`.

**Ein Rechner ohne Internet?** Nimm `Noforgetti-{{VERSION}}-windows-offline.zip` oder `Noforgetti-{{VERSION}}-mac-offline.zip`: die App und ihre Sprachmodelle in einem Ordner. Entpacken, mit einem USB-Stick hinüberbringen und darin Noforgetti öffnen. Dort geht nichts ins Internet, auch nicht ein einziges Mal. [So geht es](https://noforgetti.com/de/hilfe/offline/)

**Auf dem Mac:** Die `.dmg` öffnen, Noforgetti in den Ordner „Programme“ ziehen und von dort öffnen. Es sitzt oben in der Menüleiste. macOS fragt nach dem Mikrofon und nach dem Ton des Gesprächs. Beides ist nötig, für deine Worte und die der anderen.

**Unter Windows:** Datei herunterladen und doppelklicken. Meldet SmartScreen *Der Computer wurde durch Windows geschützt*, auf **Weitere Informationen** und dann **Trotzdem ausführen** klicken. Die Frage, ob installiert werden soll, mit **Ja** beantworten: nur für deinen Benutzer, ohne Adminrechte, startet mit Windows.

**Beim ersten Start** wird das Sprachmodell einmalig im Hintergrund geladen, den Fortschritt siehst du in der Seitenleiste.

**Preise:** Kostenlos und Open Source für alle, auch in Firmen; wer Hilfe per E-Mail und eine Rechnung will, nimmt ein Support-Paket ([Preise](https://noforgetti.com/de/firmen/#packages)).

**Aktualisieren:** Eine installierte Version findet dieses Update innerhalb eines Tages selbst. Installiert wird erst nach geprüfter Prüfsumme und Signatur und nie während eines Gesprächs.

**Prüfen:** `Get-FileHash .\Noforgetti-{{VERSION}}-x64.exe -Algorithm SHA256` muss `{{SHA_X64}}` ergeben (ARM: `{{SHA_ARM64}}`). Auf dem Mac: `shasum -a 256 Noforgetti-{{VERSION}}-mac.dmg` muss `{{SHA_MAC}}` ergeben. Die Signatur prüfst du wie in der [Anleitung](https://github.com/noforgetti/noforgetti/blob/main/CODE_SIGNING_POLICY.md#verify-a-download) beschrieben.

**Einwilligung:** Ein Gespräch ohne Einwilligung aller aufzunehmen, ist in Deutschland strafbar (§ 201 StGB). Sag den Teilnehmern Bescheid, Noforgetti hat dafür einen fertigen Hinweis für den Chat.

</details>
