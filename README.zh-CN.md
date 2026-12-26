# Rivenfjord

**可独立使用或集成到 Godot 的 Rust 体素引擎**

[English](README.md) · [Русский](README.ru.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

本译文基于 2026-12-20 的 [README.md](README.md)（`1d442df`）。新内容先出现在英文版。

[文档](doc/source/index.md) · [可玩演示](doc/source/demo.md) · [类参考](doc/source/api/class_reference.md) · [路线图](ROADMAP.md) · [参与贡献](CONTRIBUTING.md) · [MIT 许可证](LICENSE.md)

![Shattered Coast：Godot 场景中，一座石砌要塞俯瞰林木环绕的峡湾](doc/source/images/shattered/panorama.webp)

Rivenfjord 支持流式加载可编辑的世界、生成地形和网格，以及将可破坏物体拆分为碎块。
你可以在 Rust 应用中直接使用 `voxel-core`，也可以在 **Godot 4.7+** 中通过
`voxel-gdext` 使用场景、渲染和刚体物理功能。

## 不依赖 Godot 运行

运行[服务器示例](rust/voxel-core/examples/headless_server.rs)需要 Rust 和本机链接器。
在仓库根目录执行以下命令，并为测试世界指定一个新目录。

```sh
cd rust
cargo run --locked --release -p voxel-core --example headless_server -- ./target/example-world
```

示例会编辑地形，将区块快照发送给两个模拟客户端，然后保存并重新加载世界。
成功时会输出 `SERVER OK`。请参阅[独立使用指南](rust/docs/HEADLESS.md)，了解如何引入该库，
以及如何确保不同构建版本生成相同的地形。

## 漫步峡湾

在 Linux x86-64 上安装 [rustup](https://rustup.rs/)、本机链接器，以及
支持 Vulkan 的 Godot 4.7+。将 `godot` 加入 PATH，或将环境变量
`GODOT` 设置为编辑器可执行文件的路径。Cargo 会构建发布版库，并在后续启动时复用。

```sh
git clone https://github.com/sandsaber/Rivenfjord.git
cd Rivenfjord
bash rust/demo/start.sh
```

16 × 16 km 的世界根据画质预设，以四个或五个细节层级（LOD）进行流式加载。
按 **2** 前往栈桥，**3** 前往洞穴，**4** 前往山顶。按 **Esc** 或 **F1**
打开场景指南，查看操作方法并选择语言。演示默认使用英语，并会记住你在英语、
俄语、法语、德语、日语和简体中文中的语言选择。

### Shattered Coast（破碎海岸）

按 **8**，瞄准两扇拱窗之间的墙壁，然后**单击鼠标中键**。
墙壁碎块会连同石材细节和装饰一起脱落。滚动鼠标滚轮可改变半径。
单击左键可以切出整齐的开口，按 **5** 飞回要塞的观景点。

![Shattered Coast 中五块岩石撞击北墙、塔楼和正在坠落的屋顶](doc/source/images/shattered/collapse.webp)

四次直接撞击使 33,833 个实体采样点转化为运动中的碎块。
第五块岩石撞上已经松脱的屋顶。塔楼的碎块在坠落途中还可能损坏大门和桥梁。
[运行示例](doc/source/shattered-coast.md#record-the-rockfall)，看看碎块在你自己的模拟中会落到哪里。

| 平滑切削 | 立方体切削 |
| --- | --- |
| ![拱窗之间的圆形开口](doc/source/images/shattered/smooth.webp) | ![同一面石墙上的阶梯状开口](doc/source/images/shattered/cubes.webp) |

按 **V** 切换网格生成器，**B** 切换笔刷，**C** 切换建筑材料，**R** 进行修复。
[要塞游玩指南](doc/source/shattered-coast.md)介绍了操作方法、结构支撑模型和存档机制。

### 受热和水分如何影响木材的承重能力

按 **7** 前往大厅，瞄准入口旁的雪松木墙。按 **Y** 打湿其中一处，再用 **T** 交替加热两处，
每次都等操作完成后再继续。干木材在第二次加热后炭化，湿木材则要加热三次。
炭化木材是第七种建筑材料，承重能力较低。

| 小范围加热后修复 | 大范围加热后受力断裂 |
| --- | --- |
| ![干燥的一侧先炭化，修复后两处都恢复原状](doc/source/images/shattered/timber-repair.webp) | ![受损的墙体在灯笼下方断裂](doc/source/images/shattered/timber-overload.webp) |

[材料指南](rust/docs/MATERIALS.md) · [偏心荷载如何压断城堡支柱](doc/source/shattered-coast.md#leave-a-bearing-intact)

### 一次撞击，六种材料

![从玻璃、木材到混凝土和金属，六块面板受到等能量撞击后的状态](doc/source/images/shattered/materials.webp)

每块面板承受相同的 40 kJ 法向撞击能量。
[材料配置](doc/source/fracture.md#use-energy-and-material-strength)决定破坏阈值、半径和深度。
在要塞中，受损的桥墩即使仍然连通，也可能因过于细窄而无法支撑桥梁。
赶在它垮塌前进行修复吧。

想在自己的封闭网格上尝试这一功能，可以参考[撞击示例](doc/source/fracture.md#knock-material-loose)。
插件可以保留原始模型直到首次编辑，将 UV 和材质转移到体素表面，
并为切口内部使用另一种表面效果。

![在 Godot 中对 Blender 面板进行平滑与块状切削、修复以及由 Jolt 模拟坍塌的录像](doc/source/images/shattered/import-collapse.webp)

上面的 [Blender 面板](rust/voxel-gdext/tests/fixtures/panel.glb)使用一个模型和两种材质。
左侧保留原始模型，中间和右侧的副本接受相同的切削。
最后一处支撑消失后，Jolt 会模拟两块碎片的坠落。

[演示项目](rust/demo/README.md#run-on-linux)默认使用 Jolt。
如需与 Godot Physics 对比，请在 `rust/` 目录下运行
`python3 scripts/package-fjord.py --godot-physics`。
有关耗时、碰撞形状数量和休眠的影响，请参见
[64 个刚体的对比](rust/docs/benchmarks/runtime/README.md#physical-debris-in-godot)。

[Godot 4.8 测试报告](rust/docs/benchmarks/godot-4.8/README.md)分别列出了 Radeon
8060S 上同时运行和不运行另一项 Godot 工作负载时的测试结果。
在预留的测试时间内，两轮 1080p 测试顺利完成，随后 GPU 重置导致坍塌测试中断。
长期稳定性仍待验证。[早期测试数据](rust/docs/benchmarks/README.md)还包含 1440p 和 4K 的结果。

[编辑数据存储测试](rust/docs/benchmarks/runtime/README.md#local-edits-and-rollback)
展示了拥有一百万个采样点的对象如何在多次编辑之间共享未修改的数据。
[后续 CPU 测试](rust/docs/benchmarks/runtime/README.md)涵盖了首次撞击准备流程的加速、
内存使用情况，以及存档中断时的处理。

### 平滑体素地形

从栈桥飞往林木茂盛的岛屿。下方两幅画面展示了同一段海岸线在水面高度
挖出通道前后的变化。Rivenfjord 存储带符号距离，并使用
[Transvoxel](doc/source/meshers.md#voxelmeshertransvoxel) 在开口周围生成连续的表面。

| 未经编辑的岛屿 | 挖出拱形通道后 |
| --- | --- |
| ![海湾中一座草木覆盖、松树挺立的小岛](doc/source/images/island-before.webp) | ![同一座小岛上开凿出的弧形通道，与水面相通](doc/source/images/island-arch.webp) |

### 最初的木屋

![峡湾上方松林覆盖的山脊上的木屋](doc/source/images/ridge.webp)

按 **1** 面向木屋。滚动鼠标滚轮，将笔刷调至 1.20 m，单击左键切削墙壁，
再按 **F** 切换到步行模式，跳过门槛。右键单击剩余的边缘进行重建。
按 **F5** 保存。

| 切削前 | 切削后 |
| --- | --- |
| ![木屋窗边完好的木墙](doc/source/images/wall.webp) | ![木墙上的开口露出木屋内部](doc/source/images/breach.webp) |

木屋每米包含六个体素单元。山墙起初是三角形网格，演示启动时会将其体素化。
桌面版插件提供相同的[可破坏物体组件](doc/source/destructible.md)，可用于你自己的静态模型，
包括按不同材质划分表面的网格。

### 同一模型的两种网格生成方式

每组画面都以 Godot 圆柱体为起点，展示切削前后的体素表面。
木屋组件使用彩色立方体。对于平滑版本，我们将圆柱体烘焙为带符号距离场（SDF），并
[使用 Transvoxel 生成网格](doc/source/meshers.md#smooth-mesh-edits)。

| 彩色立方体 | 平滑体素 |
| --- | --- |
| ![原始圆柱体、立方体网格和阶梯状开口](doc/source/images/mesh-conversion.webp) | ![原始圆柱体、平滑体素网格和圆形开口](doc/source/images/smooth-conversion.webp) |

[演示游玩指南](doc/source/demo.md) · [存档格式和操作方法](rust/demo/README.md) · [GPU 测试数据和限制](rust/docs/RIVENFJORD.md)

## 在 Godot 项目中使用 Rivenfjord

安装 Python 3、Rust 和 Godot 后，在仓库根目录运行桌面版打包工具。
它会为当前主机进行构建，并在新项目中测试 ZIP 包。

```sh
cd rust
python3 scripts/package-desktop.py
```

将 `rust/target/packages/` 中的 ZIP 包解压到 `project.godot` 所在的目录。
打开编辑器并[创建你的第一个地形](doc/source/terrain_setup.md)。
如何检查插件加载情况，请参阅[安装指南](doc/source/setup/loading_in_godot.md)。
移动端构建、库文件路径，以及可选的 `script-callbacks` 和 `zstd` 功能，
请参阅[集成指南](rust/docs/INTEGRATION.md)。

## 引擎内部

| 系统 | 功能 |
| --- | --- |
| [地形](doc/source/terrain_setup.md) | 使用 `VoxelTerrain` 按需加载和卸载固定分辨率的世界，或使用 `VoxelLodTerrain` 流式加载多种分辨率的地形。 |
| [生成](doc/source/generators.md) | 组合噪声、图像和图节点，或使用基于随机种子的峡湾生成器。 |
| [网格生成](doc/source/meshers.md) | 将带符号距离转换为平滑的 Transvoxel 表面，或构建彩色立方体和方块模型。 |
| [破坏](doc/source/fracture.md) | 将导入模型体素化、编辑局部区域，并模拟失去支撑的情况。 |
| [编辑](doc/source/editing.md) | 雕刻地形、应用网格印模并更新[碰撞](doc/source/physics_collision.md)。 |
| [持久化](doc/source/streams.md) | 将修改过的数据块保存到内存或区域文件中。通过自己的[多人游戏网络传输层](doc/source/multiplayer.md)发送发生变化的数据块。 |
| [实例化](doc/source/instancing.md) | 散布网格和场景、附加碰撞体，并流式加载实例层。 |

![一艘小船停泊在与森林隔水相望的栈桥旁](doc/source/images/jetty.webp)

## 使用 Rivenfjord 制作的游戏

正在你的游戏中使用 Rivenfjord？我们很想看看！
欢迎[分享你的游戏](https://github.com/sandsaber/Rivenfjord/issues/new?template=share_game.yml)。
将游戏名称和公开链接发给我们，我们会将其加入这里的列表。
开发中的项目也欢迎投稿。

## 开发与验证

[Rust 工作区](rust/)将独立于游戏引擎的 [`voxel-core`](rust/voxel-core/) 与
[Godot 绑定](rust/voxel-gdext/)分开。请在 `rust/` 目录下运行 Cargo，
以使用锁定版本的工具链。

```sh
cd rust
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks
```

Godot API 目前实现了部分兼容性。迁移现有游戏前，请查看
[当前覆盖范围](doc/source/status.md)和[逐类清单](rust/voxel-gdext/api/port_status.json)。
如需提出修改建议，请参阅[参与 Rivenfjord 的开发](CONTRIBUTING.md)。
[开发指南](doc/source/contributing.md)介绍了参考数据、冒烟测试套件和文档构建流程。

## 致谢

Rivenfjord © 2026 [sandsaber](https://github.com/sandsaber) 和
Rivenfjord 贡献者。采用 [MIT 许可证](LICENSE.md)发布。

### 原始项目

Marc Gilleron（[Zylann](https://github.com/Zylann)）及其他贡献者开发了 C++
项目 [Voxel Tools for Godot](https://github.com/Zylann/godot_voxel)，
Rivenfjord 正是在该项目的基础上发展而来。请参阅[完整致谢](CREDITS.md)。
