---
id: help-offline
slug: hilfe/offline
title: Komplett offline nutzen
description: Noforgetti ganz ohne Internet: Offline-Paket mit App und Modellen auf den Stick, oder die Modelle woanders laden und einlesen. Schritt für Schritt.
kind: help
order: 8
updated: 2026-12-30
---

Noforgetti kommt ohne Internet aus: Aufnehmen, Transkribieren, Sprecher unterscheiden, Zusammenfassen und „Fragen“ laufen auf dem Rechner. Nur die Modelle müssen einmal dorthin. Dafür gibt es drei Wege, und bei den ersten beiden geht der Rechner kein einziges Mal ins Internet.

## Das Offline-Paket

App und Sprachmodelle in einem Ordner, für Rechner, die nie online sein sollen.

1. {{offlinePackage}}
2. Bring den Ordner auf den anderen Rechner, etwa mit einem USB-Stick, und öffne darin Noforgetti.
3. Auf der ersten Seite ist „Komplett offline“ schon eingeschaltet. Klick auf „Los geht’s“. Die Modelle werden aus dem Ordner übernommen, jede Datei wird geprüft.

Hast du Noforgetti schon auf einem anderen Rechner, packt es dir so einen Ordner selbst, auf Wunsch mit dem Modell für Zusammenfassungen: Einstellungen → Datenschutz → „Offline-Paket“ → „Erstellen…“. Es gilt für Rechner derselben Art, also von Windows zu Windows und von Mac zu Mac.

Ein Stick im Format FAT32 nimmt keine Datei über 4 GB. Für das größere Modell für Zusammenfassungen (5,7 GB) formatierst du ihn als exFAT.

## Die Modelle woanders herunterladen

1. Lade die Dateien aus der Tabelle unten mit einem beliebigen Browser. Leg die Dateien jedes Modells in einen eigenen Ordner und lass ihre Namen, wie sie sind.
2. Bring die Ordner auf den Rechner mit Noforgetti.
3. Einstellungen → Datenschutz → „Modelle einlesen“ → „Auswählen…“, oder zieh den Ordner ins Fenster. Beim ersten Start geht es über „Von Stick oder Ordner…“.

Noforgetti erkennt die Dateien, prüft jede mit ihrer SHA-256-Prüfsumme und legt sie an die richtige Stelle. Eine beschädigte oder veränderte Datei lehnt es ab. Gespräche, die auf ein Modell gewartet haben, werden danach von selbst fertig.

