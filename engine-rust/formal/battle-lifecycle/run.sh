#!/usr/bin/env bash
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TOOLS="$DIR/../../../env-rust/formal/.tools"
JRE_DIR="$TOOLS/jdk-21.0.13+9-jre"
JAVA="$JRE_DIR/bin/java"
JAR="$TOOLS/tla2tools.jar"

if [ ! -x "$JAVA" ] || [ ! -f "$JAR" ]; then
    "$DIR/../../../env-rust/formal/global-phase/run.sh" > /dev/null
fi

WORK="$TOOLS/run-battle-lifecycle"
rm -rf "$WORK"
mkdir -p "$WORK"
cp "$DIR/BattleLifecycle.tla" "$DIR/BattleLifecycle.cfg" "$WORK"/
cd "$WORK"
"$JAVA" -cp "$JAR" tlc2.TLC -workers auto -config BattleLifecycle.cfg BattleLifecycle.tla
