#!/usr/bin/env bash
# A display harness for scripts/benchmark-coast.py (--runner). A private
# headless gamescope draws on the real GPU, presents every frame the game
# draws and shows no window, so a shared desktop neither throttles the
# frames nor sees them. Needs gamescope 3.14 or later.
#
# Receives WIDTH HEIGHT DEMO, then the Godot arguments. Gamescope's Vulkan
# swapchain layer offers a game no present mode without VSync, so the game
# runs without that layer. The game's output reaches the runner when
# gamescope exits; the kernel journal watch of the runner covers a fault
# during the trial.
set -u
width="$1"
height="$2"
demo="$3"
shift 3
work="$(mktemp -d "${TMPDIR:-/tmp}/rivenfjord-display.XXXXXX")"
if [ ! -d "$work" ]; then
    echo "DISPLAY: no temporary folder for the game's output" >&2
    exit 70
fi
export GV_GAME_OUT="$work/game.out"
# The runner stops a trial by signalling the process group, which reaches
# this script too: the folder goes on exit, interrupt or termination.
trap 'rm -rf "$work"' EXIT
trap 'exit 143' TERM
trap 'exit 130' INT
gamescope --backend headless -W "$width" -H "$height" -r 1000 --immediate-flips \
    --force-windows-fullscreen \
    -- bash -c 'env -u ENABLE_GAMESCOPE_WSI bash "$0" "$@" > "$GV_GAME_OUT" 2>&1; echo $? > "$GV_GAME_OUT.rc"' \
    "$demo/start.sh" "$@" > "$work/gamescope.log" 2>&1
code=$?
if [ -f "$GV_GAME_OUT" ]; then
    cat "$GV_GAME_OUT"
else
    echo "DISPLAY: the game left no output; gamescope exited $code" >&2
    cat "$work/gamescope.log" >&2
fi
rc="$code"
if [ -f "$GV_GAME_OUT.rc" ]; then
    rc="$(cat "$GV_GAME_OUT.rc")"
fi
exit "$rc"
