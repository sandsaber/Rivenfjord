#!/usr/bin/env bash
# Builds the voxel-gdext library and runs the headless Godot smoke tests.
#
# The compiled `.so`/`.dylib`/`.dll` is a build artifact (git-ignored), so on a
# clean checkout it must be produced before Godot can load the GDExtension.
# This script does that, copies the artifact next to the .gdextension, then runs
# all checks. Requires `cargo` and `godot` on PATH.
#
# Usage:  ./voxel-gdext/smoke_test/run_smoke_test.sh [--release] [--script-callbacks] [--zstd] [--render]
#
# The two script classes of upstream, `VoxelGeneratorScript` and
# `VoxelStreamScript`, are a cargo feature that costs every call from a script;
# a plain build leaves it out and this driver skips their check. Build with the
# feature and run every check with `--script-callbacks`.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_RUST="$(cd "$SCRIPT_DIR/../.." && pwd)"
PROFILE="debug"
SCRIPT_CALLBACKS=
ZSTD=
RENDER=
GODOT="${GODOT:-godot}"
TIMEOUT_SECONDS="${GODOT_SMOKE_TIMEOUT_SECONDS:-180}"

if [[ ! "$TIMEOUT_SECONDS" =~ ^[1-9][0-9]*$ ]]; then
	echo "GODOT_SMOKE_TIMEOUT_SECONDS must be a positive integer" >&2
	exit 2
fi

# With the flag a check stays in the process group of the driver, where the
# interrupt of a terminal reaches it. Without it `timeout` is a group of its
# own: the interrupt reaches the driver alone, which waits for the check to
# end by itself before its EXIT trap runs.
TIMEOUT_FOREGROUND=
if command -v timeout >/dev/null 2>&1 && timeout --help 2>&1 | grep -- '--foreground' >/dev/null; then
	TIMEOUT_FOREGROUND=--foreground
fi

LOG_DIR="$(mktemp -d /tmp/voxel-gdext-smoke.XXXXXX)"
R9_DIR=
SKIPPED=0

# Sends a signal to a process and to everything under it.
signal_tree() {
	local child
	for child in $(pgrep -P "$2" 2>/dev/null); do
		signal_tree "$1" "$child"
	done
	kill "-$1" "$2" 2>/dev/null || true
}

# Stops a check the driver still runs when a signal ends the driver in the
# middle of one: nothing is to write into a directory the cleanup takes away,
# and no Godot is to outlive the driver. A check that feels the signal with
# the driver is gone by the time this runs.
stop_check() {
	local child waited=0
	for child in $(pgrep -P "$$" 2>/dev/null); do
		signal_tree TERM "$child"
	done
	while pgrep -P "$$" >/dev/null 2>&1 && (( waited < 50 )); do
		sleep 0.1
		waited=$((waited + 1))
	done
	for child in $(pgrep -P "$$" 2>/dev/null); do
		signal_tree KILL "$child"
	done
}

cleanup_logs() {
	stop_check
	if [[ "$LOG_DIR" == /tmp/voxel-gdext-smoke.* ]]; then
		rm -rf -- "$LOG_DIR"
	else
		echo "refusing to remove unexpected smoke log directory: $LOG_DIR" >&2
		return 1
	fi
	# The world of the shutdown-failure check outlives the check that
	# cannot write to it, and a failure of the check can leave the write
	# bit off; take it back before removing the tree.
	if [[ -n "$R9_DIR" && "$R9_DIR" == /tmp/voxel-r9-save.* ]]; then
		chmod -R u+w "$R9_DIR" 2>/dev/null
		rm -rf -- "$R9_DIR"
	fi
}
trap cleanup_logs EXIT

run_with_deadline() {
	if [[ "${GODOT_SMOKE_FORCE_WATCHDOG:-0}" != "1" ]]; then
		if command -v timeout >/dev/null 2>&1; then
			timeout $TIMEOUT_FOREGROUND "$TIMEOUT_SECONDS" "$@"
			return
		fi
		if command -v gtimeout >/dev/null 2>&1; then
			gtimeout "$TIMEOUT_SECONDS" "$@"
			return
		fi
	fi

	# Portable fallback for macOS and minimal systems without GNU coreutils.
	local deadline_marker
	deadline_marker="$(mktemp "$LOG_DIR/deadline.XXXXXX")"
	"$@" &
	local command_pid=$!
	(
		sleep "$TIMEOUT_SECONDS"
		if kill -0 "$command_pid" 2>/dev/null; then
			printf 'timed_out\n' > "$deadline_marker"
			if command -v pkill >/dev/null 2>&1; then
				pkill -TERM -P "$command_pid" 2>/dev/null || true
			fi
			kill -TERM "$command_pid" 2>/dev/null || true
			sleep 5
			if command -v pkill >/dev/null 2>&1; then
				pkill -KILL -P "$command_pid" 2>/dev/null || true
			fi
			kill -KILL "$command_pid" 2>/dev/null || true
		fi
	) >/dev/null 2>&1 &
	local watchdog_pid=$!
	local command_status
	if wait "$command_pid"; then
		command_status=0
	else
		command_status=$?
	fi
	kill "$watchdog_pid" 2>/dev/null || true
	wait "$watchdog_pid" 2>/dev/null || true
	if [[ -s "$deadline_marker" ]]; then
		return 124
	fi
	return "$command_status"
}

