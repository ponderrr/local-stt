# WhisperType

Local, private dictation. Press **Ctrl+Shift+Space**, speak, press it again, and the
words are typed into whatever app has focus. Speech is transcribed on your machine by
[whisper.cpp](https://github.com/ggml-org/whisper.cpp); nothing leaves it except the
one-time model download from Hugging Face.

## How it works

1. The hotkey starts recording from the microphone (cpal).
2. The second press stops it. The clip is averaged down to 16 kHz mono.
3. Whisper transcribes the whole clip once (Metal on macOS, CUDA if built with it).
4. The text is typed into the focused app (enigo) and shown in the window with a Copy button.

There is no streaming and no voice-activity detection: you decide when speech starts and
stops, so one pass over the finished clip is both simpler and more accurate.

## Build

Needs Rust, Node 22+, and CMake.

```bash
npm install
```

```bash
npm run tauri dev
```

```bash
npm run tauri build
```

- **macOS:** Metal is enabled automatically. Grant the app Microphone and Accessibility
  access when asked (Accessibility is what lets it type into other apps).
- **Linux:** install the Tauri prerequisites plus `libpulse-dev` (Debian/Ubuntu) or
  `libpulse` (Arch). For NVIDIA GPUs build with `npm run tauri build -- --features cuda`;
  RTX 50-series cards also need `CMAKE_CUDA_ARCHITECTURES=120`.

## Checks

```bash
npm run check
```

```bash
cd backend && cargo clippy --all-targets && cargo test
```

`npm run check` runs `tsc` and type-aware ESLint (`eslint.config.js`): no `any`, no `as`
casts, no `!`, no enums or classes, and every `switch` over a union must be exhaustive.
Clippy runs pedantic and nursery lints and denies `unwrap`, `expect`, `panic` and slice
indexing (`backend/Cargo.toml`).

## Files

| Path | What it does |
|---|---|
| `backend/src/lib.rs` | Dictation state machine, Whisper, typing, the Tauri commands |
| `backend/src/audio.rs` | Microphone capture, downmix and resampling |
| `backend/src/models.rs` | The model list, paths and download |
| `backend/src/settings.rs` | Settings saved to `~/.whispertype/settings.json` |
| `frontend/src/ipc.ts` | Typed wrappers for every command and event |
| `frontend/src/main.tsx` | The whole UI |

Models live in `~/.whispertype/models`.

## License

MIT
