# 铁原前线：钢铁与算法（Iron Frontier: Steel & Algorithm）

基于 **Rust + Bevy 0.20** 从零构建的 **3D 低多边形、原创现代及近未来战术战略对战游戏（RTS）**。

> **版权红线声明**：底层架构仅参考开源 RTS 项目 `huangkaoya/ts-redalert2` 的工程思想（双层地图网格管理、三态战争迷雾、A* 寻路、框选与数字编队、确定性帧同步联机）；**严禁且未复用其任何代码、原版《红色警戒》资源解析逻辑、美术风格、音乐音效或世界观设定**。所有图标、3D 几何模型、音效与 BGM 均由本仓库脚本 **100% 程序化原创生成**；三大阵营名称与世界观均为架空原创。

---

## 实机运行截图（本机 Bevy 3D 实渲染拍摄，非概念图）

| 中文主菜单（实时 3D 沙盘背景） | 基地全景与双资源 HUD |
|---|---|
| ![主菜单](docs/screenshots/01_menu.png) | ![基地全景](docs/screenshots/02_base_build.png) |
| **跨河大桥装甲会战** | **远程火箭齐射与防空阵地** |
| ![桥头会战](docs/screenshots/03_bridge_combat.png) | ![齐射压制](docs/screenshots/04_swarm_strike.png) |
| **单人遭遇战配置** | **局域网 UDP 帧同步大厅** |
| ![单人配置](docs/screenshots/05_menu_single.png) | ![局域网大厅](docs/screenshots/06_menu_lan.png) |

---

## 三大原创阵营与不对称战争体系

游戏内拥有三套相互独立的经济与生产体系、31 种建筑与 31 种作战单位（含机动基地车 / 指挥皮卡展开机制），界面内嵌 Noto Sans SC 中文字体，无任何乱码。

### 1. IronPact 重甲联合阵线（IronPact）
偏 **能源驱动、重型装甲、超视距精确火力、分层反导**。
- **主力单位**：机动指挥车、侦察无人机、步兵战车、主战坦克（带 APS 主动防御电荷）、自行榴弹炮、远程火箭炮、激光防空车、近防炮车、巡飞弹发射车、电子战装甲车。
- **特色建筑**：合成旅指挥所、综合能源站、超算数据站、重装甲装配厂、远程火力阵地、相控阵雷达站、激光防空阵地、近防炮阵地、电子战站。

### 2. AutoSwarm 蜂群自主网络（AutoSwarm）
偏 **算力驱动、巡飞弹与 FPV 饱和蜂群、空中平台与电磁致盲干扰**。
- **主力单位**：母巢核心车、侦察中继无人机、无人战斗车（UGV）、FPV 穿越机、巡飞弹蜂群车、察打一体无人机、弹幕防空车、电子战无人机、蜂群火箭车、重型无人机甲。
- **特色建筑**：蜂群主巢、蜂群能源堆、边缘算力舱、无人战车总装巢、空中机群孵化巢、中继侦察塔、激光反蜂群巢、弹幕拦截塔、电磁压制节点。

### 3. ProxyForce 代理人民兵联盟（ProxyForce）
偏 **单一补给经济、廉价饱和、地道奇袭与非对称消耗**。
- **资源体系**：只有「补给」一种资源（HUD 能源栏显示补给，算力栏显示「—」），所有单位与建筑只消耗补给；柴油发电站与武器缓存库提供补给产出。
- **主力单位**：指挥皮卡（可展开为指挥暗堡）、武装皮卡、火箭皮卡、摩托侦察、自杀无人机、FPV 穿越机、RPG 步兵班、狙击手组、便携防空组、地道突袭队、简易导弹车。
- **特色建筑**：指挥暗堡、柴油发电站、武器缓存库、自杀无人机工坊、改装皮卡厂、地道入口、狙击手掩体、路边炸弹阵、MANPADS 防空阵、简易雷达。
- **非对称机制**：地道入口之间可花费补给建立地道网络（每队最多 3 条、单条最远 20 格），地道突袭队可在入口间瞬间转移；路边炸弹阵每 2 秒对 3 格内敌方地面单位造成最大生命值 10% 的不可拦截伤害。
- **图标风格**：沙漠黄喷漆笔触（`px_*` 图标集），与两大正规阵营的战术线框图标形成鲜明对比。