run_godot_check() {
	local label="$1"
	shift
	# Options of the check come before the command. `--expect-shutdown-failed`
	# is for the one check whose scene makes a failed shutdown on purpose: the
	# line is its premise, so it is neither a failure nor optional there.
	# `--require` names a line the log must hold, an extended regular
	# expression, for what only the log shows.
	local expect_shutdown_failed=0
	local -a required=()
	while [[ $# -gt 0 ]]; do
		case "$1" in
			--expect-shutdown-failed) expect_shutdown_failed=1; shift;;
			--require) required+=("$2"); shift 2;;
			*) break;;
		esac
	done
	local log_file
	log_file="$(mktemp "$LOG_DIR/check.XXXXXX")"
	local -a pipeline_status

	set +e
	run_with_deadline "$@" 2>&1 | tee "$log_file"
	pipeline_status=("${PIPESTATUS[@]}")
	set -e

	if (( pipeline_status[1] != 0 )); then
		echo "smoke check '$label' could not write its diagnostic log" >&2
		return "${pipeline_status[1]}"
	fi
	if (( pipeline_status[0] != 0 )); then
		echo "smoke check '$label' exited ${pipeline_status[0]}" >&2
		return "${pipeline_status[0]}"
	fi
	if grep -E -q '\[panic |panicked at|fatal runtime error' "$log_file"; then
		echo "smoke check '$label' emitted a fatal Rust runtime diagnostic" >&2
		return 1
	fi
	# A GDScript error aborts the function it is in: the assertions after it
	# never run, so the scene would still report "0 failure(s)".
	if grep -E -q '^SCRIPT ERROR:|Parse Error:' "$log_file"; then
		echo "smoke check '$label' hit a GDScript error; later assertions were skipped" >&2
		return 1
	fi
	# A terrain that fails to shut down leaves its bookkeeping inconsistent;
	# scenes trigger other errors on purpose, which say what was refused.
	# The shutdown-failure check makes one on purpose (R9): the line is its
	# premise, and the scene holds the rest -- the retry of the flush once
	# the directory takes writes again. A `residency mismatch` stays fatal
	# there too, so the two are asked separately.
	if grep -E -q 'residency mismatch' "$log_file"; then
		echo "smoke check '$label' left a terrain that could not shut down" >&2
		return 1
	fi
	if grep -E -q 'shutdown failed' "$log_file"; then
		if (( expect_shutdown_failed )); then
			echo "smoke check '$label' reports the failed shutdown it exists to run" >&2
		else
			echo "smoke check '$label' left a terrain that could not shut down" >&2
			return 1
		fi
	elif (( expect_shutdown_failed )); then
		echo "smoke check '$label' was to make a failed shutdown, and its log reports none" >&2
		return 1
	fi
	local pattern
	# macOS Bash 3.2 treats an empty array as unset under nounset. Expand
	# zero arguments for ordinary checks and keep each expression intact.
	for pattern in ${required[@]+"${required[@]}"}; do
		if grep -E -q -- "$pattern" "$log_file"; then
			echo "smoke check '$label' reports what it must: $pattern" >&2
		else
			echo "smoke check '$label' was to report /$pattern/, and its log does not" >&2
			return 1
		fi
	done
	# Instances left behind at exit are only a warning Godot prints, while the
	# scene still reports its failures and exits 0: a handler of a signal that
	# captures what emits it, or an object the port does not let go of.
	if grep -E -q 'ObjectDB instances leaked at exit' "$log_file"; then
		echo "smoke check '$label' left instances behind at exit" >&2
		return 1
	fi
}

while [[ $# -gt 0 ]]; do
	case "$1" in
		--release) PROFILE="release"; shift;;
		--script-callbacks) SCRIPT_CALLBACKS=1; shift;;
		--zstd) ZSTD=1; shift;;
		--render) RENDER=1; shift;;
		*) echo "unknown arg: $1" >&2; exit 2;;
	esac
done

