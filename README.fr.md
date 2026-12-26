# Rivenfjord

**Moteur de voxels autonome en Rust avec intégration à Godot**

[English](README.md) · [Русский](README.ru.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

Traduit de [README.md](README.md) du 20/12/2026 (`1d442df`). Les nouveautés paraissent d’abord dans la version anglaise.

[Documentation](doc/source/index.md) · [Démo jouable](doc/source/demo.md) · [Référence des classes](doc/source/api/class_reference.md) · [Feuille de route](ROADMAP.md) · [Contribuer](CONTRIBUTING.md) · [Licence MIT](LICENSE.md)

![Shattered Coast, une forteresse de pierre surplombant un fjord boisé dans Godot](doc/source/images/shattered/panorama.webp)

Rivenfjord charge progressivement des mondes modifiables, génère le terrain,
construit les maillages et fragmente les objets destructibles. Intégrez
`voxel-core` dans une application Rust ou utilisez `voxel-gdext` avec
**Godot 4.7+** pour les scènes, le rendu et la physique des corps rigides.

## Exécuter le moteur sans Godot

Pour lancer [l’exemple de serveur](rust/voxel-core/examples/headless_server.rs),
installez Rust et un éditeur de liens natif. Exécutez ces commandes à la racine
du dépôt et choisissez un nouveau dossier pour le monde de test.

```sh
cd rust
cargo run --locked --release -p voxel-core --example headless_server -- ./target/example-world
```

L’exemple modifie le terrain, transmet des instantanés de blocs à deux clients
simulés, sauvegarde le monde et le recharge. En cas de succès, il affiche
`SERVER OK`. Le [guide d’utilisation autonome](rust/docs/HEADLESS.md)
explique comment intégrer la bibliothèque et générer un terrain identique
d’une compilation à l’autre.

## Promenez-vous dans le fjord

Sous Linux x86-64, installez [rustup](https://rustup.rs/), un éditeur de liens
natif et Godot 4.7+ avec Vulkan. Ajoutez `godot` à votre PATH ou faites pointer
`GODOT` vers l'exécutable de l'éditeur. Cargo compile la bibliothèque en mode
release et la réutilise lors des lancements suivants.

```sh
git clone https://github.com/sandsaber/Rivenfjord.git
cd Rivenfjord
bash rust/demo/start.sh
```

Le monde de 16 × 16 km se charge progressivement sur quatre ou cinq niveaux
de détail selon le profil de qualité. Appuyez sur **2** pour rejoindre
l'embarcadère, sur **3** pour la grotte ou sur **4** pour le sommet.
Ouvrez le guide de terrain avec **Esc** ou **F1** pour consulter les
commandes et choisir une langue. La démo démarre en anglais et mémorise
votre choix parmi l'anglais, le russe, le français, l'allemand, le japonais
et le chinois simplifié.

### Shattered Coast

Appuyez sur **8**, visez entre deux fenêtres en arc et **cliquez avec le
bouton du milieu**. Des fragments se détachent du mur en emportant leur
appareillage de pierre et leurs ornements. Utilisez la molette pour
modifier le rayon. Cliquez avec le bouton gauche pour découper une
ouverture nette, ou appuyez sur **5** pour revenir en vol au point de vue
sur la forteresse.

![Cinq rochers frappent le mur nord, les tours et le toit en train de s'effondrer dans Shattered Coast](doc/source/images/shattered/collapse.webp)

Quatre impacts directs transforment 33 833 échantillons de matière solide en débris
mobiles. La cinquième pierre heurte un toit détaché. Des fragments de
la tour peuvent endommager le portail et le pont dans leur chute.
[Lancez l'exemple](doc/source/shattered-coast.md#record-the-rockfall)
pour voir où retombent les morceaux dans votre simulation.

| Découpe lisse | Découpe cubique |
| --- | --- |
| ![Une ouverture ronde entre les fenêtres en arc](doc/source/images/shattered/smooth.webp) | ![Une ouverture en escalier dans le même mur de pierre](doc/source/images/shattered/cubes.webp) |

Utilisez **V** pour changer de générateur de maillage, **B** pour changer
de brosse, **C** pour changer de matériau de construction et **R** pour
restaurer. Le [guide de la forteresse](doc/source/shattered-coast.md)
décrit les commandes, le modèle de support structurel et le fonctionnement
des sauvegardes.

### Que devient le bois quand il chauffe ?

Appuyez sur **7** et visez le mur en cèdre à l’entrée de la halle. Mouillez
une zone avec **Y**. Chauffez les deux zones à tour de rôle avec **T** en
attendant la fin de chaque action. Le bois sec se carbonise au deuxième
passage, le bois mouillé au troisième. Le bois carbonisé, septième matériau
de construction, supporte une charge plus faible.

| Petites zones, puis réparation | Zones plus larges sous charge |
| --- | --- |
| ![La zone sèche se carbonise en premier, puis la réparation restaure le cèdre](doc/source/images/shattered/timber-repair.webp) | ![Le mur affaibli cède sous la lanterne](doc/source/images/shattered/timber-overload.webp) |

[Guide des matériaux](rust/docs/MATERIALS.md) · [Rupture des appuis sous une charge excentrée](doc/source/shattered-coast.md#leave-a-bearing-intact)

### Un impact, six matériaux

![Six panneaux après des impacts de même énergie, du verre et du bois au béton et au métal](doc/source/images/shattered/materials.webp)

Chaque panneau reçoit la même énergie d'impact normale de 40 kJ.
Le [profil du matériau](doc/source/fracture.md#use-energy-and-material-strength)
détermine le seuil, le rayon et la profondeur. Dans la forteresse,
un pilier endommagé peut rester relié à la structure tout en étant devenu
trop étroit pour soutenir le pont. Réparez-le avant qu'il ne cède.

Pour essayer cette technique sur votre propre maillage fermé, consultez
l'[exemple d'impact](doc/source/fracture.md#knock-material-loose).
L'extension peut conserver le modèle original jusqu'à la première
modification, transférer ses coordonnées UV et ses matériaux à sa surface
voxel et appliquer une finition différente à l'intérieur de la découpe.

![Enregistrement dans Godot d'un panneau Blender avec des découpes lisses et cubiques, des réparations et un effondrement simulé par Jolt](doc/source/images/shattered/import-collapse.webp)

Le [panneau Blender](rust/voxel-gdext/tests/fixtures/panel.glb) ci-dessus
utilise un modèle et deux matériaux. L'original reste à gauche.
Les copies au milieu et à droite subissent les mêmes découpes. Lorsque
le dernier support disparaît, Jolt simule la chute des deux morceaux.

La [démo](rust/demo/README.md#run-on-linux) utilise Jolt par défaut.
Pour la comparer à Godot Physics, exécutez
`python3 scripts/package-fjord.py --godot-physics` depuis `rust/`.
Consultez la [comparaison avec 64 corps](rust/docs/benchmarks/runtime/README.md#physical-debris-in-godot)
pour connaître les temps de calcul, le nombre de formes de collision et
l'effet de la mise en veille des corps.

Le [rapport Godot 4.8](rust/docs/benchmarks/godot-4.8/README.md)
distingue les résultats avec et sans une autre charge de travail Godot
sur une Radeon 8060S. Deux essais en 1080p ont abouti dans le créneau
réservé avant qu'une réinitialisation du GPU n'interrompe le test
d'effondrement. La stabilité à long terme reste à évaluer.
Les [mesures précédentes](rust/docs/benchmarks/README.md) couvrent
également le 1440p et la 4K.

Les [tests de stockage des modifications](rust/docs/benchmarks/runtime/README.md#local-edits-and-rollback)
montrent comment un objet d'un million d'échantillons partage ses données
inchangées entre les modifications.
Les [tests CPU ultérieurs](rust/docs/benchmarks/runtime/README.md) portent
sur l'accélération de la préparation du premier impact, l'utilisation de
la mémoire et les sauvegardes interrompues.

### Terrain voxel lisse

Envolez-vous depuis l'embarcadère vers l'île boisée. Les deux vues
ci-dessous montrent le même rivage avant et après le creusement
d'un passage au niveau de l'eau. Rivenfjord stocke des distances signées
et utilise [Transvoxel](doc/source/meshers.md#voxelmeshertransvoxel)
pour construire une surface continue autour de l'ouverture.

| Île intacte | Après le creusement de l'arche |
| --- | --- |
| ![Une île herbeuse couverte de pins émerge de la baie](doc/source/images/island-before.webp) | ![Un passage voûté traverse la même île au niveau de l'eau](doc/source/images/island-arch.webp) |

### La cabane d'origine

![Une cabane en bois sur une crête couverte de pins qui surplombe le fjord](doc/source/images/ridge.webp)

Appuyez sur **1** pour vous placer face à la cabane. Réglez la brosse à
1,20 m avec la molette, cliquez avec le bouton gauche sur le mur, appuyez
sur **F** pour vous déplacer à pied et sautez par-dessus le seuil. Cliquez
avec le bouton droit sur un bord intact pour reconstruire. Appuyez sur
**F5** pour sauvegarder.

| Avant la découpe | Après la découpe |
| --- | --- |
| ![Mur de bois intact à côté des fenêtres de la cabane](doc/source/images/wall.webp) | ![Une ouverture dans le mur de bois dévoile l'intérieur de la cabane](doc/source/images/breach.webp) |

La cabane utilise six cellules par mètre. Ses pignons sont initialement
des maillages triangulaires que la démo voxelise au démarrage. L'extension
de bureau fournit le même [composant d'objet destructible](doc/source/destructible.md)
pour vos propres modèles statiques, y compris les maillages répartis sur
plusieurs surfaces de matériaux différents.

### Deux façons de générer le maillage d'un même modèle

Chaque séquence part d'un cylindre Godot, puis montre la surface voxel
avant et après une découpe. Le composant de la cabane utilise des cubes
colorés. Pour la version lisse, nous avons précalculé un champ de distances
signées (SDF) à partir du cylindre et [généré son maillage avec Transvoxel](doc/source/meshers.md#smooth-mesh-edits).

| Cubes colorés | Voxels lisses |
| --- | --- |
| ![Cylindre source, maillage cubique et ouverture en escalier](doc/source/images/mesh-conversion.webp) | ![Cylindre source, maillage voxel lisse et ouverture ronde](doc/source/images/smooth-conversion.webp) |

[Guide de la démo](doc/source/demo.md) · [Format de sauvegarde et commandes](rust/demo/README.md) · [Mesures GPU et limites](rust/docs/RIVENFJORD.md)

## Utiliser Rivenfjord dans un projet Godot

Depuis la racine du dépôt, lancez le script de création du paquet
pour ordinateur de bureau après avoir installé Python 3, Rust et Godot.
Il compile pour le système hôte et teste le ZIP dans un projet vierge.

```sh
cd rust
python3 scripts/package-desktop.py
```

Extrayez le ZIP qui se trouve dans `rust/target/packages/` à côté du fichier
`project.godot`. Ouvrez l'éditeur et [créez votre premier terrain](doc/source/terrain_setup.md).
Consultez le [guide d'installation](doc/source/setup/loading_in_godot.md)
pour vérifier le chargement, et le [guide d'intégration](rust/docs/INTEGRATION.md)
pour les compilations mobiles, les chemins des bibliothèques et les
fonctionnalités facultatives `script-callbacks` et `zstd`.

## À l'intérieur du moteur

| Système | Fonctionnement |
| --- | --- |
| [Terrain](doc/source/terrain_setup.md) | Chargez un monde par blocs à résolution fixe avec `VoxelTerrain` ou chargez-le progressivement à plusieurs résolutions avec `VoxelLodTerrain`. |
| [Génération](doc/source/generators.md) | Combinez des bruits, des images et des nœuds de graphe, ou utilisez le générateur du fjord paramétré par une graine. |
| [Maillage](doc/source/meshers.md) | Transformez des distances signées en surfaces lisses avec Transvoxel ou générez des cubes colorés et des modèles de blocs. |
| [Fracture](doc/source/fracture.md) | Voxelisez des modèles importés, modifiez des régions locales et simulez la perte de support structurel. |
| [Édition](doc/source/editing.md) | Sculptez le terrain, appliquez des empreintes de maillages et mettez à jour les [collisions](doc/source/physics_collision.md). |
| [Persistance](doc/source/streams.md) | Stockez les blocs modifiés en mémoire ou dans des fichiers de régions. Envoyez les blocs modifiés via votre propre [transport réseau multijoueur](doc/source/multiplayer.md). |
| [Instanciation](doc/source/instancing.md) | Dispersez des maillages et des scènes, attachez-leur des formes de collision et chargez progressivement des couches d'instances. |

![Un petit bateau amarré à l'embarcadère, face à la forêt de l'autre côté de l'eau](doc/source/images/jetty.webp)

## Jeux réalisés avec Rivenfjord

Vous utilisez Rivenfjord dans votre jeu ? Nous serions ravis de le découvrir !
[Partagez votre jeu](https://github.com/sandsaber/Rivenfjord/issues/new?template=share_game.yml)
avec nous. Envoyez-nous son titre et un lien public, et nous l'ajouterons
à cette liste. Les jeux en cours de développement sont également les bienvenus.

## Développer et vérifier

L'[espace de travail Rust](rust/) sépare le module
[`voxel-core`](rust/voxel-core/), indépendant du moteur de jeu, des
[liaisons Godot](rust/voxel-gdext/).
Lancez Cargo depuis `rust/` pour utiliser la version de la chaîne
d'outils qui y est fixée.

```sh
cd rust
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks
```

La compatibilité de l'API Godot est partielle. Vérifiez la
[couverture actuelle](doc/source/status.md) et le
[manifeste détaillé par classe](rust/voxel-gdext/api/port_status.json)
avant de migrer un jeu existant. Pour proposer une modification, consultez
[Contribuer à Rivenfjord](CONTRIBUTING.md). Le
[guide de développement](doc/source/contributing.md) décrit les données de
référence, la suite de tests de bon fonctionnement et la génération de la
documentation.

## Crédits

Rivenfjord © 2026 [sandsaber](https://github.com/sandsaber) et les
contributeurs à Rivenfjord. Publié sous [licence MIT](LICENSE.md).

### Projet original

Marc Gilleron ([Zylann](https://github.com/Zylann)) et les contributeurs
ont développé [Voxel Tools for Godot](https://github.com/Zylann/godot_voxel),
le projet C++ dont est issu Rivenfjord. Consultez les
[crédits complets](CREDITS.md).
