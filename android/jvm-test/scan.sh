#!/bin/sh
# Runs the QR decoder of the app on generated camera frames (needs kotlinc; downloads ZXing core once).
set -e
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
KOTLINC=${KOTLINC:-kotlinc}
JAR=${ZXING_JAR:-$HOME/.cache/gamevault/zxing-core-3.5.3.jar}
if [ ! -f "$JAR" ]; then
  mkdir -p "$(dirname "$JAR")"
  curl -fsSL -o "$JAR" https://repo1.maven.org/maven2/com/google/zxing/core/3.5.3/core-3.5.3.jar
fi
OUT=$(mktemp -d)
"$KOTLINC" -cp "$JAR" "$ROOT/android/app/src/main/java/com/gamevault/remote/scan/QrDecoder.kt" "$ROOT/android/jvm-test/ScanTest.kt" -include-runtime -d "$OUT/scantest.jar" 2>&1 | grep -v "^warning" || true
java -cp "$OUT/scantest.jar:$JAR" ScanTestKt
