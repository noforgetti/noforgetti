## Download and install

| Your PC | File | Size |
|---|---|---|
| Most Windows PCs (Intel or AMD) | **`Noforgetti-{{VERSION}}-x64.exe`** | {{SIZE_X64}} MB |
| Windows on ARM (for example Snapdragon laptops) | **`Noforgetti-{{VERSION}}-arm64.exe`** | {{SIZE_ARM64}} MB |

Not sure? Take x64: it runs on every Windows 10 and 11 PC, on ARM emulated. Noforgetti then moves itself to the faster ARM build with the next update.

1. Download the file for your PC below. It is one file, nothing else needed.
2. Double-click it. If Windows SmartScreen says *Windows protected your PC*, click **More info**, then **Run anyway**.
3. Answer **Yes** to the question whether to install (or to update, if an older version is installed). Noforgetti installs for your user only, without admin rights, into `%LOCALAPPDATA%\Programs\Noforgetti`, and starts with Windows. **No** just runs this copy.
4. The first start asks a few questions: who uses Noforgetti, and what should happen when a call starts. The speech model (Parakeet, about 670 MB) downloads once in the background; the sidebar shows the progress.

Free for everyone and open source under the GNU GPL 3.0; companies that want help by email and an invoice can take a support package ([prices](https://noforgetti.com/business/#packages)).

Already installed? Noforgetti finds this version by itself within a day and offers it. The update is installed only after its checksum and signature have been verified, and never during a call.

## Verify your download

| | x64 | arm64 |
|---|---|---|
| Version | {{VERSION}} | {{VERSION}} |
| Size | {{SIZE_X64}} MB | {{SIZE_ARM64}} MB |
| SHA-256 | `{{SHA_X64}}` | `{{SHA_ARM64}}` |

```powershell
Get-FileHash .\Noforgetti-{{VERSION}}-x64.exe -Algorithm SHA256
```

The hash must match the value above and `SHA256SUMS.txt`. Each `.sig` file is an ECDSA P-256 signature you can check against the project's public key; see [Verify release signatures](https://github.com/noforgetti/noforgetti/blob/main/CODE_SIGNING_POLICY.md#verify-a-download). How the executables are signed: [Code signing policy](https://github.com/noforgetti/noforgetti/blob/main/CODE_SIGNING_POLICY.md).

> **Consent:** recording a call without the consent of everyone on it is a criminal offence in Germany (§ 201 StGB) and restricted in many other countries. Tell the participants; Noforgetti has a ready-made notice for the chat.

<details>
<summary><b>Deutsch</b></summary>

**Welche Datei?** Für die meisten PCs (Intel oder AMD) `Noforgetti-{{VERSION}}-x64.exe`, für Windows on ARM (etwa Laptops mit Snapdragon) `Noforgetti-{{VERSION}}-arm64.exe`. Im Zweifel x64: Das läuft auf jedem PC mit Windows 10 oder 11, auf ARM emuliert, und wechselt beim nächsten Update selbst auf die schnellere ARM-Version.

**Installieren:** Datei herunterladen und doppelklicken. Meldet SmartScreen *Der Computer wurde durch Windows geschützt*, auf **Weitere Informationen** und dann **Trotzdem ausführen** klicken. Die Frage, ob installiert werden soll, mit **Ja** beantworten: nur für deinen Benutzer, ohne Adminrechte, startet mit Windows. Das Sprachmodell (Parakeet, etwa 670 MB) wird einmalig im Hintergrund geladen, den Fortschritt siehst du in der Seitenleiste.

**Preise:** Kostenlos und Open Source für alle, auch in Firmen; wer Hilfe per E-Mail und eine Rechnung will, nimmt ein Support-Paket ([Preise](https://noforgetti.com/de/firmen/#packages)).

**Aktualisieren:** Eine installierte Version findet dieses Update innerhalb eines Tages selbst. Installiert wird erst nach geprüfter Prüfsumme und Signatur und nie während eines Gesprächs.

**Prüfen:** `Get-FileHash .\Noforgetti-{{VERSION}}-x64.exe -Algorithm SHA256` muss `{{SHA_X64}}` ergeben (ARM: `{{SHA_ARM64}}`). Die Signatur prüfst du wie in der [Anleitung](https://github.com/noforgetti/noforgetti/blob/main/CODE_SIGNING_POLICY.md#verify-a-download) beschrieben.

**Einwilligung:** Ein Gespräch ohne Einwilligung aller aufzunehmen, ist in Deutschland strafbar (§ 201 StGB). Sag den Teilnehmern Bescheid, Noforgetti hat dafür einen fertigen Hinweis für den Chat.

</details>
