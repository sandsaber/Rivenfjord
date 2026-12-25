#!/usr/bin/env bash
# Run only on an unlocked test device. Refuse to replace an installed copy.
set -euo pipefail
out="${1:?pass an output folder}"
device="${2:?pass a device selector}"
package=org.rivenfjord.host
apk="$(dirname "$0")/target/host.apk"
test -f "$apk"
mkdir -p "$out"
case "${3:-wall}" in
    retry) modes=(retry-control retry-record retry-resume)
           folders=(retry-full retry) ;;
    twin) modes=(twin-time twin-offset twin-control twin-record twin-resume)
          folders=(twin-time twin-offset twin-full twin) ;;
    drift) modes=(drift-wide-time drift-time drift-wide drift-control drift-record drift-resume)
           folders=(drift-wide-time drift-time drift-wide drift-full drift) ;;
    jam) modes=(jam-fixed-time jam-time jam-fixed jam-control jam-record jam-resume)
         folders=(jam-fixed-time jam-time jam-fixed jam-full jam) ;;
    flood) modes=(flood-full-time flood-time flood-control flood-record flood-resume)
           folders=(flood-full-time flood-time flood-full flood) ;;
    roof) modes=(roof-full-time roof-time roof-control roof-record roof-resume)
          folders=(roof-full-time roof-time roof-full roof) ;;
    saves) modes=(dig-time save-time dig-record dig-resume save-crash save-recover)
           folders=(aim aim-time save-time crash) ;;
    saves-reverse) modes=(save-time dig-time); folders=(aim-time save-time) ;;
    dig) modes=(dig-time dig-record dig-resume); folders=(aim aim-time) ;;
    wall) modes=(time record resume); folders=(record time) ;;
    mine) modes=(resident-time mine-time resident mine-record mine-resume)
          folders=(stream resident stream-time resident-time) ;;
    prefetch) modes=(sync-time ahead-time sync sync-resume ahead ahead-resume)
              folders=(sync ahead sync-time ahead-time) ;;
    prefetch-reverse) modes=(ahead-time sync-time)
                      folders=(ahead-time sync-time) ;;
    *) echo "Choose wall, mine, dig, roof, flood, jam, drift, twin, retry, saves, saves-reverse, prefetch or prefetch-reverse" >&2; exit 1 ;;
esac
for folder in "${folders[@]}"; do test ! -e "$out/$folder" || exit 1; done
phone() { adb -s "$device" "$@"; }
installed=$(phone shell pm list packages "$package")
if [[ -n "$installed" ]]; then echo "Test package already installed" >&2; exit 1; fi
phone install --no-streaming "$apk"
trap 'phone uninstall "$package"' EXIT
phone shell run-as "$package" mkdir -p files
for mode in "${modes[@]}"; do
    case "$mode" in
        sync-time|ahead-time|resident-time) end="$mode/done" ;;
        sync|ahead) end="$mode/saved" ;;
        sync-resume|ahead-resume) end="${mode%-resume}/done" ;;
        retry-control) end=retry-full/done ;;
        retry-record) end=retry/saved ;;
        retry-resume) end=retry/done ;;
        twin-time|twin-offset) end="$mode/done" ;;
        twin-control) end=twin-full/done ;;
        twin-record) end=twin/saved ;;
        twin-resume) end=twin/done ;;
        drift-wide-time|drift-time|drift-wide) end="$mode/done" ;;
        drift-control) end=drift-full/done ;;
        drift-record) end=drift/saved ;;
        drift-resume) end=drift/done ;;
        jam-fixed-time|jam-time|jam-fixed) end="$mode/done" ;;
        jam-control) end=jam-full/done ;;
        jam-record) end=jam/saved ;;
        jam-resume) end=jam/done ;;
        flood-control) end=flood-full/done ;;
        flood-record) end=flood/saved ;;
        flood-resume) end=flood/done ;;
        flood-time|flood-full-time|roof-time|roof-full-time) end="$mode/done" ;;
        roof-control) end=roof-full/done ;;
        roof-record) end=roof/saved ;;
        roof-resume) end=roof/done ;;
        save-time) end=save-time/done ;;
        save-crash) end=crash/saved ;;
        save-recover) end=crash/done ;;
        dig-time) end=aim-time/done ;;
        dig-record) end=aim/saved ;;
        dig-resume) end=aim/done ;;
        mine-time) end=stream-time/done ;;
        resident) end=resident/done ;;
        mine-record) end=stream/saved ;;
        mine-resume) end=stream/done ;;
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
phone exec-out run-as "$package" tar -C files -cf - "${folders[@]}" | tar -xf - -C "$out"
