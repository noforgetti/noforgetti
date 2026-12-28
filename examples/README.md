# Summary scripts

[English](#english) | [Deutsch](#deutsch)

## English

Noforgetti has [built-in summaries](https://noforgetti.com/help/summary-and-questions/) with a model on your computer, Ollama, your ChatGPT plan or an API key. These two scripts are for when you want your own prompt or further automation: they add a summary to each note through the **after-note command**, which Noforgetti runs once a note is written. Leave automatic summaries off when you use them, so a note is not summarised twice. Both need **PowerShell 7** (`pwsh`), share `summary-common.ps1`, and add a section to the note, marked like Noforgetti's own so that the window shows it as the summary:

```markdown
## Summary
### Short summary
### Decisions
### Action items      (as - [ ] checkboxes)
### Open questions

_AI summary by … Please review before sharing._
```

German notes get `## Zusammenfassung` with *Kurzfassung*, *Entscheidungen*, *Aufgaben* and *Offene Fragen*. Speech recognition makes mistakes, and so do language models: read the summary before you pass it on.

| Script | Where the transcript goes | Needs |
|---|---|---|
| `summarize-with-ollama.ps1` | Nowhere. A local model via [Ollama](https://ollama.com) on `http://localhost:11434`. | Ollama and a model, e.g. `ollama pull qwen2.5:7b` (default). Long calls are summarised in parts, then combined. |
| `summarize-with-claude.ps1` | **To Anthropic's API.** | `ANTHROPIC_API_KEY`, or a signed-in Anthropic CLI (`ant auth login`). Default model `claude-opus-5-5`. |

> [!CAUTION]
> `summarize-with-claude.ps1` sends the full transcript to Anthropic. Only use it if the participants and your organisation agree. For anything confidential, use the Ollama script.

**Setup**

1. Copy the whole `examples` folder somewhere permanent, e.g. `C:\Tools` (the scripts need `summary-common.ps1` next to them).
2. Try it on an existing note: `pwsh -File C:\Tools\summarize-with-ollama.ps1 -Note "<path to a note>" -DryRun` shows what would be sent, without sending anything.
3. Put the command into `settings.json` (in `%APPDATA%\Noforgetti`, on a Mac in `~/Library/Application Support/Noforgetti`, while Noforgetti is closed) and start Noforgetti again. Noforgetti fills `{note}` into one argument itself, so do not add quotes around it:

   ```json
   { "general": { "after_note_command": "pwsh -NoProfile -File \"C:\\Tools\\summarize-with-ollama.ps1\" -Note {note}" } }
   ```

   `{title}` and `{date}` work the same way. The values are also in the environment as `NOFORGETTI_NOTE`, `NOFORGETTI_TITLE` and `NOFORGETTI_DATE`.

Options: `-Model` (both), `-Endpoint` and `-ContextTokens` (Ollama), `-Effort low|medium|high` (Claude), `-DryRun` (both). Noforgetti logs only whether the command finished; run the script by hand to see its messages.

## Deutsch

Noforgetti hat [eingebaute Zusammenfassungen](https://noforgetti.com/de/hilfe/zusammenfassung-und-fragen/) mit einem Modell auf deinem Rechner, Ollama, deinem ChatGPT-Tarif oder einem API-Schlüssel. Diese beiden Skripte sind für einen eigenen Prompt oder weitere Automatisierung gedacht: Sie hängen über den **Befehl nach der Notiz**, den Noforgetti nach jeder fertigen Notiz ausführt, eine Zusammenfassung an. Lass dabei die automatische Zusammenfassung ausgeschaltet, sonst wird eine Notiz doppelt zusammengefasst. Beide brauchen **PowerShell 7** (`pwsh`), nutzen gemeinsam `summary-common.ps1` und ergänzen die Notiz um einen Abschnitt, der wie der von Noforgetti gekennzeichnet ist, sodass das Fenster ihn als Zusammenfassung zeigt:

```markdown
## Zusammenfassung
### Kurzfassung
### Entscheidungen
### Aufgaben          (als - [ ] Checkliste)
### Offene Fragen

_KI-Zusammenfassung von … Bitte vor dem Weitergeben prüfen._
```

Englische Notizen bekommen `## Summary`. Spracherkennung macht Fehler, Sprachmodelle auch: Lies die Zusammenfassung, bevor du sie weitergibst.

| Skript | Wohin das Transkript geht | Voraussetzungen |
|---|---|---|
| `summarize-with-ollama.ps1` | Nirgendwohin. Ein lokales Modell über [Ollama](https://ollama.com) unter `http://localhost:11434`. | Ollama und ein Modell, etwa `ollama pull qwen2.5:7b` (Standard). Lange Gespräche werden in Teilen zusammengefasst und dann zusammengeführt. |
| `summarize-with-claude.ps1` | **An die API von Anthropic.** | `ANTHROPIC_API_KEY` oder eine angemeldete Anthropic-CLI (`ant auth login`). Standardmodell `claude-opus-5-5`. |

> [!CAUTION]
> `summarize-with-claude.ps1` schickt das vollständige Transkript an Anthropic. Nutze es nur, wenn die Teilnehmer und deine Organisation damit einverstanden sind. Für Vertrauliches nimm das Ollama-Skript.

**Einrichtung**

1. Kopiere den ganzen Ordner `examples` an einen festen Ort, etwa `C:\Tools` (die Skripte brauchen `summary-common.ps1` daneben).
2. Probier es an einer vorhandenen Notiz aus: `pwsh -File C:\Tools\summarize-with-ollama.ps1 -Note "<Pfad zu einer Notiz>" -DryRun` zeigt, was gesendet würde, ohne etwas zu senden.
3. Trag den Befehl in die `settings.json` ein (in `%APPDATA%\Noforgetti`, auf dem Mac in `~/Library/Application Support/Noforgetti`, solange Noforgetti geschlossen ist) und starte Noforgetti neu. Noforgetti setzt `{note}` selbst in ein einzelnes Argument ein, füg also keine Anführungszeichen hinzu:

   ```json
   { "general": { "after_note_command": "pwsh -NoProfile -File \"C:\\Tools\\summarize-with-ollama.ps1\" -Note {note}" } }
   ```

   `{title}` und `{date}` funktionieren genauso. Die Werte stehen auch als `NOFORGETTI_NOTE`, `NOFORGETTI_TITLE` und `NOFORGETTI_DATE` in der Umgebung.

Optionen: `-Model` (beide), `-Endpoint` und `-ContextTokens` (Ollama), `-Effort low|medium|high` (Claude), `-DryRun` (beide). Noforgetti protokolliert nur, ob der Befehl fertig wurde; die Meldungen des Skripts siehst du, wenn du es von Hand startest.
