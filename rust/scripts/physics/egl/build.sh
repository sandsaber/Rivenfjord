#!/usr/bin/env bash
# Standalone Android viewer for unattended USB tests with no activity.
set -euo pipefail
out=${1:?Output jar path}
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
api="$sdk/platforms/android-${API:-36}/android.jar"
classes=$(mktemp -d)
trap 'rm -rf "$classes"' EXIT
javac --release 11 -classpath "$api" -d "$classes" "$(dirname "$0")/Castle.java"
"$sdk/build-tools/${TOOLS:-35.0.0}/d8" --min-api 26 --lib "$api" --output "$out" "$classes"/*.class
