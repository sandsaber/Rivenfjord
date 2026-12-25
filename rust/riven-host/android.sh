#!/usr/bin/env bash
# Build a local debug APK with a throwaway signing key. No network permission.
set -euo pipefail
cd "$(dirname "$0")"
sdk="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
ndk="${ANDROID_NDK_HOME:-$sdk/ndk/30.0.16248370}"
tools="$sdk/build-tools/${BUILD_TOOLS:-36.1.0}"
case "$(uname -s)" in
    Darwin) host=darwin-x86_64 ;;
    Linux) host=linux-x86_64 ;;
    *) echo "Use a macOS or Linux NDK host" >&2; exit 1 ;;
esac
bin="$ndk/toolchains/llvm/prebuilt/$host/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android26-clang"
export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
export AR_aarch64_linux_android="$bin/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-Clink-arg=-Wl,-z,max-page-size=16384"
cargo build --release --locked --lib --target aarch64-linux-android
out="$(cd "${CARGO_TARGET_DIR:-target}" && pwd)"
stage="$(mktemp -d "$out/android.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/lib/arm64-v8a"
cp "$out/aarch64-linux-android/release/libriven_host.so" "$stage/lib/arm64-v8a/"
"$tools/aapt" package -f -M AndroidManifest.xml -I "$sdk/platforms/android-36/android.jar" -F "$stage/app.apk"
(
    cd "$stage"
    zip -q -0 app.apk lib/arm64-v8a/libriven_host.so
    "$tools/zipalign" -P 16 4 app.apk aligned.apk
    keytool -genkeypair -keystore test.p12 -alias demo -storepass android -keyalg RSA \
        -validity 10 -dname "CN=Rivenfjord Local Test"
    "$tools/apksigner" sign --ks test.p12 --ks-pass pass:android --out "$out/host.apk" aligned.apk
    "$tools/apksigner" verify "$out/host.apk"
)
echo "Local APK at $out/host.apk"
