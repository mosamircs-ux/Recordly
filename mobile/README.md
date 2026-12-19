# BuildFlow Capture — mobile port of Recordly

Independent Android/iOS port in progress. Derived from [Recordly](../README.md),
whose original source and notices remain in this branch. This port uses a
distinct app name and no upstream branding assets.

## Build locally

Use Flutter 3.29.3, Dart 3.7, JDK 17 and Android SDK, with macOS/Xcode/CocoaPods
for iOS. The script generates standard Android/iOS wrappers and overlays the
committed platform implementations and consent/foreground-service configuration.

```bash
cd mobile
bash scripts/bootstrap-platforms.sh
flutter pub get
flutter analyze
flutter test
flutter build apk --debug
# On macOS:
flutter build ios --simulator
flutter build ios --release --no-codesign
```

Run `flutter run` on a real phone to test the capture APIs. Signed iOS IPA
requires Apple provisioning and signing certificates; an unsigned .app is not
installable directly on an iPhone.

## Implemented in source (device/build verification pending)

- Real Android 10+ screen capture via MediaProjection system consent,
  foreground service with stop notification, H.264 MP4, optional microphone.
- iOS 14+ in-app screen capture via ReplayKit, optional microphone and MP4
  output. This does **not** capture other apps/background; that requires a
  separate Broadcast Upload Extension.
- File-picker video import copied into app-owned storage.
- Local project library saved as versioned JSON and restored after restart.
- Video preview/playback with seek/trim, split at playhead, clip ordering and in-session undo/redo; single-clip MP4 export using Android
  MediaExtractor/MediaMuxer or iOS AVAssetExportSession, and native share sheet.
- Android stream copy aligns start to a preceding keyframe; exact trim, unusual
  codecs, portrait/landscape rotation during capture and A/V synchronization
  need real device testing. Unsupported muxer codecs can fail explicitly.
- Trim validation and project persistence tests.

## Remaining parity and validation

| Upstream feature | Mobile status |
|---|---|
| Display/app capture | Android MediaProjection; iOS in-app only |
| Mic capture | API implementation; device testing pending |
| System audio, separate audio tracks, webcam overlay | Not implemented |
| Pause/countdown, external app iOS broadcast | Not implemented |
| Multi-clip timeline, split, ordering, undo/redo | Editing list supports ordering/split/history; merged timeline playback/export not implemented |
| Automatic zoom, touch/cursor highlights, easing | Not implemented |
| Background/compositor, annotation, blur, crop/aspect settings | Not implemented |
| On-device captions/audio editing | Not implemented |
| GIF export and quality presets | Not implemented |
| Cloud publish/comments and account integration | Not implemented |
| Original .recordly project compatibility | Not implemented (separate versioned mobile JSON) |
| Physical device QA, signing and store releases | Pending |

The branch is not a completed parity port or release. The native services must
be tested against permission denial, notifications, short recordings, orientation
changes, interruption and export failures on physical devices.

## Licensing

The repository is licensed under AGPL-3.0 (see [LICENSE.md](../LICENSE.md)).
Retain [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) and honor
[TRADEMARKS.md](../TRADEMARKS.md); the independent app does not imply
endorsement by the upstream developers.
