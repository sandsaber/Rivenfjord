#!/usr/bin/env bash
# Run only on an unlocked test device. Refuse to replace an installed copy.
set -euo pipefail
out="${1:?pass an output folder}"
device="${2:?pass a device selector}"
package=org.rivenfjord.host
apk="$(dirname "$0")/target/host.apk"
test -f "$apk"
mkdir -p "$out"
test ! -e "$out/record" && test ! -e "$out/time" || exit 1
phone() { adb -s "$device" "$@"; }
installed=$(phone shell pm list packages "$package")
if [[ -n "$installed" ]]; then echo "Test package already installed" >&2; exit 1; fi
phone install --no-streaming "$apk"
trap 'phone uninstall "$package"' EXIT
phone shell run-as "$package" mkdir -p files
for mode in time record resume; do
    case "$mode" in
        time) end=time/done ;;
        record) end=record/saved ;;
        resume) end=record/done ;;
    esac
    phone shell am force-stop "$package"
    phone shell "run-as $package sh -c 'echo $mode > files/mode'"
    phone shell am start -W -n "$package/android.app.NativeActivity" >/dev/null
    for attempt in {1..120}; do
        if phone shell run-as "$package" test -s files/failure; then
            phone shell run-as "$package" cat files/failure
            exit 1
        fi
        if phone shell run-as "$package" test -s "files/$end"; then break; fi
        if ((attempt>4)) && ! phone shell pidof "$package" >/dev/null; then
            echo "Host exited during $mode" >&2
            exit 1
        fi
        sleep 1
    done
    phone shell run-as "$package" test -s "files/$end"
    echo "$mode complete"
done
phone shell am force-stop "$package"
phone exec-out run-as "$package" tar -C files -cf - record time | tar -xf - -C "$out"