cd "$REPO_RUST"
echo ">> building voxel-gdext ($PROFILE${SCRIPT_CALLBACKS:+, script-callbacks})..."
BUILD_ARGS=(-p voxel-gdext)
if [[ "$PROFILE" == "release" ]]; then
	BUILD_ARGS+=(--release)
fi
if [[ -n "${SCRIPT_CALLBACKS:-}" ]]; then
	BUILD_ARGS+=(--features script-callbacks)
fi
if [[ -n "$ZSTD" ]]; then
	BUILD_ARGS+=(--features zstd)
fi
export VOXEL_TEST_ZSTD="${ZSTD:-0}"
# The build script embeds the commit git names for the checkout. Git refuses
# a checkout owned by another uid ("dubious ownership"), as root meets one
# here, and would leave the marker that the checks refuse: for this one
# command the driver trusts the checkout it builds.
GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=safe.directory GIT_CONFIG_VALUE_0='*' \
	cargo build --locked "${BUILD_ARGS[@]}"

# Copy the artifact next to the .gdextension (which points at res://libvoxel_gdext.so).
EXT="so"; [[ "$(uname -s)" == "Darwin" ]] && EXT="dylib"
SRC="${CARGO_TARGET_DIR:-$REPO_RUST/target}/$PROFILE/libvoxel_gdext.$EXT"
DST="$SCRIPT_DIR/libvoxel_gdext.$EXT"
cp -f "$SRC" "$DST"
echo ">> copied $SRC -> $DST ($(wc -c < "$DST") bytes)"
ls -l "$DST" "$SCRIPT_DIR/voxel_gdext.gdextension"

# The parser resolves native superclasses before loading scene resources.
# A clean checkout has no editor-generated extension list, so seed the
# smoke project's descriptor before running a scene that extends VoxelTerrain.
mkdir -p "$SCRIPT_DIR/.godot"
extension_list="$SCRIPT_DIR/.godot/extension_list.cfg"
if ! grep -Fxq 'res://voxel_gdext.gdextension' "$extension_list" 2>/dev/null; then
	printf '%s\n' 'res://voxel_gdext.gdextension' >> "$extension_list"
fi

echo
echo ">> [1/21] API test (class registration, func surface, property usage, hints)..."
run_godot_check "API" \
	"$GODOT" --headless --path "$SCRIPT_DIR" --verbose api_test.tscn

echo
echo ">> [2/21] runtime paging test (terrain + generator + viewer, real frames)..."
run_godot_check "runtime paging" \
	"$GODOT" --headless --path "$SCRIPT_DIR" runtime_scene.tscn

echo
echo ">> [3/21] smoke scene (VoxelTerrain node in a scene)..."
run_godot_check "smoke scene" \
	"$GODOT" --headless --path "$SCRIPT_DIR" smoke_test.tscn

echo
echo ">> [4/21] runtime correctness (remesh + unload + safety + persistence)..."
run_godot_check "runtime correctness" \
	"$GODOT" --headless --path "$SCRIPT_DIR" runtime_correctness.tscn

echo
echo ">> [5/21] 3-LOD Variable LOD integration (multi-LOD paging, split/join, negatives)..."
run_godot_check "variable lod 3" \
	"$GODOT" --headless --path "$SCRIPT_DIR" variable_lod_3.tscn

echo
echo ">> [6/21] blocky library on terrain (type channel + baked cube)..."
run_godot_check "blocky terrain" \
	"$GODOT" --headless --path "$SCRIPT_DIR" blocky_terrain.tscn

echo
echo ">> [7/21] voxel tools (buffer/terrain/LOD tools + blocky library terrain)..."
run_godot_check "voxel tools" \
	"$GODOT" --headless --path "$SCRIPT_DIR" voxel_tool.tscn

echo
echo ">> [8/21] graph function (typed nodes, wires, parameters, sub-functions, save and load)..."
run_godot_check "graph function" \
	"$GODOT" --headless --path "$SCRIPT_DIR" graph_function.tscn

echo
echo ">> [9/21] instancer streaming on terrain (per-block spawn + unload)..."
run_godot_check "instancer streaming" \
	"$GODOT" --headless --path "$SCRIPT_DIR" instancer_streaming.tscn

echo
echo ">> [10/21] instancer library (items, mesh levels, removals, edits)..."
run_godot_check "instancer library" \
	"$GODOT" --headless --path "$SCRIPT_DIR" instancer_library.tscn

echo
echo
echo ">> [11/21] instancer collision (collider bodies, distance limit, up_mode, fading)..."
run_godot_check "instancer collision" \
	"$GODOT" --headless --path "$SCRIPT_DIR" instancer_collision.tscn