### 三阵营对比

| 维度 | IronPact 重甲联合阵线 | AutoSwarm 蜂群自主网络 | ProxyForce 代理人民兵联盟 |
|---|---|---|---|
| 资源 | 能源 + 算力 | 能源 + 算力 | 单一补给（无算力） |
| 兵种风格 | 高成本高质量重甲与远程火力 | 中成本高数量无人机蜂群 | 低成本高韧性改装民用装备 |
| 核心战术 | 超视距火力 + 激光/近防/APS 分层反导 | 巡飞弹 / FPV 饱和俯冲 + 电磁压制 | 地道奇袭、路边炸弹、游击消耗 |
| 专属单位 / 建筑 | 10 单位 / 9 专属建筑 | 10 单位 / 9 专属建筑 | 11 单位 / 10 建筑 |
| 共享建筑 | 太阳能电站、核能电站、矿石加工厂（三阵营通用） | 同左 | 同左 |
| 图标配色 | 钢蓝战术线框 | 琥珀橙战术线框 | 沙漠黄喷漆笔触 |

### 六大核心现代战争机制
1. **低空侦察与巡飞弹蜂群**：侦察机/无人机前出照亮迷雾；巡飞弹采用 `Approach → Loiter → Dive`（巡航飞行 → 战区盘旋搜索 → 锁定俯冲）状态机，可被拦截也可绕后饱和消耗防空弹药。
2. **激光 / 近防炮 / 坦克 APS 分层拦截**：来袭火箭弹、巡飞弹等飞行实体在三维空间真实飞行。激光拦截**必中但消耗电力（拉闸限电或 EMP 期间停火）**；近防炮 CIWS **不依赖电网、按概率命中**；主战坦克 APS 拥有可回充拦截电荷，可被多波次饱和攻击击穿。
3. **电子战致盲与 EMP 打击**：电子战单位/干扰塔在半径内切断敌方数据链并干扰雷达索敌；战略 EMP 脉冲造成区域设备瘫痪与短暂定身。
4. **超视距（BVR）火力引导**：自行榴弹炮、远程火箭炮射程远超自身视野；当侦察无人机、侦察车或雷达站照亮目标时，自动建立 **BVR 数据链**提供精确坐标引导（射程/命中增益）；被电子干扰的单位无法接收数据链。
5. **能源 + 算力双资源系统**：能源支撑重甲重工与激光反导，算力驱动无人机排产、电子战与数据链运算；电力负载超过发电容量会触发 **拉闸限电（Brownout）** 削弱雷达与激光系统。
6. **ProxyForce 地道与路边炸弹**：地道网络支持突袭队跨图机动，路边炸弹阵提供被动区域封锁，以低成本非对称手段对抗重甲与蜂群。

---

## 多席位、联盟与 AI 模型指挥官

- **单机多席遭遇战（2–6 席位）**：遭遇战配置页可添加最多 4 个额外人机席位，合计 2–6 席；每个席位独立选择阵营与本地难度，模拟按实际席位数处理经济、迷雾、资源归属与胜负，六席生成与同种子重复模拟有回归测试。
- **联盟队伍**：每个席位可设置联盟编号；同联盟共享视野、互不攻击、共同胜负，经济与生产仍各自独立。局域网房主可为人类席位与内置 AI 席位统一配置联盟，两端同步同一配置。
- **外部模型指挥官（单机）**：在「配置额外人机 → 配置各席 AI 模型」中，可为任意人机席位接入兼容 OpenAI Chat Completions 的 HTTPS 端点、模型名与 API Key（DeepSeek 已预填端点与模型名，千问使用 Model Studio 工作区给出的完整端点；其他兼容服务可手动填写）。密钥只保存在进程内存，不写入存档与联机消息；每席每局最多 20 次调用、间隔至少 30 秒；调用在模拟循环之外进行，返回指令经游戏规则校验，失败、超时或预算耗尽自动回退本地 AI。
- **对局控制**：`P` 或对局菜单可暂停单机对局；速度支持 0.5 / 1 / 2 倍；「快速存档」写入 `saves/quick.json` 并可在主菜单恢复（不保存模型密钥，局域网不支持快照）；战斗通告播报本地建造、生产、支援与基地警报，重复通告自动合并并过期。
- **生产与集结**：生产卡会标注不可用原因（缺少已完成生产建筑、能源或算力不足）；选中已完成的生产建筑后点「集结点」再点地图，即可设置该建筑出兵集结位置，`Esc` 取消。遭遇战地图预览标出双方出生区。

