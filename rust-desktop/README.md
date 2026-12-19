# BuildFlow Capture — Rust desktop (experimental)

A separately branded, AGPLv3-licensed Rust port in the Recordly fork. Original Recordly source remains in this branch for reference, with its license, attributions, and trademarks intact. This is not an official Recordly build.

## Requirements

Rust stable, FFmpeg, FFprobe, FFplay on PATH. FFmpeg must include H.264/libx264, AAC, the needed capture input, and GIF filters. Install FFmpeg separately on Windows/macOS before running the built application; Finder launches search Homebrew's standard install paths automatically. Alternatively configure RECORDLY_FFMPEG, RECORDLY_FFPROBE and RECORDLY_FFPLAY to their absolute paths.

```sh
cd rust-desktop
cargo run
cargo test
```

On Linux install build-essential, pkg-config, graphics/X11/Wayland build dependencies, GTK and FFmpeg.

### Capture

- Windows: source `desktop`, or a window name with `title=...`; select capture resolution and optional DirectShow audio device name (list with `ffmpeg -list_devices true -f dshow -i dummy`).
- Linux: X11 only; source `:0.0+0,0` (adjust to your display and region), optional PulseAudio source (`default` or a source listed with `pactl list short sources`).
- macOS: grant Screen Recording and Microphone permission in System Settings. List AVFoundation devices with `ffmpeg -f avfoundation -list_devices true -i ""`. Enter the screen index, optional audio index. Capture dimensions are selected by AVFoundation.
- Start recording explicitly; use the countdown and click Stop and save. Inspect the adjacent .capture.log if capture fails. Select a new destination; existing recordings are not overwritten.

### Editing

Import clips and arrange them on the timeline. Select one to trim/split, change speed/volume, or set a static zoom and focus. Preview the source segment externally with FFplay (not the fully composed timeline). Change output size, background color/padding, FPS and quality. Export MP4 or looping GIF. FFmpeg is an external runtime dependency; the app does not claim to include it.

### Parity status

- Implemented: explicit screen capture backend for X11, DirectShow/GDI and AVFoundation (platform tests still required); optional audio; countdown and stop; video import; local project serialization; trim/split/remove/reorder, undo/redo; static zoom, solid background and padding; speed and volume; MP4/GIF export.
- Outstanding: Windows/macOS actual-device capture QA, Wayland portal capture, pause/resume, automatic zoom and keyframes, cursor telemetry/effects, webcam overlays, composited preview, blur/text/sticker annotations, speech-model captions, timeline audio tracks, share service, i18n/preferences/shortcuts, original .recordly file compatibility. Projects use the distinct .buildflow format to prevent overwriting or misinterpreting upstream .recordly files.
- CI packages unsigned executables and attempts unsigned Windows Setup, Linux DEB and macOS DMG; the binary remains available even if packaging fails. Neither signing nor notarization is configured. GitHub builds and OS capture require verification. Redistribution must preserve repository license and notices; third-party FFmpeg binaries are not bundled.
