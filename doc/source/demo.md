# Explore the fjord

![Aerial view of the island, channels and wooded slopes from the summit](images/summit.webp)

The demo is a playable Godot project with a fixed seed of `731`. Take a
short trip across the bay to see what the terrain engine handles and
where the game adds its own logic. Press **5** for the [Shattered Coast
fortress](shattered-coast.md) or **8** to try an editable stone wall.
Middle-click the stone to knock pieces loose. Scroll to change the radius.
Press **7** for the [dry and wet timber comparison](shattered-coast.md#heat-a-timber-wall).
Use **T** for heat and **Y** for water on fixed wooden panels.

Press **P** for the timber yard. Middle-click a crate, then middle-click
a loose fragment. Aim at the posts with a 1.3 m brush. Ignite both with
**G** and put one out with **Y**. Cut the last support with the left
button.

Walk through the open cabin door or visit the [five furnished towers](shattered-coast.md).
To keep a previous
world and try the new rooms, run `bash rust/demo/start.sh -- --interiors`
from the repository root. This save persists across launches.

For mining, cave-ins and flooding, [choose a mine scene](mine.md).
Each uses a separate launch command and leaves the coast save alone.

[Browse all demos](demos/index.md) · [Compare materials](demos/materials.md)

## Language

The demo opens in English on first launch. Press **Esc** or **F1** to
choose English, Russian, French, German, Japanese or Simplified Chinese.
The interface changes immediately and remembers your selection on restart.

## Launch on macOS

Install [Rust, the Xcode Command Line Tools and Godot 4.7+](setup/building.md).
Run the launcher from the repository root. It builds and installs the
native library before starting the game.

```sh
export GODOT=/Applications/Godot.app/Contents/MacOS/Godot
bash rust/demo/start.sh
```

If you built a native demo ZIP, extract it, open Terminal in
the extracted `Rivenfjord/` folder and run the launcher. Use the Godot
executable for the same architecture as the archive.

```sh
GODOT=/Applications/Godot.app/Contents/MacOS/Godot bash start.sh
```

To build the ZIP from source, put Godot on your PATH, install the
[Rust toolchain](setup/building.md) and run `python3 scripts/package-fjord.py`
from `rust/`. The script writes the verified project and its SHA-256 file
to `target/packages/`. The archive contains the native extension and game
files. Supply your own Godot executable.

## Launch on Linux

Use a Vulkan-capable Linux x86-64 machine, Godot 4.7+ and a Rust toolchain
installed through rustup. The [build guide](setup/building.md) lists the
compiler prerequisites. The source launcher asks Cargo to keep the native library up to date.

```sh
git clone https://github.com/sandsaber/Rivenfjord.git
cd Rivenfjord
bash rust/demo/start.sh
```

If you have the extracted Linux demo ZIP, run `bash start.sh` inside
`Rivenfjord/`. It already contains the library. Set `GODOT` to the editor
path if `godot` is missing from your PATH.

The project and standard archive use Jolt Physics. From the Rust workspace,
`python3 scripts/package-fjord.py --godot-physics` builds the comparison
archive ending in `-godot-physics.zip`. Both archives use the same save path.
Extract them into separate directories and run one at a time.

## From the ridge to the water

The demo opens as a flight past the cabin, the harbour, the castle, the old
town and the grotto. Press **Enter** to take over. You start on foot beside
the cabin, with the camera behind the figure. **X** switches to their eyes.
Press **Enter** again to return to the flight.

Use the mouse to look around and **W A S D** to move. Hold **Shift** to
speed up. In flight, **E** rises and **Q** descends. **F** toggles walking
and flight. Press **Space** to jump on foot. **0** returns to the ridge.

Press **2** to visit the jetty. Fly over the boat, then press **4** for
the summit. **F3** displays frame rate, block counts and video memory.
Watch the counts change as terrain pages around the camera. **H** hides
the interface.

![The jetty and moored boat under the mountains](images/jetty.webp)

The terrain spans 16,384 metres along each horizontal axis. A
[procedural generator](generators.md#voxelgeneratorfjord) supplies the
landscape. A `VoxelViewer` follows the camera, with a view distance of 192
and five levels of terrain detail. The water is animated and supports
swimming. The jetty, boat and crystals are scenery.

## Carve a passage through the island

![The island and cabin below the mountain pass](images/high-pass.webp)

Press **2** for the jetty. Fly towards the small wooded island and descend
to the waterline. Use the wheel to select a large brush. Left-click the
bank, then aim deeper into the hollow as each section opens up.

<div class="rf-compare" markdown="1">

| Before | After |
| --- | --- |
| ![Grassy bank above the waterline](images/island-before.webp) | ![A water-level arch through the bank](images/island-arch.webp) |

</div>

For this comparison we kept the camera fixed and scripted ten overlapping
spherical cuts in the terrain SDF. Each cut had a radius of 3.6 metres.
The water plane was already there. Removing rock exposed the water
inside the new passage.

![Looking from inside the carved arch towards the cabin across the bay](images/arch-view.webp)

## Open a wall

1. Press **1** and aim at the timber beside the window. Roll the mouse
   wheel until the brush reads **1.20 m**.
2. Left-click once. The opening exposes the room. Press **F** to walk
   and jump over the sill if needed.
3. Press **F5**, wait for the save and reopen the project. The hole
   should remain. Step back and right-click an edge to add timber.

| Intact wall | After one brush stroke |
| --- | --- |
| ![Cabin exterior with a solid wall](images/wall.webp) | ![A player-sized opening into the room](images/breach.webp) |

The [cabin](https://github.com/sandsaber/Rivenfjord/blob/master/rust/demo/cabin/cabin.gd)
has its own colour buffer at six cells per metre. A [palette brush](editing.md#cut-and-repair-a-coloured-object)
reports the cells changed by a stroke. A cut rebuilds affected
24³ sections and their shared boundary faces, including collision.
The [mesh stamp](https://github.com/sandsaber/Rivenfjord/blob/master/rust/demo/addons/rivenfjord/mesh_stamp.gd)
bakes a signed distance field from each gable mesh as the scene loads.

The [reusable component](destructible.md) accepts a closed solid across one
or more consistently wound triangle surfaces, with at most
85 cells on its longest axis. Thin details can disappear. The cabin
supplies a material palette. Animated meshes, automatic texture transfer,
debris and structural collapse are outside this example.

## Dig into the hillside

![A continuous rocky ceiling curves over the entrance to the crystal cave](images/cave-mouth.webp)

Press **3** to enter the cave and **L** to toggle the lamp. Follow the
crystals towards daylight. Use the same buttons on rock to remove or add
ground. If a brush reaches unloaded blocks, approach the surface and try
again. The [terrain tool](editing.md) edits the signed distance field.
Small disconnected islands settle one grid step at a time when the
whole search window and a landing beneath the island are loaded. The
demo clears vegetation around the brush. Left-click a tree or boulder
directly to remove it. Felled trunks fall briefly. The clearing persists.

![Blue crystals beside the cave passage leading to a skylight](images/light.webp)

## Saves and repeatable checks

The game saves two seconds after the last edit, on **F5** and on normal
exit. Open the field guide with **Esc** or **F1**. On Linux the default
save folder is `~/.local/share/godot/app_userdata/Rivenfjord/fjord-v1/`.
Close the game before backing up the whole folder.

[Region files](streams.md) store terrain changes. Two alternating JSON
files store the camera, cabin edits, removed vegetation, sound setting and
[fortress changes](shattered-coast.md#leave-and-return), including yard edits and active fires.
The game chooses the newest valid metadata file. This fallback covers
metadata only. Region writes have their own lifetime.

On Linux, test a save round trip in an isolated data directory. Run both commands
in the same subshell from the repository root.

```sh
(
  export XDG_DATA_HOME="$(mktemp -d)"
  bash rust/demo/start.sh --headless -- --verify-write &&
  bash rust/demo/start.sh --headless -- --verify-read
)
```

Each process should print `VERIFY PASS`. For capture, controls and stress
commands, see the [demo README](https://github.com/sandsaber/Rivenfjord/blob/master/rust/demo/README.md)
and the [Radeon 8060S report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/RIVENFJORD.md).
