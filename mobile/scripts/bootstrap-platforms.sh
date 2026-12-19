#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
# Pin Flutter 3.29.3 in CI; local developers should use same version.
# Generate platform wrappers without touching committed application sources.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
flutter create --no-pub --platforms android,ios --org dev.recordlyport --project-name recordly_mobile "$tmp/recordly_mobile"
cp -R "$tmp/recordly_mobile/android" .
cp -R "$tmp/recordly_mobile/ios" .
pkg=android/app/src/main/kotlin/dev/recordlyport/recordly_mobile
cp native/android/*.kt "$pkg/"
cp native/ios/AppDelegate.swift ios/Runner/AppDelegate.swift
python3 - <<'PY'
from pathlib import Path
import xml.etree.ElementTree as ET
import plistlib
import re

a='{http://schemas.android.com/apk/res/android}'
ET.register_namespace('android', a[1:-1])
manifest=Path('android/app/src/main/AndroidManifest.xml')
tree=ET.parse(manifest)
root=tree.getroot()
for permission in ('android.permission.RECORD_AUDIO',
                   'android.permission.FOREGROUND_SERVICE',
                   'android.permission.FOREGROUND_SERVICE_MEDIA_PROJECTION',
                   'android.permission.FOREGROUND_SERVICE_MICROPHONE'):
    ET.SubElement(root,'uses-permission',{a+'name':permission})
app=root.find('application')
app.set(a+'label','BuildFlow Capture')
ET.SubElement(app,'service',{a+'name':'.CaptureService',a+'exported':'false',
    a+'foregroundServiceType':'mediaProjection|microphone'})
tree.write(manifest,encoding='utf-8',xml_declaration=True)
gradle=Path('android/app/build.gradle.kts')
if not gradle.exists(): gradle=Path('android/app/build.gradle')
text=gradle.read_text()
text,changed=re.subn(r'minSdk(?:Version)?\s*(?:=\s*)?flutter.minSdkVersion',
    'minSdk = 29' if gradle.suffix=='.kts' else 'minSdkVersion 29',text)
if not changed:
    raise RuntimeError('Unexpected generated Android template: could not set minimum API')
gradle.write_text(text)
p=Path('ios/Runner/Info.plist')
data=plistlib.loads(p.read_bytes())
data['NSMicrophoneUsageDescription']='Record your voice when microphone capture is enabled.'
data['CFBundleDisplayName']='BuildFlow Capture'
p.write_bytes(plistlib.dumps(data))
p=Path('ios/Runner.xcodeproj/project.pbxproj')
text=p.read_text()
text,n=re.subn(r'IPHONEOS_DEPLOYMENT_TARGET = [\d.]+;', 'IPHONEOS_DEPLOYMENT_TARGET = 14.0;',text)
if n==0: raise RuntimeError('Unexpected iOS project template')
p.write_text(text)
p=Path('ios/Podfile')
if p.exists():
    text=p.read_text()
    text=re.sub(r"(?m)^#?\s*platform :ios,.*$", "platform :ios, '14.0'",text)
    p.write_text(text)
PY
