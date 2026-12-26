# Rivenfjord

**Eigenständige Voxel-Engine in Rust mit Godot-Integration**

[English](README.md) · [Русский](README.ru.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

Übersetzt aus [README.md](README.md) vom 20.12.2026 (`1d442df`). Neues steht zuerst in der englischen Fassung.

[Dokumentation](doc/source/index.md) · [Spielbare Demo](doc/source/demo.md) · [Klassenreferenz](doc/source/api/class_reference.md) · [Roadmap](ROADMAP.md) · [Mitwirken](CONTRIBUTING.md) · [MIT-Lizenz](LICENSE.md)

![Shattered Coast, eine steinerne Festung oberhalb des bewaldeten Fjords in Godot](doc/source/images/shattered/panorama.webp)

Rivenfjord lädt veränderbare Welten dynamisch nach, erzeugt Gelände und
Meshes und zerlegt zerstörbare Objekte in Fragmente. Binde `voxel-core`
direkt in eine Rust-Anwendung ein oder nutze `voxel-gdext` in **Godot 4.7+**
für Szenen, Rendering und Starrkörperphysik.

## Ohne Godot starten

Für das [Serverbeispiel](rust/voxel-core/examples/headless_server.rs)
brauchst du Rust und einen nativen Linker. Führe die Befehle im
Stammverzeichnis des Repositorys aus und verwende für die Testwelt
ein neues Verzeichnis.

```sh
cd rust
cargo run --locked --release -p voxel-core --example headless_server -- ./target/example-world
```

Das Beispiel verändert das Gelände, sendet Blockdaten an zwei simulierte
Clients, speichert die Welt und lädt sie erneut. Bei Erfolg erscheint
`SERVER OK`. Die [Anleitung für den eigenständigen Betrieb](rust/docs/HEADLESS.md)
zeigt, wie du die Bibliothek einbindest und über verschiedene Builds
hinweg dasselbe Gelände erzeugst.

## Ein Spaziergang durch den Fjord

Installiere unter Linux x86-64 [rustup](https://rustup.rs/), einen nativen
Linker und Godot 4.7+ mit Vulkan. Füge `godot` deinem PATH hinzu oder setze
`GODOT` auf die ausführbare Datei des Editors. Cargo baut die Bibliothek im
Release-Modus und verwendet sie bei späteren Starts erneut.

```sh
git clone https://github.com/sandsaber/Rivenfjord.git
cd Rivenfjord
bash rust/demo/start.sh
```

Die 16 × 16 km große Welt wird je nach Qualitätsprofil in vier oder fünf
Detailstufen dynamisch nachgeladen. Drücke **2** für den Bootssteg, **3**
für die Höhle oder **4** für den Gipfel. Öffne mit **Esc** oder **F1** den
Feldführer, um die Steuerung einzusehen und eine Sprache zu wählen.
Die Demo startet auf Englisch und merkt sich deine Wahl zwischen Englisch,
Russisch, Französisch, Deutsch, Japanisch und vereinfachtem Chinesisch.

### Shattered Coast

Drücke **8**, ziele zwischen zwei Bogenfenster und **klicke mit der
mittleren Maustaste**. Teile der Mauer brechen mitsamt ihrem Mauerwerk
und Zierrat heraus. Ändere den Radius mit dem Mausrad. Klicke mit der
linken Maustaste, um eine saubere Öffnung auszuschneiden, oder drücke
**5**, um zum Aussichtspunkt über der Festung zurückzufliegen.

![Fünf Felsbrocken treffen die Nordmauer, die Türme und das herabstürzende Dach in Shattered Coast](doc/source/images/shattered/collapse.webp)

Vier direkte Einschläge verwandeln 33.833 Abtastwerte festen Materials in bewegliche
Trümmer. Der fünfte Stein trifft ein losgelöstes Dach. Teile des Turms
können beim Herabstürzen das Tor und die Brücke beschädigen.
[Starte das Beispiel](doc/source/shattered-coast.md#record-the-rockfall),
um zu sehen, wo die Bruchstücke in deiner Simulation landen.

| Glatter Ausschnitt | Blockförmiger Ausschnitt |
| --- | --- |
| ![Eine runde Öffnung zwischen den Bogenfenstern](doc/source/images/shattered/smooth.webp) | ![Eine abgestufte Öffnung in derselben Steinmauer](doc/source/images/shattered/cubes.webp) |

Mit **V** wechselst du den Mesh-Generator, mit **B** den Pinsel, mit **C**
das Baumaterial und mit **R** stellst du die Struktur wieder her. Der
[Rundgang durch die Festung](doc/source/shattered-coast.md) beschreibt die
Steuerung, das Tragwerksmodell und das Speicherverhalten.

### Wie Hitze die Tragfähigkeit von Holz verändert

Drücke **7** und ziele auf die Zedernwand am Halleneingang. Befeuchte eine
Stelle mit **Y**. Erhitze mit **T** abwechselnd beide Stellen und warte nach
jedem Schritt, bis die Bearbeitung abgeschlossen ist. Trockenes Holz verkohlt beim
zweiten Hitzestoß, nasses beim dritten. Verkohltes Holz ist der siebte
Baustoff und trägt weniger Gewicht.

| Kleine Stellen mit anschließender Reparatur | Größere Stellen unter Last |
| --- | --- |
| ![Die trockene Stelle verkohlt zuerst, die Reparatur stellt beide Stellen wieder her](doc/source/images/shattered/timber-repair.webp) | ![Die geschwächte Wand gibt unter der Laterne nach](doc/source/images/shattered/timber-overload.webp) |

[Materialleitfaden](rust/docs/MATERIALS.md) · [Wie außermittige Lasten die Burgstützen brechen](doc/source/shattered-coast.md#leave-a-bearing-intact)

### Ein Einschlag, sechs Materialien

![Sechs Platten nach Einschlägen mit gleicher Energie, von Glas und Holz bis Beton und Metall](doc/source/images/shattered/materials.webp)

Jede Platte erhält dieselben 40 kJ Aufprallenergie in Normalenrichtung.
Das [Materialprofil](doc/source/fracture.md#use-energy-and-material-strength)
bestimmt Schwellenwert, Radius und Tiefe. In der Festung kann ein
beschädigter Pfeiler weiterhin mit der Konstruktion verbunden, aber zu
schmal sein, um die Brücke zu tragen. Repariere ihn, bevor er nachgibt.

Wenn du dies mit einem eigenen geschlossenen Mesh ausprobieren möchtest,
sieh dir das [Einschlagbeispiel](doc/source/fracture.md#knock-material-loose) an.
Das Add-on kann das ursprüngliche Modell bis zur ersten Bearbeitung
beibehalten, UV-Koordinaten und Materialien auf seine Voxel-Oberfläche
übertragen und an der Schnittfläche eine andere Oberflächenbeschaffenheit
verwenden.

![Godot-Aufnahme einer Blender-Platte mit glatten und blockförmigen Ausschnitten, Reparaturen und einem mit Jolt simulierten Einsturz](doc/source/images/shattered/import-collapse.webp)

Die [Blender-Platte](rust/voxel-gdext/tests/fixtures/panel.glb) oben verwendet
ein Modell und zwei Materialien. Links bleibt das Original erhalten.
Die mittlere und die rechte Kopie erhalten dieselben Ausschnitte. Sobald
die letzte Stütze verschwindet, simuliert Jolt beide herabfallenden Teile.

Die [Demo](rust/demo/README.md#run-on-linux) verwendet standardmäßig Jolt.
Für einen Vergleich mit Godot Physics führe in `rust/`
`python3 scripts/package-fjord.py --godot-physics` aus.
Der [Vergleich mit 64 Körpern](rust/docs/benchmarks/runtime/README.md#physical-debris-in-godot)
enthält die gemessenen Zeiten, die Anzahl der Kollisionsformen und die
Auswirkungen des Ruhezustands der Körper.

Der [Godot-4.8-Bericht](rust/docs/benchmarks/godot-4.8/README.md) unterscheidet
die Ergebnisse mit und ohne eine weitere Godot-Arbeitslast auf einer Radeon
8060S. Zwei Testläufe in 1080p konnten im reservierten Zeitfenster
abgeschlossen werden, bevor ein GPU-Reset den Einsturztest unterbrach.
Die Langzeitstabilität bleibt offen. Die
[früheren Messungen](rust/docs/benchmarks/README.md) decken auch 1440p und 4K ab.

Die [Tests zur Speicherung von Änderungen](rust/docs/benchmarks/runtime/README.md#local-edits-and-rollback)
zeigen, wie ein Objekt mit einer Million Abtastwerten unveränderte Daten
über mehrere Bearbeitungsstände hinweg gemeinsam nutzt. Die
[späteren CPU-Tests](rust/docs/benchmarks/runtime/README.md) untersuchen
eine schnellere Vorbereitung des ersten Einschlags, den Speicherbedarf
und unterbrochene Speichervorgänge.

### Glattes Voxel-Terrain

Fliege vom Bootssteg zur bewaldeten Insel. Die beiden Ansichten unten
zeigen dieselbe Küste vor und nach dem Graben eines Durchgangs auf
Wasserhöhe. Rivenfjord speichert vorzeichenbehaftete Abstände und baut mit
[Transvoxel](doc/source/meshers.md#voxelmeshertransvoxel)
eine durchgehende Oberfläche rund um die Öffnung auf.

| Unberührte Insel | Nach dem Graben des Bogens |
| --- | --- |
| ![Eine grasbewachsene Insel mit Kiefern ragt aus der Bucht](doc/source/images/island-before.webp) | ![Ein gewölbter Durchgang durch dieselbe Insel öffnet sich zum Wasser](doc/source/images/island-arch.webp) |

### Die ursprüngliche Hütte

![Eine Holzhütte auf einem mit Kiefern bewachsenen Höhenrücken oberhalb des Fjords](doc/source/images/ridge.webp)

Drücke **1**, um dich der Hütte zuzuwenden. Stelle mit dem Mausrad
einen Pinsel mit 1,20 m ein, klicke mit der linken Maustaste auf die Wand,
drücke **F**, um zu Fuß zu gehen, und springe über die Schwelle.
Klicke zum Wiederaufbau mit der rechten Maustaste auf eine erhaltene Kante.
Drücke **F5**, um zu speichern.

| Vor dem Ausschnitt | Nach dem Ausschnitt |
| --- | --- |
| ![Unversehrte Holzwand neben den Fenstern der Hütte](doc/source/images/wall.webp) | ![Eine Öffnung in der Holzwand gibt den Blick ins Innere der Hütte frei](doc/source/images/breach.webp) |

Die Hütte verwendet sechs Zellen pro Meter. Ihre Giebel liegen zunächst
als Dreiecksmeshes vor, die die Demo beim Start voxelisiert. Das
Desktop-Add-on liefert dieselbe [Komponente für zerstörbare Objekte](doc/source/destructible.md)
für deine eigenen statischen Modelle, auch für Meshes mit mehreren
Materialoberflächen.

### Zwei Arten der Mesh-Erzeugung für dasselbe Modell

Jede Bildfolge beginnt mit einem Godot-Zylinder und zeigt anschließend
die Voxel-Oberfläche vor und nach einem Ausschnitt. Die Hüttenkomponente
verwendet farbige Würfel. Für die glatte Variante haben wir den Zylinder
in ein vorzeichenbehaftetes Abstandsfeld (SDF) umgerechnet und
[das Mesh mit Transvoxel erzeugt](doc/source/meshers.md#smooth-mesh-edits).

| Farbige Würfel | Glatte Voxel |
| --- | --- |
| ![Ausgangszylinder, Würfelmesh und abgestufte Öffnung](doc/source/images/mesh-conversion.webp) | ![Ausgangszylinder, glattes Voxel-Mesh und runde Öffnung](doc/source/images/smooth-conversion.webp) |

[Rundgang durch die Demo](doc/source/demo.md) · [Speicherformat und Steuerung](rust/demo/README.md) · [GPU-Messungen und Einschränkungen](rust/docs/RIVENFJORD.md)

## Rivenfjord in einem Godot-Projekt verwenden

Installiere Python 3, Rust und Godot und führe dann aus dem Stammverzeichnis
des Repositorys das Skript für das Desktop-Paket aus. Es kompiliert für
das Hostsystem und testet die ZIP-Datei in einem neuen Projekt.

```sh
cd rust
python3 scripts/package-desktop.py
```

Entpacke die ZIP-Datei aus `rust/target/packages/` neben `project.godot`.
Öffne den Editor und [erstelle dein erstes Terrain](doc/source/terrain_setup.md).
Die [Installationsanleitung](doc/source/setup/loading_in_godot.md) beschreibt
die Überprüfung des Ladevorgangs. Die [Integrationsanleitung](rust/docs/INTEGRATION.md)
behandelt Builds für Mobilgeräte, Bibliothekspfade und die optionalen
Features `script-callbacks` und `zstd`.

## Ein Blick ins Innere der Engine

| System | Funktion |
| --- | --- |
| [Terrain](doc/source/terrain_setup.md) | Lade eine Welt mit fester Auflösung blockweise mit `VoxelTerrain` oder lade sie mit `VoxelLodTerrain` dynamisch in mehreren Auflösungen. |
| [Generierung](doc/source/generators.md) | Kombiniere Rauschfunktionen, Bilder und Graph-Knoten oder verwende den Fjord-Generator mit einem Seed. |
| [Mesh-Erzeugung](doc/source/meshers.md) | Erzeuge aus vorzeichenbehafteten Abständen glatte Transvoxel-Oberflächen oder baue farbige Würfel und Blockmodelle. |
| [Bruchsimulation](doc/source/fracture.md) | Voxelisiere importierte Modelle, bearbeite lokale Bereiche und simuliere den Verlust der strukturellen Abstützung. |
| [Bearbeitung](doc/source/editing.md) | Forme Terrain, verwende Meshes als Stempel und aktualisiere die [Kollisionen](doc/source/physics_collision.md). |
| [Persistenz](doc/source/streams.md) | Speichere geänderte Blöcke im Arbeitsspeicher oder in Regionsdateien. Übertrage geänderte Blöcke über deine eigene [Multiplayer-Transportschicht](doc/source/multiplayer.md). |
| [Instanziierung](doc/source/instancing.md) | Verteile Meshes und Szenen, füge Kollisionskörper hinzu und lade Instanzebenen dynamisch nach. |

![Ein kleines Boot liegt am Steg fest, gegenüber dem Wald auf der anderen Seite des Wassers](doc/source/images/jetty.webp)

## Mit Rivenfjord entwickelte Spiele

Verwendest du Rivenfjord in deinem Spiel? Wir würden es gerne sehen!
[Stell uns dein Spiel vor](https://github.com/sandsaber/Rivenfjord/issues/new?template=share_game.yml).
Schick uns den Titel und einen öffentlichen Link, dann nehmen wir es hier
in unsere Liste auf. Auch Spiele in Entwicklung sind willkommen.

## Entwickeln und überprüfen

Der [Rust-Workspace](rust/) trennt das von der Spiel-Engine unabhängige
[`voxel-core`](rust/voxel-core/) von den [Godot-Bindings](rust/voxel-gdext/).
Starte Cargo im Verzeichnis `rust/`, um die festgelegte Toolchain zu verwenden.

```sh
cd rust
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks
```

Die Kompatibilität der Godot-API ist nur teilweise gegeben. Prüfe den
[aktuellen Funktionsumfang](doc/source/status.md) und das
[Manifest für die einzelnen Klassen](rust/voxel-gdext/api/port_status.json),
bevor du ein bestehendes Spiel migrierst. Wenn du eine Änderung vorschlagen
möchtest, lies [An Rivenfjord mitwirken](CONTRIBUTING.md). Der
[Entwicklungsleitfaden](doc/source/contributing.md) behandelt die Referenzdaten,
die Smoke-Test-Suite und die Erstellung der Dokumentation.

## Mitwirkende

Rivenfjord © 2026 [sandsaber](https://github.com/sandsaber) und
die Mitwirkenden an Rivenfjord. Veröffentlicht unter der [MIT-Lizenz](LICENSE.md).

### Ursprüngliches Projekt

Marc Gilleron ([Zylann](https://github.com/Zylann)) und weitere Mitwirkende
entwickelten [Voxel Tools for Godot](https://github.com/Zylann/godot_voxel),
das C++-Projekt, aus dem Rivenfjord hervorgegangen ist. Siehe die
[vollständige Liste der Mitwirkenden](CREDITS.md).
