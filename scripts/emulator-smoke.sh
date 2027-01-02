#!/usr/bin/env bash
set -euo pipefail

APK=$(find apks -name "*x86_64*.apk" | head -n 1)
if [ -z "$APK" ]; then
  echo "APKs disponibles:"
  find apks -type f
  exit 1
fi

echo "Instalando $APK"
adb install -r "$APK"
adb shell dumpsys package app.repubdroid.rust | grep -E "versionCode|versionName" || true

adb logcat -c
echo "=== Arranque frío ==="
START_OUT=$(adb shell am start -W -n app.repubdroid.rust/.MainActivity)
echo "$START_OUT"

sleep 4
PID=$(adb shell pidof app.repubdroid.rust || true)
if [ -z "$PID" ]; then
  echo "::error::La app no siguió viva tras arrancar"
  adb logcat -d | tail -n 120
  exit 1
fi
echo "Proceso vivo con PID=$PID"

adb shell dumpsys meminfo app.repubdroid.rust | head -n 35 || true
echo "=== Logcat filtrado ==="
adb logcat -d -s RustStdoutStderr:* chromium:* AndroidRuntime:* || true

adb exec-out screencap -p > emulator-home.png

echo "=== Reinstalación encima (-r) ==="
adb install -r "$APK"
adb shell am start -W -n app.repubdroid.rust/.MainActivity
sleep 2
PID_AFTER=$(adb shell pidof app.repubdroid.rust || true)
if [ -z "$PID_AFTER" ]; then
  echo "::error::La app no siguió viva tras reinstalar con -r"
  adb logcat -d | tail -n 120
  exit 1
fi
echo "Proceso vivo tras reinstalación con PID=$PID_AFTER"

echo "=== Push fixture EPUB ==="
adb push fixtures/basico_epub3.epub /sdcard/Download/basico_epub3.epub