---

## 底层架构与确定性模拟

核心模拟 `SimWorld`（`src/core/`、`src/sim/`、`src/rules/`）为**纯 Rust、与 Bevy 实体完全解耦**的确定性整数世界：

- **整数亚格坐标**：位置使用 `i64` 亚格定点坐标（`SUB = 1024`），避免浮点跨平台漂移。
- **双层网格占用管理**：`Grid` 分别维护地面、空中与建筑占用层，跨越河流仅能通过 3 座大桥或空中单位飞行，山脊高地阻挡地面视线与通行。
- **三态战争迷雾**：`UNSEEN`（从未探索）/ `EXPLORED`（已探索残影）/ `VISIBLE`（当前可见），附带临时侦察揭示 `temp_until` 与电力拉闸雷达削弱；3D 雾层贴合地形起伏实时渲染，敌方单位离开视野即隐藏。
- **A* 寻路**：支持扩展节点预算 `max_expanded` 与 best-effort 就近落点兜底，防止大规模兵团在桥头死锁卡顿。
- **帧同步确定性**：所有对局操作抽象为 `Cmd` 指令队列；AI 指挥官也只调用与玩家完全一致的 `apply_cmd` 接口扣费与放置，不作弊改数值。
- **单人 AI 遭遇战**：内置 AI 经济运营、基地建设、多兵种编队、侦察引导与分难度进攻波次。

### 基于 UDP 的局域网帧同步（`src/net/mod.rs`）
- **协议**：纯 `UdpSocket`（非 TCP），默认端口 `UDP 47830`，UDP 广播房间发现（无需绑定 `SO_REUSEADDR`）。
- **星型房主中继拓扑**：房主作为帧权威中继各客户端指令。
- **锁步与抗抖动**：`20 TPS` 模拟频率、`INPUT_DELAY = 6`（约 300ms 输入延迟窗口）吸收局域网抖动；滑动窗口冗余重传 + `Need` 丢包补帧请求。
- **一致性校验**：每 40 tick 交换 `state_hash` 自动检测 `desync`；内置 **28% 随机丢包率下双端 `state_hash` 完全一致** 与真实回环 UDP socket 握手单测。

---

## 100% 原创程序化视听生成器

所有美术和声音均由代码生成，可通过脚本一键重生成，彻底规避商业游戏素材版权风险：

| 类别 | 脚本与实现 | 产出 |
|---|---|---|
| **战术 HUD 图标** | `tools/generate_tactical_icons.py`（手绘矢量 SVG：多色调写实军事装备侧视/俯视插画——坦克、步战车、自行火炮、火箭炮卡车、无人机、武装皮卡、步兵武器与基地设施，经 `resvg_py` 栅格化） | 68 张矢量 `assets/icons/svg/*.svg` + 68 张 `128×128` PNG（三阵营 31 单位 + 31 建筑 + 支援技能 + 徽章 `f_0`/`f_1`/`f_2`）+ 应用图标 `assets/brand/` |
| **低多边形 3D 装备模型** | `tools/generate_faction_models.py`（三阵营 62 个写实轮廓 GLB：主战坦克、步战车、自行火炮、火箭炮卡车、激光/近防车、无人机、武装皮卡、步兵武器组、基地建筑，真实军用配色与金属/橡胶/玻璃 PBR 材质，由 `GltfModelRegistry` 按图标 key 自动加载）与 `tools/generate_models_glb.py`（早期 8 个 GLB）、`src/view/models.rs`（程序化回退模型） | `assets/models/units/` 31 个 + `assets/models/buildings/` 31 个 `.glb`；程序化回退保留炮塔/旋翼/雷达节点动画 |
| **DSP 音效与配乐** | `tools/generate_audio_dsp.py`（正弦/锯齿/噪声叠加、FM 调制、指数包络、卷积延迟混响等纯 DSP 合成） | 19 个原创 `.wav`：火炮、榴弹爆炸、导弹发射、巡飞弹投放、激光、近防炮点射、无人机嗡鸣、电子干扰、EMP、雷达波、警报、建造完成、胜利/失败、循环科技 BGM |
| **程序化地形材质** | `tools/generate_terrain_textures.py`（纯 Python 标准库可平铺噪声 + 调色板，支持 `--check` 校验） | 7 张 `256×256` PNG：草地 / 泥土 / 道路 / 桥梁 / 水面 / 山脊 / 城市废墟；按地形类型分配 `StandardMaterial`（每 2 格平铺），水面 UV 缓慢流动，出生区叠加 15% 阵营色 tint |
| **中文字体** | 内嵌 Noto Sans SC 子集（Regular / Bold） | `assets/fonts/ui_regular.otf`、`ui_bold.otf`（SIL Open Font License 1.1，全文见 `assets/fonts/OFL.txt`；第三方资源记录见 `THIRD_PARTY_LICENSES.md`） |

