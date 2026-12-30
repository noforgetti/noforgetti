---
id: help-offline
slug: help/offline
title: Use it completely offline
description: Noforgetti without any internet: a package with app and models on a USB stick, or models downloaded elsewhere and brought in. Step by step.
kind: help
order: 8
updated: 2026-12-30
---

Noforgetti works without the internet: recording, transcribing, telling speakers apart, summarising and "Ask" all run on the computer. Only the models have to get there once. There are three ways, and with the first two the computer never goes online at all.

## The offline package

App and speech models in one folder, for computers that are never to be online.

1. {{offlinePackage}}
2. Take the folder to the other computer, on a USB stick for example, and open Noforgetti in it.
3. On the first page "Completely offline" is switched on already. Click "Let's go". The models are copied from the folder, and every file is checked.

If you have Noforgetti on another computer already, it packs such a folder for you, with the model for summaries if you like: Settings → Privacy → "Offline package" → "Create…". It is for computers of the same kind, from Windows to Windows and from Mac to Mac.

A stick in the FAT32 format takes no file over 4 GB. For the larger summary model (5.7 GB), format it as exFAT.

## Download the models elsewhere

1. Download the files from the table below with any browser. Put the files of each model into a folder of its own and leave their names as they are.
2. Take the folders to the computer with Noforgetti.
3. Settings → Privacy → "Bring in models" → "Choose…", or drag the folder into the window. On the first start, use "From a stick or folder…".

Noforgetti recognises the files, checks each one against its SHA-256 hash and puts it where it belongs. It refuses a file that is damaged or was changed. Calls that were waiting for a model then finish by themselves.

| For | Files | Size |
|---|---|---|
| Parakeet: 25 European languages, for most people | [encoder.int8.onnx](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db/encoder.int8.onnx), [decoder.int8.onnx](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db/decoder.int8.onnx), [joiner.int8.onnx](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db/joiner.int8.onnx), [tokens.txt](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/resolve/402e1190ce85b9793118ee223db21fb0d12f52db/tokens.txt) | 672 MB |
| Cohere Transcribe 2: 14 languages, most accurate, needs 16 GB of memory | [cohere-transcribe-2.0-Q8_0.gguf](https://huggingface.co/ggml-org/cohere-transcribe-2.0-GGUF/resolve/b26fe47af11efd31155c56ae45299a56840fcfb8/cohere-transcribe-2.0-Q8_0.gguf), [mmproj-cohere-transcribe-2.0-Q8_0.gguf](https://huggingface.co/ggml-org/cohere-transcribe-2.0-GGUF/resolve/b26fe47af11efd31155c56ae45299a56840fcfb8/mmproj-cohere-transcribe-2.0-Q8_0.gguf) | 2.3 GB |
| Cohere Transcribe 2 Nano: the small one, 8 GB of memory are enough | [cohere-transcribe-2.0-nano-Q8_0.gguf](https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF/resolve/b136349f147af4160b079e667e00601eda37a4a8/cohere-transcribe-2.0-nano-Q8_0.gguf), [mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf](https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF/resolve/b136349f147af4160b079e667e00601eda37a4a8/mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf) | 473 MB |
| Canary: German, English, French, Spanish | [encoder.int8.onnx](https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8/resolve/4651944c4e30d708a566cd561867925ea0dccfa9/encoder.int8.onnx), [decoder.int8.onnx](https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8/resolve/4651944c4e30d708a566cd561867925ea0dccfa9/decoder.int8.onnx), [tokens.txt](https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8/resolve/4651944c4e30d708a566cd561867925ea0dccfa9/tokens.txt) | 1.4 GB |
| Omnilingual: languages the others do not know | [model.int8.onnx](https://huggingface.co/csukuangfj2/sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05/resolve/5243e02858d1428b8fbeeb5f7f1cc6fccf4d9433/model.int8.onnx), [tokens.txt](https://huggingface.co/csukuangfj2/sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05/resolve/5243e02858d1428b8fbeeb5f7f1cc6fccf4d9433/tokens.txt) | 1.0 GB |
| Whisper: 99 languages | [turbo-encoder.int8.onnx](https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-encoder.int8.onnx), [turbo-decoder.int8.onnx](https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-decoder.int8.onnx), [turbo-tokens.txt](https://huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo/resolve/2ca6ff69fc878651b770880507669577ac41c2ff/turbo-tokens.txt) | 1.0 GB |
| Telling speakers apart, goes with every model | [sherpa-onnx-nemotron-3-diarization-int8-2026-12-21.tar.bz2](https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-segmentation-models/sherpa-onnx-nemotron-3-diarization-int8-2026-12-21.tar.bz2), [wespeaker_en_voxceleb_resnet34_LM.onnx](https://huggingface.co/csukuangfj/speaker-embedding-models/resolve/7829dca2f727a909e19d85983779c16db91a8f98/wespeaker_en_voxceleb_resnet34_LM.onnx) | 131 MB |
| Summaries: Qwen 3.5 4B, needs 8 GB of memory | [Qwen3.5-4B-Q4_K_M.gguf](https://huggingface.co/ggml-org/Qwen3.5-4B-GGUF/resolve/8d43d974efc48399cb58957ad49c8b26bf5a109c/Qwen3.5-4B-Q4_K_M.gguf) | 3.0 GB |
| Summaries: Qwen 3.5 9B, needs 16 GB of memory | [Qwen3.5-9B-Q4_K_M.gguf](https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/3885219b6810b007914f3a7950a8d1b469d598a5/Qwen3.5-9B-Q4_K_M.gguf) | 5.7 GB |
| Program for summaries and Cohere, the one for the other computer | Windows (Intel, AMD): [llama-b13335-bin-win-vulkan-x64.zip](https://github.com/ggml-org/llama.cpp/releases/download/b13335/llama-b13335-bin-win-vulkan-x64.zip), Windows on ARM: [llama-b13335-bin-win-vulkan-arm64.zip](https://github.com/ggml-org/llama.cpp/releases/download/b13335/llama-b13335-bin-win-vulkan-arm64.zip), Mac: [llama-b13335-bin-macos-arm64.tar.gz](https://github.com/ggml-org/llama.cpp/releases/download/b13335/llama-b13335-bin-macos-arm64.tar.gz) | about 31 MB |

To begin with, Parakeet and the files for telling speakers apart are enough.

## Load once, then offline

Switch on "Completely offline" on the first page and click "Let's go". Noforgetti downloads the speech model once and opens no connection after that. All that Hugging Face and GitHub see is the request for the files.

## What offline mode means

The window says "Offline" at the bottom left. Noforgetti does not look for updates, fetch a calendar from the internet (it still reads the ones your Mac keeps itself), send feedback or crash reports, renew a licence or use an online service. If you click on another model later, it asks whether it may go online once for that. Turning offline mode off asks first, too.

If your IT fixes offline mode by rule, even that is closed: models then come from a folder only. How to do this for all computers is described under [Deploying Noforgetti](/deploy/#fully-offline).

A new version comes the same way: get a new offline package and open Noforgetti in it. Settings and notes stay.

## Check it yourself

Settings → Privacy → "Latest connections" stays empty. You can also block Noforgetti in the firewall or pull the network cable; nothing will be missing. The source code is public.

## What offline mode does not do

- Notes and audio are ordinary files, and Noforgetti does not encrypt them itself. Turn on BitLocker (Windows) or FileVault (Mac) for that, and keep the notes folder out of OneDrive and iCloud.
- Noforgetti has no approval for classified information, such as from the German BSI for VS-NfD and above.
- You need the others' consent offline, too; see [Recording a call: when is it allowed?](@recording-calls-legal).
