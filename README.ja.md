# Rivenfjord

**単体でも Godot でも使える Rust 製ボクセルエンジン**

[English](README.md) · [Русский](README.ru.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

この翻訳は 2026-12-20 の [README.md](README.md)（`1d442df`）に基づきます。新しい内容は英語版に先に載ります。

[ドキュメント](doc/source/index.md) · [プレイ可能なデモ](doc/source/demo.md) · [クラスリファレンス](doc/source/api/class_reference.md) · [ロードマップ](ROADMAP.md) · [開発への参加](CONTRIBUTING.md) · [MIT ライセンス](LICENSE.md)

![Shattered Coast：Godot で描画された、森林に囲まれたフィヨルドを見下ろす石造りの要塞](doc/source/images/shattered/panorama.webp)

Rivenfjord は編集可能なワールドを逐次読み込み、地形やメッシュを生成し、破壊可能なオブジェクトを破片に分割します。
Rust アプリケーションに `voxel-core` を直接組み込めます。
**Godot 4.7+** でシーン、描画、剛体物理を扱う場合は `voxel-gdext` を使います。

## Godot を使わずに実行する

[サーバーのサンプル](rust/voxel-core/examples/headless_server.rs)には Rust とネイティブリンカーが必要です。
リポジトリのルートから次のコマンドを実行してください。テスト用ワールドには新しいディレクトリを指定します。

```sh
cd rust
cargo run --locked --release -p voxel-core --example headless_server -- ./target/example-world
```

サンプルは地形を編集し、ブロックのスナップショットを 2 つの模擬クライアントに送信した後、
ワールドを保存して再度読み込みます。成功すると `SERVER OK` と表示されます。
ライブラリの組み込み方と、異なるビルドで同じ地形を生成する方法は、
[単体利用ガイド](rust/docs/HEADLESS.md)を参照してください。

## フィヨルドを散策する

Linux x86-64 では、[rustup](https://rustup.rs/)、ネイティブリンカー、
Vulkan に対応した Godot 4.7+ をインストールしてください。
`godot` に PATH を通すか、環境変数 `GODOT` にエディターの実行ファイルを指定してください。
Cargo がリリース用ライブラリをビルドし、次回以降の起動で再利用します。

```sh
git clone https://github.com/sandsaber/Rivenfjord.git
cd Rivenfjord
bash rust/demo/start.sh
```

16 × 16 km のワールドを、画質プロファイルに応じて 4 段階または
5 段階の詳細度（LOD）でストリーミングします。**2** で桟橋、**3** で洞窟、
**4** で山頂へ移動します。**Esc** または **F1** でフィールドガイドを開き、
操作方法を確認したり言語を選んだりできます。デモの初期言語は英語です。
英語、ロシア語、フランス語、ドイツ語、日本語、簡体字中国語から選んだ言語が記憶されます。

### Shattered Coast（崩壊の海岸）

**8** を押し、2 つのアーチ窓の間を狙って **マウスの中ボタンでクリック**してください。
石組みや装飾ごと壁の一部が剥がれ落ちます。マウスホイールで半径を変更できます。
左クリックで壁にきれいな穴を開け、**5** で要塞の展望地点に飛んで戻ります。

![Shattered Coast で 5 つの岩が北側の壁や塔、落下中の屋根に衝突する様子](doc/source/images/shattered/collapse.webp)

4 回の直接衝突により、33,833 個の固体サンプルが動く破片に変わります。
5 つ目の岩は外れた屋根に衝突します。塔の破片は落下中に門や橋を損傷させることがあります。
[サンプルを実行](doc/source/shattered-coast.md#record-the-rockfall)して、
自分のシミュレーションで破片がどこに落ちるか確かめてみてください。

| 滑らかな切削 | 立方体による切削 |
| --- | --- |
| ![アーチ窓の間に開いた丸い穴](doc/source/images/shattered/smooth.webp) | ![同じ石壁に開いた階段状の穴](doc/source/images/shattered/cubes.webp) |

**V** でメッシャー、**B** でブラシ、**C** で建築素材を切り替え、
**R** で修復します。[要塞のプレイガイド](doc/source/shattered-coast.md)では、
操作方法、構造支持モデル、セーブの仕組みについて解説しています。

### 熱と水で変わる木材の強度

**7** キーで大広間へ移動し、入口のシダー材に照準を合わせます。**Y** キーで片方だけを濡らし、
**T** キーで左右を交互に加熱します。操作ごとに処理が終わるのを待ちます。乾いた木は 2 回目、
濡れた木は 3 回目で炭化します。7 番目の建材である炭化木材は、支えられる荷重が小さくなります。

| 狭い範囲を加熱して修復 | 広い範囲を加熱した壁に荷重がかかる様子 |
| --- | --- |
| ![乾いた側が先に炭化し、修復すると両側とも元の木材に戻る](doc/source/images/shattered/timber-repair.webp) | ![弱くなった壁がランタンの下で折れる](doc/source/images/shattered/timber-overload.webp) |

[素材ガイド](rust/docs/MATERIALS.md) · [偏った荷重で城の支柱が崩れる様子](doc/source/shattered-coast.md#leave-a-bearing-intact)

### 1 回の衝突、6 種類の素材

![ガラスや木材からコンクリート、金属まで、同じエネルギーで衝突させた 6 枚のパネル](doc/source/images/shattered/materials.webp)

各パネルに与える法線方向の衝突エネルギーは一律 40 kJ です。
[素材プロファイル](doc/source/fracture.md#use-energy-and-material-strength)で、
破壊のしきい値、半径、深さを設定します。要塞では橋脚が破損してつながったままでも、
細くなりすぎると橋を支えられなくなります。崩れる前に修復しましょう。

自作の閉じたメッシュで試すには、[衝突のサンプル](doc/source/fracture.md#knock-material-loose)を参照してください。
このアドオンは最初の編集まで元のモデルを保持し、
UV とマテリアルをボクセル表面に転写し、切断面に別の仕上げを使用できます。

![Blender 製パネルを Godot で滑らかに切削する場合とブロック状に切削する場合の比較、修復、Jolt による崩壊の録画](doc/source/images/shattered/import-collapse.webp)

上の [Blender 製パネル](rust/voxel-gdext/tests/fixtures/panel.glb)は、
1 つのモデルと 2 種類のマテリアルを使用しています。左側は元のモデルのままです。
中央と右側のコピーには同じ切削を施します。最後の支えがなくなると、
Jolt が両方の破片の落下をシミュレートします。

[デモ](rust/demo/README.md#run-on-linux)は標準で Jolt を使います。
Godot Physics と比較するには、`rust/` で
`python3 scripts/package-fjord.py --godot-physics` を実行してください。
[剛体 64 個の比較](rust/docs/benchmarks/runtime/README.md#physical-debris-in-godot)で、
処理時間、コリジョン形状の数、スリープによる効果を確認できます。

[Godot 4.8 のレポート](rust/docs/benchmarks/godot-4.8/README.md)では、Radeon 8060S で、
別の Godot ワークロードを同時に実行した場合と実行しない場合の結果を分けて掲載しています。
確保した計測時間内に 1080p での試験を 2 回完了しましたが、崩壊テスト中に GPU がリセットされました。
長期的な安定性は引き続き検証が必要です。
[以前の計測結果](rust/docs/benchmarks/README.md)には 1440p と 4K のデータも含まれます。

[編集データの保存テスト](rust/docs/benchmarks/runtime/README.md#local-edits-and-rollback)では、
100 万サンプルのオブジェクトが編集間で変更されていないデータを共有する仕組みを示しています。
[その後の CPU テスト](rust/docs/benchmarks/runtime/README.md)では、
初回衝突に向けた準備処理の高速化、メモリ使用量、保存処理の中断時の挙動を扱っています。

### 滑らかなボクセル地形

桟橋から木々の茂る島まで飛んでみましょう。以下の 2 枚は、水面の高さに通路を掘る前と後の、
同じ海岸線の風景です。Rivenfjord は符号付き距離を格納し、
[Transvoxel](doc/source/meshers.md#voxelmeshertransvoxel) で開口部の周囲に連続した表面を生成します。

| 編集前の島 | アーチを掘った後 |
| --- | --- |
| ![湾内に浮かぶ松の生えた草地の島](doc/source/images/island-before.webp) | ![同じ島に掘られた、水面に面した曲線状の通路](doc/source/images/island-arch.webp) |

### 最初の山小屋

![フィヨルドを見下ろす、松の生い茂る尾根の木造小屋](doc/source/images/ridge.webp)

**1** を押して山小屋の方を向きます。マウスホイールでブラシを 1.20 m に合わせ、
壁を左クリックします。**F** で歩行モードに切り替え、ジャンプして敷居を越えます。
残っている縁を右クリックすると再建できます。**F5** で保存します。

| 切削前 | 切削後 |
| --- | --- |
| ![山小屋の窓の横にある無傷の木製の壁](doc/source/images/wall.webp) | ![木製の壁に穴が開き、山小屋の内部が見える](doc/source/images/breach.webp) |

山小屋には 1 メートルあたり 6 セルが使われています。
切妻部分は三角形メッシュで、デモの起動時にボクセル化されます。
デスクトップ用アドオンには同じ[破壊可能オブジェクトのコンポーネント](doc/source/destructible.md)が含まれており、
マテリアルごとにサーフェスが分かれたメッシュを含め、自作の静的モデルに使用できます。

### 同じモデルをメッシュ化する 2 つの方法

各画像列は Godot の円柱から始まり、切削前と切削後のボクセル表面を示しています。
山小屋のコンポーネントには色付きの立方体を使用しています。
滑らかなバージョンでは、円柱を符号付き距離場（SDF）にベイクし、
[Transvoxel でメッシュ化](doc/source/meshers.md#smooth-mesh-edits)しています。

| 色付きの立方体 | 滑らかなボクセル |
| --- | --- |
| ![元の円柱、立方体のメッシュ、階段状の穴](doc/source/images/mesh-conversion.webp) | ![元の円柱、滑らかなボクセルメッシュ、丸い穴](doc/source/images/smooth-conversion.webp) |

[デモのプレイガイド](doc/source/demo.md) · [保存形式と操作方法](rust/demo/README.md) · [GPU 計測結果と制限事項](rust/docs/RIVENFJORD.md)

## Godot プロジェクトで Rivenfjord を使用する

Python 3、Rust、Godot がインストールされた環境で、リポジトリのルートから
デスクトップ用パッケージ作成ツールを実行します。
現在のホスト環境向けにビルドし、新規プロジェクトで ZIP をテストします。

```sh
cd rust
python3 scripts/package-desktop.py
```

`rust/target/packages/` 内の ZIP を `project.godot` と同じディレクトリに展開します。
エディターを開き、[最初の地形を作成](doc/source/terrain_setup.md)しましょう。
ロードの確認方法は[インストールガイド](doc/source/setup/loading_in_godot.md)を、
モバイル向けビルド、ライブラリのパス、オプション機能の `script-callbacks` と `zstd`
については[統合ガイド](rust/docs/INTEGRATION.md)を参照してください。

## エンジンの構成

| システム | 機能 |
| --- | --- |
| [地形](doc/source/terrain_setup.md) | `VoxelTerrain` で固定解像度のワールドを随時ロード・アンロードするか、`VoxelLodTerrain` で複数の解像度をストリーミングします。 |
| [生成](doc/source/generators.md) | ノイズ、画像、グラフのノードを組み合わせたり、シード指定のフィヨルド生成機能を使ったりできます。 |
| [メッシュ生成](doc/source/meshers.md) | 符号付き距離から滑らかな Transvoxel 表面を生成したり、色付きの立方体やブロックモデルを構築したりします。 |
| [破壊](doc/source/fracture.md) | インポートしたモデルをボクセル化し、局所的な領域を編集し、支持構造を失った際の崩壊をシミュレートします。 |
| [編集](doc/source/editing.md) | 地形のスカルプト、メッシュスタンプの適用、[コリジョン](doc/source/physics_collision.md)の更新を行います。 |
| [永続化](doc/source/streams.md) | 変更されたブロックをメモリやリージョンファイルに保存します。変更されたブロックを独自の[マルチプレイヤー通信用トランスポート](doc/source/multiplayer.md)で送信できます。 |
| [インスタンシング](doc/source/instancing.md) | メッシュやシーンを分散配置し、コライダーを付け、インスタンスレイヤーをストリーミングします。 |

![森から水を隔てた桟橋に係留された小舟](doc/source/images/jetty.webp)

## Rivenfjord で制作されたゲーム

ゲームに Rivenfjord を使用していますか？ ぜひ作品を見せてください！
[ゲームを紹介する](https://github.com/sandsaber/Rivenfjord/issues/new?template=share_game.yml)から、
ゲームのタイトルと公開リンクを送っていただければ、このページのリストに追加します。
開発中の作品も歓迎します。

## 開発と検証

[Rust ワークスペース](rust/)は、ゲームエンジンに依存しない
[`voxel-core`](rust/voxel-core/)と [Godot バインディング](rust/voxel-gdext/)に分かれています。
指定されたツールチェーンを使用するため、Cargo は `rust/` から実行してください。

```sh
cd rust
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks
```

Godot API との互換性は部分的です。既存のゲームを移行する前に、
[現在の対応状況](doc/source/status.md)と[クラスごとの対応表](rust/voxel-gdext/api/port_status.json)を
確認してください。変更を提案するには [Rivenfjord への貢献](CONTRIBUTING.md)を参照してください。
[開発ガイド](doc/source/contributing.md)ではリファレンスデータ、スモークテスト一式、
ドキュメントのビルドについて説明しています。

## クレジット

Rivenfjord © 2026 [sandsaber](https://github.com/sandsaber) および
Rivenfjord のコントリビューター。[MIT ライセンス](LICENSE.md)の下で公開されています。

### オリジナルプロジェクト

Marc Gilleron（[Zylann](https://github.com/Zylann)）とコントリビューターによる
C++ プロジェクト [Voxel Tools for Godot](https://github.com/Zylann/godot_voxel) を基に、
Rivenfjord は発展してきました。[クレジットの全文](CREDITS.md)もご覧ください。