重生成脚本用法（建议使用独立 Python 虚拟环境，依赖 `numpy`、`Pillow`、`fontTools`、`resvg-py`）：

```bash
python3 tools/generate_tactical_icons.py
python3 tools/generate_audio_dsp.py
python3 tools/generate_models_glb.py
python3 tools/generate_terrain_textures.py   # 仅需标准库
python3 tools/check_licenses.py              # 校验第三方资源清单
```

---

## 全平台原生支持矩阵

| 平台 | 交付物形态 | 构建方式与真实说明 |
|---|---|---|
| **Windows x64** | `modern_rts.exe` + `assets/` 的 zip | 原生 MSVC `cargo build --release` |
| **macOS Apple Silicon (arm64)** | 标准 `IronFrontier.app` 双击包（zip）+ `.command` 启动器 | `tools/package_macos.sh`，内含 `Contents/Resources/assets` 与原创 `.icns` 图标 |
| **macOS Intel (x64)** | 标准 `IronFrontier.app` 双击包（zip） | `macos-13` runner 原生 x86_64 构建 |
| **Linux x64** | 可执行文件 + `assets/` 的 `tar.gz` | 原生 GNU `cargo build --release` |
| **Android**（arm64-v8a / armeabi-v7a / x86_64） | **真 APK**：debug 签名可直接安装测试 + release 未签名包 | 仓库内真实 `android/` Gradle 工程（`android.app.NativeActivity` + `android.app.lib_name = modern_rts`）+ `cargo ndk` 交叉编译 `cdylib`，由有网 CI 构建 |
| **iOS**（aarch64-apple-ios） | **未签名真 `.app`**（zip，附重签说明） | 仓库内真实 `ios/IronFrontier.xcodeproj`、`main.m`、`Info.plist`，链接 Rust `staticlib` `libmodern_rts.a`，`xcodebuild CODE_SIGNING_ALLOWED=NO` 产出。**绝不把库文件改名伪装成 APK 或 IPA**。 |

### 移动端触控与键鼠双适配
- **键鼠**：桌面及移动端外接键盘鼠标即插即用，支持框选、快捷键、编队与滚轮缩放。
- **触控**：单指轻点＝选中/对选中部队下达上下文指令（点地面移动、点敌人攻击）；单指按住滑动＝平移战场视角；双指捏合＝缩放视角；所有 HUD 建造卡、生产卡、技能卡、底部命令按钮均可直接触控点击，并做了 UI 防穿透检测，点 HUD 不会误选地图。
- **局域网权限**：Android `AndroidManifest.xml` 已声明 `INTERNET`、`ACCESS_WIFI_STATE`、`CHANGE_WIFI_MULTICAST_STATE` 等权限以支持 Wi-Fi 局域网 UDP 对战与广播找房。

> **诚实说明**：本机 macOS 未安装 Android SDK / NDK，因此 Android APK 的真实编译流水线配置在 GitHub Actions（有网环境）执行，不在本地伪造 APK。iOS 包在未提供你自己的 Apple 开发者证书时**只能以未签名 `.app` 形式交付**，需重签后方可装入真机。

---

## 快速开始与操作指南

