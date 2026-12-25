# Rivenfjord credits

[**Rivenfjord**](https://github.com/sandsaber/Rivenfjord) is an independent
voxel terrain engine written in Rust. Its standalone library, Godot bindings, test
suites and playable fjord demo are maintained here. The
[Rivenfjord history](https://github.com/sandsaber/Rivenfjord/commits/master/)
starts with an import of the [original source tree](https://github.com/Zylann/godot_voxel/tree/889202e670db593d22b5f4a49cf8c69ba46bda8e).
The [upstream history](https://github.com/Zylann/godot_voxel/commits/889202e670db593d22b5f4a49cf8c69ba46bda8e/)
records the work of the original authors. Earlier Rivenfjord reviews remain in the
[development archive](https://github.com/sandsaber/godot_voxel_rust/pulls?q=is%3Apr).

## Rivenfjord

Copyright © 2026 [sandsaber](https://github.com/sandsaber) and
Rivenfjord contributors. The [MIT license](LICENSE.md) covers the project's
original work on the Rust engine, Godot integration and demo.

## Original project by Marc Gilleron

Marc Gilleron ([Zylann](https://github.com/Zylann)) and contributors
developed [Voxel Tools for Godot](https://github.com/Zylann/godot_voxel).
Rivenfjord retains portions of that project's implementation in its Rust
ports of voxel storage, editing tools and mesh distance fields. The cube
lookup tables also follow the original source. See [LICENSE.md](LICENSE.md)
for Marc Gilleron's original copyright notice and the MIT terms.

Rivenfjord checks compatibility against
[revision 44ef4bf1](https://github.com/Zylann/godot_voxel/tree/44ef4bf1e9914fed7c02b5577c494ff11342d2d2).
The reference harnesses compile selected C++ sources to generate test data.
The runtime runs entirely in Rust with Godot bindings provided by
[godot-rust](https://github.com/godot-rust/gdext).

## Technology

- The [Godot Engine](https://godotengine.org/) team and contributors provide
  the editor, rendering, physics and GDExtension interface.
- Eric Lengyel developed the [Transvoxel algorithm](https://transvoxel.org/)
  for joining smooth voxel meshes at different resolutions.
- Jordan Peck and contributors developed
  [FastNoiseLite](https://github.com/Auburn/FastNoiseLite) and
  [FastNoise2](https://github.com/Auburn/FastNoise2). Rivenfjord carries a
  patched Rust FastNoiseLite crate and a scalar FastNoise2 implementation.

The desktop add-on and demo archives include this file, the MIT license
and dependency notices in `THIRD_PARTY.txt`.

## Demo fonts

The demo includes character subsets of [Noto Sans JP](https://github.com/google/fonts/tree/main/ofl/notosansjp)
and [Noto Sans SC](https://github.com/google/fonts/tree/main/ofl/notosanssc),
copyright 2014–2021 Adobe. Both subsets are distributed under the
[SIL Open Font License 1.1](rust/demo/i18n/OFL.txt).
