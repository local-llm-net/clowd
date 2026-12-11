# Voice input

Clowd supports push-to-talk voice input via [Whisper](https://github.com/openai/whisper). Hold the mic button, speak, release; the transcription fills the chat input.

## Enabling voice

1. **Settings → Models → Voice input → Download** fetches Whisper `base.en` (148 MB) into `~/.clowd/models/`.
2. The mic button on the chat input appears.

Any other whisper.cpp model (`ggml-*.bin`, e.g. `ggml-small.bin` for non-English speech) dropped into `~/.clowd/models/` works too. Whisper runs on the same ggml backend as the chat model, in the same process.

## Using it

- Hold :material-microphone: to record.
- Release to stop. Transcription runs locally: `base.en` transcribes an 11 s clip in about 0.5 s on a laptop CPU.
- The result lands in the input. Edit if needed, then press **Enter** to send.

Esc cancels a recording in progress.

## Languages

Multilingual Whisper models (`ggml-small.bin`, `ggml-large-v3-turbo.bin`, ...) detect the spoken language automatically; `*.en` models are English-only.

## Choosing a Whisper model

Whisper comes in several sizes — bigger = more accurate, more RAM, slower.

| Model | Size | RAM | Real-time on CPU |
| --- | --- | --- | --- |
| `tiny` | 75 MB | ~390 MB | Always |
| `base` | 142 MB | ~500 MB | Always |
| `small` | 466 MB | ~1 GB | Usually |
| `medium` | 1.5 GB | ~2.6 GB | Sometimes |

`base.en` is the default: fast enough for push-to-talk on any CPU and accurate for English. Use `small` for other languages.

## Privacy

Audio never leaves your machine. The microphone permission is requested only when you press the mic button. No audio is persisted; only the transcript text reaches the chat.

## Troubleshooting

- **No mic button** — pull a Whisper model first (Models tab).
- **Browser denies mic** — re-launch and click "Allow" when prompted, or grant the permission in System Settings → Privacy.
- **Transcription is wrong** — try a larger Whisper model, or set a language hint in Settings.
