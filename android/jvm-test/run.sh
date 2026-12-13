#!/bin/sh
# Builds the test server and runs the app's network code against it (needs kotlinc).
set -e
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
KOTLINC=${KOTLINC:-kotlinc}
PORT=${PORT:-47990}
CODE=a1b2c3d4e5f6
(cd "$ROOT/src-tauri" && cargo build --example remote_test_server)
"$ROOT/src-tauri/target/debug/examples/remote_test_server" $PORT $CODE > /tmp/gv-test-server.log &
PID=$!
trap 'kill $PID 2>/dev/null' EXIT
for i in $(seq 1 50); do grep -q READY /tmp/gv-test-server.log 2>/dev/null && break; sleep 0.2; done
FP=$(awk '/READY/{print $3}' /tmp/gv-test-server.log)
OUT=$(mktemp -d)
"$KOTLINC" "$ROOT/android/app/src/main/java/com/gamevault/remote/net" "$ROOT/android/jvm-test/NetTest.kt" -include-runtime -d "$OUT/nettest.jar" 2>&1 | grep -v "^warning" || true
java -jar "$OUT/nettest.jar" $PORT "$FP" $CODE
