# Voice input

Clowd supports push-to-talk voice input via [Whisper](https://github.com/openai/whisper). Hold the mic button, speak, release; the transcription fills the chat input.

## Enabling voice

1. **Models** tab → **Pull** `whisper-small` (~466 MB).
2. The mic button on the chat input becomes active.

## Using it

- Hold :material-microphone: to record.
- Release to stop. Transcription runs locally; takes ~1–3s for a 10s clip on a modern laptop.
- The result lands in the input. Edit if needed, then press **Enter** to send.

Esc cancels a recording in progress.

## Languages

Whisper supports 99 languages out of the box. Set the language hint in **Settings → Voice → Language** for better accuracy on non-English speech.

## Choosing a Whisper model

Whisper comes in several sizes — bigger = more accurate, more RAM, slower.

| Model | Size | RAM | Real-time on CPU |
| --- | --- | --- | --- |
| `tiny` | 75 MB | ~390 MB | Always |
| `base` | 142 MB | ~500 MB | Always |
| `small` | 466 MB | ~1 GB | Usually |
| `medium` | 1.5 GB | ~2.6 GB | Sometimes |

`small` is the default and a good balance.

## Privacy

Audio never leaves your machine. The microphone permission is requested only when you press the mic button. No audio is persisted; only the transcript text reaches the chat.

## Troubleshooting

- **No mic button** — pull a Whisper model first (Models tab).
- **Browser denies mic** — re-launch and click "Allow" when prompted, or grant the permission in System Settings → Privacy.
- **Transcription is wrong** — try a larger Whisper model, or set a language hint in Settings.