### 本地运行（Rust 1.85+ / edition 2024，本工程在 Rust 1.101 编译通过）
```bash
cargo run --release
```
本仓库开发机离线环境可加 `--offline` 运行测试与构建：
```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo test --offline
cargo build --release --offline
```

### macOS 双击包打包
```bash
bash tools/package_macos.sh
# 或跳过编译直接打包已编好的 release 二进制：
SKIP_BUILD=1 BIN_PATH=target/release/modern_rts OUT_ZIP=/path/to/out.zip bash tools/package_macos.sh
```
解压后双击 `IronFrontier.app`（或 `启动铁原前线.command`）。首次若提示“无法验证开发者”，按住 Control 点 `IronFrontier.app` →「打开」；若提示“已损坏”，执行 `xattr -cr IronFrontier.app` 即可。

### 局域网联机步骤（UDP 47830）
1. 两台设备接入同一局域网（同一 Wi-Fi/路由器），运行同一版本游戏；也可在同一台电脑开两个窗口测试。
2. 房主进入主菜单「局域网对战」，选好阵营点「创建主机」，可在大厅添加最多 4 个内置 AI 席位并按席位设置联盟。
3. 对方在「局域网对战」点「搜索并加入」自动发现房间，或在「目标主机 IP」填入房主局域网 IP 后加入；两端加载同一份席位与联盟配置。
4. 进入对局后双方按锁定步长同步模拟；系统每 40 tick 校验一次状态哈希。
5. 连不上时请检查系统防火墙是否放行 `UDP 47830` 与 `modern_rts` 程序。

### 键鼠与触控操作表
| 功能 | 桌面键鼠 | 触屏 |
|---|---|---|
| 选择单个 / 加选 | 左键点击 / 按住 `Shift` 点选 | 单指轻点单位 |
| 框选部队 | 左键按住拖出选择框 | —（配合全选/分类按钮） |
| 行军 / 攻击 / 攻击地面 | 右键点地面移动、点敌人攻击（也可 `A` 后点目标攻击移动） | 选中部队后单指轻点目标位置 |
| 移动视角 | `WASD` / 方向键、中键拖拽（未选中时 `S`/`A` 也可平移） | 单指按住拖动 |
| 旋转 / 缩放视角 | `Q`/`E` 旋转，滚轮缩放 | 双指捏合缩放（双指拖动平移） |
| 战略支援瞄准 | 点左下「电磁脉冲 EMP」/「侦察脉冲」卡 → 点战场目标区释放 | 同左，触控按钮瞄准后点目标 |
| 展开基地车 MCV | 选中基地车后按 `D` 或点底栏「展开基地车(D)」 | 选中后点底栏按钮 |
| 停止 / 驻守 | `S`（已选中部队）/ `H` | 底栏「停止」「驻守」按钮 |
| 双击选同类 | 左键双击己方单位或建筑，选中全部同类 | — |
| 集结点 | 选中已完成生产建筑 → 底栏「集结点」→ 点地图 | 底栏「集结点」按钮 |
| 回基地视角 | `Space` | — |
| 保存 / 召回编队 | `Ctrl + 1..9` 保存，`1..9` 召回 | — |
| 取消 / 暂停菜单 | `Esc`：先取消放置、瞄准或指令模式，再按一次开关暂停菜单 | 同左按钮 |

---

## CI 构建与发布工作流

- `.github/workflows/visual-source-check.yml` 在每次推送时执行 `cargo check --locked --lib`、`python3 tools/check_licenses.py` 与 `python3 tools/generate_terrain_textures.py --check`，并按分支运行各功能的回归测试（main 分支包含集结点权限、双击选同类、ProxyForce 补给经济、地道网络与路边炸弹测试）。
- `.github/workflows/build-all-platforms.yml` 在推送 `v*` 标签或手动触发时执行，包含 5 个任务（平台构建已改为按需触发，不再随每次推送全量打包）：
1. `test`：Linux 下跑全部确定性模拟与 UDP 帧同步单元测试。
2. `desktop`：Windows x64、macOS arm64、macOS x86_64、Linux x64 四个真 release 目标，macOS 直接打成标准 `.app` zip。
3. `android`：有网环境安装 `cargo-ndk` 与 Android NDK，自动注入 `bevy/android-native-activity` feature 编译三 ABI `libmodern_rts.so`，再用真实 Gradle 8.9 工程打包出 APK（`debug-signed` 可直接侧载安装，`release` 为未签名 APK 供自行签名）。
4. `ios`：交叉编译 `aarch64-apple-ios` 静态库，用 `tools/gen_ios_xcodeproj.py` 确定性生成 Xcode 工程与图标资源，再用 `xcodebuild CODE_SIGNING_ALLOWED=NO` 构建**未签名真 `.app`**，将 `assets` 放入 bundle 内并附中文重签说明打包 zip。
5. `release`：仅当推送 `v*` 标签时自动把所有平台包挂到 GitHub Release。