echo ">> [12/21] mesher API (base paddings, transvoxel, cubes, blocky, palette)..."
run_godot_check "mesher api" \
	"$GODOT" --headless --path "$SCRIPT_DIR" mesher_api.tscn

echo
echo ">> [13/21] modifiers (sphere and mesh shapes changing a LOD terrain)..."
run_godot_check "modifiers" \
	"$GODOT" --headless --path "$SCRIPT_DIR" modifiers.tscn

echo ">> [14/21] LOD terrain API (region extent, look, collision by level, debug draw, scene dump)..."
run_godot_check "lod terrain api" \
	"$GODOT" --headless --path "$SCRIPT_DIR" lod_terrain_api.tscn

echo
echo ">> [15/21] blocky parity (cube tiles, library, model round trip, raycasts, materials, box mover)..."
run_godot_check "blocky parity" \
	"$GODOT" --headless --path "$SCRIPT_DIR" blocky_parity.tscn

echo
echo ">> [16/21] type library (attributes, ids, lookups, rotations, save and load, terrain)..."
run_godot_check "type library" \
	"$GODOT" --headless --path "$SCRIPT_DIR" type_library.tscn

echo
# A build without the feature `script-callbacks` has no script classes, and
# that check cannot even parse: the driver skips it there.
expected_classes=absent
if [[ -n "${SCRIPT_CALLBACKS:-}" ]]; then
	expected_classes=present
fi
run_godot_check "script class registration" \
	"$GODOT" --headless --path "$SCRIPT_DIR" --script has_script_classes.gd -- "$expected_classes"
if [[ "$expected_classes" == present ]]; then
	echo ">> [17/21] script classes (a generator and a stream written in GDScript, called on the paging threads)..."
	run_godot_check "script classes" \
		"$GODOT" --headless --path "$SCRIPT_DIR" script_classes.tscn
else
	echo ">> [17/21] script classes: skipped, this library was built without the script-callbacks feature"
	SKIPPED=$((SKIPPED + 1))
fi

echo
echo ">> [18/21] replication (edited blocks of a terrain reach another as byte frames)..."
run_godot_check "replication" \
	"$GODOT" --headless --path "$SCRIPT_DIR" replication.tscn

echo ">> [19/21] persistence (every stored property of every class survives a save and a load)..."
run_godot_check "persistence" \
	"$GODOT" --headless --path "$SCRIPT_DIR" persistence.tscn

echo
echo ">> [20/21] re-entrancy (handlers and script overrides of a terrain read it while it updates)..."
run_godot_check "re-entrancy" \
	"$GODOT" --headless --path "$SCRIPT_DIR" reentrancy.tscn

echo
# R9: a node leaves its tree with a failed shutdown. The terrain's stream is
# a region files stream over a directory the write bit is taken off, and the
# flush of the exit cannot make its file. `run_godot_check` refuses the
# `shutdown failed` line of every other check's log; this one check asks for
# it, for the scene makes the line on purpose, and holds the rest: nothing is
# written, the core that the failure keeps refuses the update of the node
# put back, and the flush the directory takes again writes what the failed
# one held. A read-only mode bit refuses a root process nothing, so under
# root the check says so and skips instead of passing vacuously.
if [[ "$(id -u)" -eq 0 ]]; then
	echo ">> [21/21] shutdown failure: skipped, a read-only mode bit refuses a root process nothing"
	SKIPPED=$((SKIPPED + 1))
else
	R9_DIR="$(mktemp -d /tmp/voxel-r9-save.XXXXXX)"
	chmod 555 "$R9_DIR"
	echo ">> [21/21] shutdown failure (a terrain leaves its tree with a flush that cannot write)..."
	export VOXEL_R9_SAVE_DIR="$R9_DIR"
	run_godot_check "shutdown failure" --expect-shutdown-failed \
		--require 'core rejected the viewer update: terrain shutdown persistence retry is pending' \
		"$GODOT" --headless --path "$SCRIPT_DIR" shutdown_failure.tscn
	unset VOXEL_R9_SAVE_DIR
fi

if [[ -n "$RENDER" ]]; then
	echo ">> Forward+ LOD framebuffers (requires a display and Vulkan)..."
	run_godot_check "LOD rendering" \
		"$GODOT" --path "$SCRIPT_DIR" --audio-driver Dummy --max-fps 60 \
		--rendering-method forward_plus --rendering-driver vulkan --resolution 320x240 lod_render.tscn
fi

echo
if (( SKIPPED > 0 )); then
	echo ">> smoke tests complete, $SKIPPED skipped (said above)"
else
	echo ">> all smoke tests complete"
fi
