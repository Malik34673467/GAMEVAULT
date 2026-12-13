#!/bin/sh
# Checks how PC mouse/keyboard events become finger gestures on the phone (needs kotlinc).
set -e
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
KOTLINC=${KOTLINC:-kotlinc}
OUT=$(mktemp -d)
"$KOTLINC" "$ROOT/android/app/src/main/java/com/gamevault/remote/control/Gestures.kt" "$ROOT/android/app/src/main/java/com/gamevault/remote/net/Json.kt" "$ROOT/android/jvm-test/GestureTest.kt" -include-runtime -d "$OUT/gestures.jar" 2>&1 | grep -v "^warning" || true
java -jar "$OUT/gestures.jar"
