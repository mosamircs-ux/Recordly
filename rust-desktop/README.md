# Recordly Rust Desktop (work in progress)

This branch contains the first **native Rust** implementation, separate from the original Electron source. The current bootstrap includes a native window, clip import, a project/library view and local JSON project save/load.

## Run

```bash
cd rust-desktop
cargo run
```

## Parity checklist

- [ ] Fullscreen, window and region screen capture with platform permissions
- [ ] Mic, system audio and webcam capture
- [ ] Timeline preview and native playback
- [ ] Automatic zoom suggestions and manual zoom keyframes
- [ ] Cursor effects, clicks and motion smoothing
- [ ] Backgrounds, camera overlay, annotations and blur
- [ ] Trimming, splitting, multi-clip rearrangement and undo/redo
- [ ] Local caption generation and editing
- [ ] MP4/GIF rendering and sharing
- [ ] Recordly file-format compatibility and migration
- [ ] Automated parity tests across Windows/macOS/Linux

Not yet a functional recording product. Do not distribute this bootstrap as a completed port. The upstream source uses AGPLv3; preserve notices and evaluate third-party codec/licensing requirements for redistribution.