### iOS 本地构建与重签提示
在有 Xcode 与 iOS SDK 的 macOS 上：
```bash
rustup target add aarch64-apple-ios
cargo build --release --target aarch64-apple-ios --lib
python3 tools/gen_ios_xcodeproj.py   # 生成 ios/IronFrontier.xcodeproj（仓库已附带生成结果）
```
建议直接在 Xcode 打开 `ios/IronFrontier.xcodeproj`，选择你自己的 Team 开启 Signing & Capabilities 后真机运行（Xcode 会自动处理证书与描述文件）。

---

## 代码结构索引

- `AGENTS.md`：工程规范、版权红线与 M1–M5 模块拆解。
- `THIRD_PARTY_LICENSES.md`：第三方资源许可证清单（当前仅 Noto Sans SC 字体，其余资源 100% 程序化原创）。
- `docs/`：各功能模块的设计与验收说明（席位、联盟、模型指挥官、对局控制、地图地理、视觉基础等）。
- `src/core/`：双层网格 `grid.rs`、A* 寻路 `pathfind.rs`、三态迷雾 `fog.rs`。
- `src/rules/`：三阵营单位与建筑数值表 `defs.rs`、指令定义 `orders.rs`。
- `src/sim/`：确定性世界 `mod.rs`、五大机制战斗结算 `combat.rs`、AI 指挥官 `ai.rs`、席位配置 `seats.rs`、单元测试 `tests.rs`。
- `src/net/`：UDP 房间发现、星型中继、冗余重传与哈希校验帧同步。
- `src/commanders.rs` / `src/saves.rs`：外部模型指挥官（端点、密钥、预算与回退）与快速存档。
- `src/view/`：3D 地形与河面网格、三态迷雾贴合遮罩、单位/建筑视图同步、激光/弹道/爆炸/EMP 特效、`models.rs` 几何拼装装备库。
- `src/input.rs` / `src/ui/` / `src/audio.rs` / `src/session.rs`：键鼠与触控输入、中文战术 HUD 与菜单、合成音效播放器、单机与联机锁步会话驱动。

## English Summary

*Iron Frontier: Steel & Algorithm* is an original 3D low-poly near-future RTS written in Rust with Bevy 0.20. Inspired only by the architectural concepts (layered tile grids, 3-state fog of war, A* pathfinding, control groups, deterministic lockstep frames) of open-source RTS projects—with zero code, asset parsers, artwork, sound, or lore from Red Alert—it features three asymmetric original factions (**IronPact** heavy combined arms, **AutoSwarm** drone swarm network, and **ProxyForce** proxy militia with a single Supply economy, tunnel network and roadside IED fields), **Energy + Compute** dual resources (Supply-only for ProxyForce), loitering munitions & drone swarms, laser/CIWS/APS layered missile defense, EW jamming and EMP, BVR data-link fire guidance, **2–6 seat skirmish with alliances and per-seat external model commanders** (OpenAI-compatible endpoints such as DeepSeek/Qwen; keys stay in memory, calls rate-limited with local-AI fallback), match pause/speed/quick-save with battle notices, production rally points, AI skirmish, and **UDP LAN deterministic lockstep multiplayer** (UDP port 47830) with lobby AI seats and synced alliance config. All tactical HUD SVG icons, low-poly 3D equipment models, and DSP-synthesized sound effects/BGM are 100% procedurally generated by scripts in `tools/`. Desktop targets (Windows, macOS `.app`, Linux) plus real Android Gradle `NativeActivity` APK builds and unsigned iOS `.app` (requires re-signing with your own Apple developer certificate) are configured in CI.
