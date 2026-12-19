# Recordly Mobile - Android & iOS (work in progress)

Flutter app foundation for Android and iOS. The current code implements a responsive home screen and video imports into an in-memory clip list. **It does not yet record, edit, export, or share video.**

## Bootstrap platform projects and run

The `android/` and `ios/` platform scaffolding has not been generated or committed. Install Flutter, then run:

```bash
cd mobile
flutter create --platforms=android,ios --project-name recordly_mobile .
flutter pub get
flutter run
```

Build Android with `flutter build apk --release`; build iOS with `flutter build ipa --release` on macOS with Xcode and valid signing credentials after implementing platform integration.

## Required native capabilities

- [ ] Android MediaProjection recording via foreground service + required consent
- [ ] iOS ReplayKit screen capture / Broadcast Upload Extension and explicit permissions
- [ ] Mic/system audio/camera capture under OS-specific restrictions
- [ ] Clip preview, timeline editing and trim/split
- [ ] Auto zoom adapted to touch events and manual keyframes
- [ ] Backgrounds, overlays, captions and annotations
- [ ] MP4/GIF export, quality presets, project persistence and sharing
- [ ] Mobile-friendly UX faithful to the desktop editor
- [ ] Platform integration tests and CI-produced APK/iOS archives

Desktop system-audio capture, cursor tracking and unrestricted window capture cannot be replicated identically on all mobile OS versions. Match user-facing workflow where APIs permit; document exceptions.

Recordly upstream is licensed under AGPLv3. Preserve the license and required source notices before distribution.