| Wofür | Dateien | Größe |
|---|---|---|
| Parakeet: 25 europäische Sprachen, für die meisten | [encoder.int8.onnx](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db/encoder.int8.onnx), [decoder.int8.onnx](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db/decoder.int8.onnx), [joiner.int8.onnx](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db/joiner.int8.onnx), [tokens.txt](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db/tokens.txt) | 672 MB |
| Cohere Transcribe 2: 14 Sprachen, am genauesten, braucht 16 GB Arbeitsspeicher | [cohere-transcribe-2.0-Q8_0.gguf](https://huggingface.co/ggml-org/cohere-transcribe-2.0-GGUF/resolve/b26fe47af11efd31155c56ae45299a56840fcfb8/cohere-transcribe-2.0-Q8_0.gguf), [mmproj-cohere-transcribe-2.0-Q8_0.gguf](https://huggingface.co/ggml-org/cohere-transcribe-2.0-GGUF/resolve/b26fe47af11efd31155c56ae45299a56840fcfb8/mmproj-cohere-transcribe-2.0-Q8_0.gguf) | 2,3 GB |
| Cohere Transcribe 2 Nano: die kleine Ausgabe, 8 GB Arbeitsspeicher reichen | [cohere-transcribe-2.0-nano-Q8_0.gguf](https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF/resolve/b136349f147af4160b079e667e00601eda37a4a8/cohere-transcribe-2.0-nano-Q8_0.gguf), [mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf](https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF/resolve/b136349f147af4160b079e667e00601eda37a4a8/mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf) | 473 MB |
| Canary: Deutsch, Englisch, Französisch, Spanisch | [encoder.int8.onnx](https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8/resolve/4651944c4e30d708a566cd561867925ea0dccfa9/encoder.int8.onnx), [decoder.int8.onnx](https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8/resolve/4651944c4e30d708a566cd561867925ea0dccfa9/decoder.int8.onnx), [tokens.txt](https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8/resolve/4651944c4e30d708a566cd561867925ea0dccfa9/tokens.txt) | 1,4 GB |
| Omnilingual: Sprachen, die die anderen nicht können | [model.int8.onnx](https://huggingface.co/csukuangfj2/sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05/resolve/5243e02858d1428b8fbeeb5f7f1cc6fccf4d9433/model.int8.onnx), [tokens.txt](https://huggingface.co/csukuangfj2/sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05/resolve/5243e02858d1428b8fbeeb5f7f1cc6fccf4d9433/tokens.txt) | 1,0 GB |
| Whisper: 99 Sprachen | [turbo-encoder.int8.onnx](https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-encoder.int8.onnx), [turbo-decoder.int8.onnx](https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-decoder.int8.onnx), [turbo-tokens.txt](https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-tokens.txt) | 1,0 GB |
| Sprecher unterscheiden, gehört zu jedem Modell | [sherpa-onnx-nemotron-3-diarization-int8-2026-12-21.tar.bz2](https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-segmentation-models/sherpa-onnx-nemotron-3-diarization-int8-2026-12-21.tar.bz2), [wespeaker_en_voxceleb_resnet34_LM.onnx](https://huggingface.co/csukuangfj/speaker-embedding-models/resolve/7829dca2f727a909e19d85983779c16db91a8f98/wespeaker_en_voxceleb_resnet34_LM.onnx) | 131 MB |
| Zusammenfassungen: Qwen 3.5 4B, braucht 8 GB Arbeitsspeicher | [Qwen3.5-4B-Q4_K_M.gguf](https://huggingface.co/ggml-org/Qwen3.5-4B-GGUF/resolve/8d43d974efc48399cb58957ad49c8b26bf5a109c/Qwen3.5-4B-Q4_K_M.gguf) | 3,0 GB |
| Zusammenfassungen: Qwen 3.5 9B, braucht 16 GB Arbeitsspeicher | [Qwen3.5-9B-Q4_K_M.gguf](https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/3885219b6810b007914f3a7950a8d1b469d598a5/Qwen3.5-9B-Q4_K_M.gguf) | 5,7 GB |
| Programm für Zusammenfassungen und Cohere, das für den anderen Rechner | Windows (Intel, AMD): [llama-b13335-bin-win-vulkan-x64.zip](https://github.com/ggml-org/llama.cpp/releases/download/b13335/llama-b13335-bin-win-vulkan-x64.zip), Windows auf ARM: [llama-b13335-bin-win-vulkan-arm64.zip](https://github.com/ggml-org/llama.cpp/releases/download/b13335/llama-b13335-bin-win-vulkan-arm64.zip), Mac: [llama-b13335-bin-macos-arm64.tar.gz](https://github.com/ggml-org/llama.cpp/releases/download/b13335/llama-b13335-bin-macos-arm64.tar.gz) | etwa 31 MB |

Für den Anfang reichen Parakeet und die Dateien zum Unterscheiden der Sprecher.

## Einmal laden, dann offline

Schalte auf der ersten Seite „Komplett offline“ ein und klick auf „Los geht’s“. Noforgetti lädt einmal das Sprachmodell und öffnet danach keine Verbindung mehr. Hugging Face und GitHub sehen dabei nur den Abruf der Dateien.

## Was im Offline-Modus gilt

Links unten im Fenster steht „Offline“. Noforgetti sucht nicht nach Updates, holt keinen Kalender aus dem Internet (die Kalender, die dein Mac selbst kennt, liest es weiter), sendet kein Feedback und keine Absturzberichte, verlängert keine Lizenz und benutzt keinen Online-Dienst. Klickst du später selbst auf ein weiteres Modell, fragt es, ob es dafür einmal ins Internet darf. Wer den Offline-Modus ausschalten will, wird ebenfalls gefragt.

Legt eure IT den Offline-Modus per Regel fest, geht auch das nicht mehr: Dann kommen Modelle nur aus einem Ordner. Wie das für alle Rechner geht, steht unter [Noforgetti im Unternehmen verteilen](/de/verteilen/#ganz-ohne-internet).

Eine neue Version bringst du genauso: neues Offline-Paket holen und darin Noforgetti öffnen. Einstellungen und Notizen bleiben.

## Selbst prüfen

Einstellungen → Datenschutz → „Letzte Verbindungen“ bleibt leer. Du kannst Noforgetti zusätzlich in der Firewall sperren oder das Netzwerkkabel ziehen, es fehlt dann nichts. Der Quellcode ist öffentlich.

## Was der Offline-Modus nicht leistet

- Notizen und Ton sind gewöhnliche Dateien, Noforgetti verschlüsselt sie nicht selbst. Schalte dafür BitLocker (Windows) oder FileVault (Mac) ein, und leg den Notizen-Ordner nicht in OneDrive oder iCloud.
- Für Verschlusssachen (VS-NfD und höher) hat Noforgetti keine Zulassung des BSI.
- Die Zustimmung der anderen braucht es auch offline, mehr unter [Gespräche aufnehmen: Was ist erlaubt?](@recording-calls-legal).
