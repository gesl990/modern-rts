# AGENTS.md — 《铁原前线：钢铁与算法》工程规范

> 项目代号：**Iron Frontier: Steel & Algorithm**（仓库 `gesl990/modern-rts`）。
> 类型：基于现实军事技术与现代战争形态的**原创近未来战术战略 RTS**，非《红色警戒》复刻。
> 语言与引擎：**Rust（edition 2024）+ Bevy 0.20.1**。

---

## 1. 绝对红线（所有协作者/Agent 必须遵守）

1. **严禁任何《红色警戒》版权内容**：不得引入、解析或转换任何原版红警资源（`.mix`、`.ini`、`.shp`、`.vxl`、`.hva`、`.aud`、地形、UI 贴图、单位名称、图标、音效、音乐、世界观阵营名、剧情单位名）。
2. **参考项目的使用边界**：架构设计参考开源项目 `huangkaoya/ts-redalert2` 的底层工程思想（纯模拟与渲染分离、网格双层占用、迷雾三态与临时揭示、带预算与就近兜底的 A*、选择与指令分离、锁步回合缓冲与超时/哈希校验）。**严禁复用其任何红警资源解析代码、美术风格或世界观设定**；所有 Rust 代码均为本项目独立原创实现。
3. **100% 程序化原创视听**：兵种与建筑图标由脚本生成战术 HUD 风格 SVG 并光栅化为 PNG；3D 模型由基础几何体（长方体、圆柱、圆锥、球体）在代码中组合为低多边形现代装备；音效与背景音乐由 DSP 数学公式合成 `.wav`；UI 中文字体为 Noto Sans SC 子集（SIL Open Font License，许可见 `assets/fonts/OFL.txt`）。
4. **原创架空命名**：阵营名为架空战术集群概念——蓝方 **「重装合成旅」**（Heavy Combined Arms Brigade）、橙方 **「无人化分布式集群」**（Unmanned Distributed Swarm）。不使用真实现役国家旗帜、军队徽标或受保护商标涂装。
5. **Git 与远端纪律**：未经用户**明确确认**，绝不执行 `git push`、远端建分支、PR 或 Release。提交信息只用简短英文（如 `feat: rebuild deterministic 3d rts mvp`），严禁写入提示词、操作步骤或对话内容。移动端**绝不生成假 APK/IPA 包**冒充原生安装包。

---

## 2. 架构设计原则

### 2.1 纯模拟核心与表现层彻底解耦（最高架构原则）
- **`src/sim/` + `src/core/` + `src/rules/` 是纯 Rust 确定性模拟库**：不持有 Bevy `Entity`，不读取 `Commands`，不依赖渲染帧率，也不在关键逻辑中使用 `f32`。
- 模拟入口唯一：`SimWorld::step(inputs: &[Vec<Cmd>; 2])`（固定逻辑步进，`TICKS_PER_SEC = 20`）。单机、AI、UDP 局域网帧同步、回放**全部调用同一个入口**。
- **跨平台/跨机器确定性规则**：
  - 位置使用 **64 位整数亚格坐标**（`SUB = 1024` 亚格 = 1 地图格）；距离比较使用**平方距离**；开方使用整数牛顿迭代 `isqrt`。
  - 随机数只用世界内置 `Rng`（Xorshift64*，种子来自 `MatchConfig.seed`），禁用系统熵或 `thread_rng`。
  - 单位、建筑、巡飞弹、投射物全部存放在**按稳定递增 `u32` ID 索引的 Vec 槽位**中，遍历严格按 ID 升序（绝不按 ECS Entity 顺序或 HashMap 顺序迭代）。`Cmd` 引用目标也用 `u32` 对象 ID。
  - 每 100 tick 计算一次全状态 `FNV-1a` 哈希 `state_hash()` 用于联机一致性校验。

### 2.2 网格、占用与寻路（`src/core/`）
- **双层占用表**：`ground_occ`（地面单位占用）与 `air_occ`（空中占用）分离；建筑用多格 `footprint` 标记 `building_at`。地形对地面的通行性（河流不可走、桥梁可走、山脊仅空中可越）独立于空中层。
- **A* 寻路**（`pathfind::find_path`）：
  - 二叉最小堆（`BinaryHeap<Reverse<...>>`）+ 平坦 `g_score` 数组 + 稳定索引 tie-break。
  - `max_expanded` 搜索预算上限，防止密集阵线卡死逻辑帧。
  - **`best_effort` 就近可达兜底**：目标格被单位占满或不可达时，返回「距离目标最近的已探索可达节点」的路径，单位绝不原地死锁。
  - 群体指令用 `formation_offsets` 方阵槽位展开落点；局部微斥力做最终位置分离。
- **战争迷雾**（`core::fog`）：每名玩家一张字节网格，三态 `Unseen(0) / Explored(1) / Visible(2)`，支持侦察脉冲的**临时揭示衰减** `temp_until`。`Unseen` 全黑、`Explored` 只见静态地形不见敌军、`Visible` 完全可见。
  - **反隐与暴露**：隐身单位需处于敌方 `detect_range` 内才显形；单位开火后获得短暂 `reveal_ticks` 反隐暴露窗口。
  - **电力与电磁联动**：电力过载时固定雷达/激光/电子战设施离线且雷达增益失效；被干扰单位视野缩至 30%、反隐失效。

### 2.3 选择模型与指令优先级（`src/input.rs` + `src/rules/orders.rs`）
- **选择是本地表现层状态**：选中列表与编队 `1..=9` 不进锁步网络。
- **只有改变世界状态的 `Cmd`** 才会进入本地指令队列并提交给锁步层。
- **上下文指令优先级**（桌面右键与移动端点按共用 `resolve_context_order`）：
  1. 敌方单位/建筑 → `AttackUnit`（超视距火力单位无自身视野时自动走 BVR 数据链校验）。
  2. 移动修饰键（Ctrl 或触屏「攻击移动」模式）→ `AttackMove`。
  3. 纯炮兵专用对地轰炸按钮/Alt → `AttackGround`。
  4. 默认地面 → `Move`（按方阵展开）。

---

## 3. 现代军事机制与数值设计（`src/rules/` + `src/sim/`）

### 3.1 两大不对称阵营
| 维度 | 重装合成旅（蓝/钢青） | 无人化分布式集群（橙/琥珀） |
| --- | --- | --- |
| 军事思想 | 重型装甲突击 + 远程火力压制 + 分层野战防空 + 伴随电子对抗 | 低成本无人平台规模化 + 巡飞弹/FPV 饱和消耗 + 边缘算力 + 空中电磁压制 |
| 资源倾向 | 高「能源」消耗，重装甲与导弹依赖钢铁与工业产能 | 高「算力」消耗，无人机与巡飞弹大量占用算力与控制链 |
| 招牌防御 | 主战坦克 **APS 主动防护**拦截来袭导弹；激光防空 + 近防炮双层拦截 | 低成本弹幕防空塔 + 激光反蜂群塔，靠廉价平台数量消耗敌方拦截窗口 |

### 3.2 能源 + 算力 双资源系统
- **能源（Energy）**：综合能源站/能源堆、地图**地热能源节点**占领产出与 HQ 基础产出；用于建筑主体与重装甲生产。
- **算力（Compute）**：超算数据站/边缘算力舱、地图**算力数据节点**占领产出与 HQ 产出；用于无人机、巡飞弹、电子战与精确引导装备，也用于电磁压制/侦察脉冲技能。
- **电力负载（发电 / 耗电）**：相控阵雷达、激光防空阵地、电子对抗站、超算站等高耗电设施增加负载。若 `负载 > 发电`（过载限电），生产速度减半，固定激光/电子战/雷达设施离线——逼迫玩家平衡扩张与电网。

### 3.3 五大核心机制实现规范
1. **低空侦察与巡飞弹蜂群**（`Lmr` 状态机）：`Approach(飞向目标区) → Loiter(在目标区盘旋搜索最长 12 秒) → Dive(锁定盘旋半径内最佳目标俯冲引爆)`。单车一次发射 6～8 架；利用防空系统 `reload_ticks` 与单目标锁定数制造**饱和突破**。侦察无人机提供远视野与隐身探测。
2. **激光/近防炮拦截系统**：
   - **激光防空**：瞬时命中（hitscan），优先拦截逼近己方阵地最危险的导弹与巡飞弹，受发射冷却/热容量限制；固定阵地过载限电时停火。
   - **近防炮（CIWS）**：短周期连发弹幕，按确定性概率逐发命中摧毁来袭导弹/巡飞弹/无人机。
   - **坦克 APS**：主战坦克周围 3.5 格内的来袭反坦克导弹/火箭弹自动拦截，消耗 APS 层数（自动回充）。
3. **电子战致盲干扰**：
   - 持续光环：敌方电子战平台对范围内敌军附加 `jam_ticks` → 视野缩至 30%、反隐失效、BVR 数据链中断。
   - 主动技能 **「电磁压制脉冲」**（消耗能源+算力）：区域 EMP，长时间附加 `jam_ticks`，无人机/巡飞弹停机悬停，固定雷达/激光设施瘫痪数秒。3D 画面绘制紫色电磁波纹环。
4. **超视距火力引导（BVR Kill Chain）**：
   - 自行榴弹炮（射程 20）、远程火箭炮（射程 26）远超自身视野（9）。打视野外目标必须获得友方在目标附近的侦察视野：普通前线友军可提供基础诸元，**侦察无人机 / 相控阵雷达站 / 中继塔**提供精确引导（**+25% 伤害与射程**）。
   - 引导源被摧毁或被电子战致盲时，超视距火力立刻失去射击诸元。
   - 每次超视距开火发出 `SimEvent::DataLink` 事件，3D 战场绘制「射手 ↔ 引导源 → 目标」的战术数据链光线。
5. **能源 + 算力地图博弈**：地热与算力节点分布在河道桥头、走廊要冲，争夺节点必须结合侦察、反隐、干扰和远程火力。

### 3.4 单位状态机（`Order`）
`Idle` | `Move { waypoints, goal, attack_move }` | `AttackUnit { target_id, pursue }` | `AttackGround { x, z }` | `Hold`。
计时字段：`reload_ticks`、`heat_ticks`、`jam_ticks`、`emp_ticks`、`reveal_ticks`、`aps_charges`。

---

## 4. 模块拆解与代码目录

| 模块 | 文件 | 职责 | 验收标准 |
| --- | --- | --- | --- |
| **M1 核心引擎与寻路** | `src/core/{mod,grid,pathfind,fog}.rs`, `src/rules/orders.rs`, `src/input.rs` | 整数亚格数学/PRNG/哈希、双层占用与多格地基、带预算 A* 与 best-effort、方阵展开、三态迷雾+临时揭示、本地选择与编队、框选与优先级指令、鼠标键鼠+触屏统一输入 | 寻路绕河走桥、不可达 best-effort、迷雾与电力/干扰衰减单测通过 |
| **M2 现代战争数值与状态机** | `src/rules/defs.rs`, `src/sim/{mod,combat,ai}.rs` | 双阵营各 9 建筑 + 10 单位数值表、能源+算力+电力负载、生产队列、MCV 展开与建筑放置、投射物/激光/近防/APS 拦截、巡飞弹盘旋俯冲、EW/EMP、BVR 数据链、遭遇战 AI | 五大机制与双资源各有独立单测验证因果；AI 可自主建基地、侦察与进攻 |
| **M3 程序化美术与音效生成器** | `tools/generate_tactical_icons.py`, `tools/generate_audio_dsp.py`, `tools/generate_models_glb.py`, `src/view/{mod,models}.rs` | 生成战术 HUD SVG 图标并光栅化为 PNG；导出低多边形 `.glb` 装备模型；DSP 合成全部原创 `.wav` 音效与 BGM；运行时几何体拼装 3D 模型（旋转炮塔/旋翼/雷达阵面）+ 光照阴影地形迷雾与特效 | 零外部游戏素材；脚本一键重生成；实机 3D 画面装备轮廓清晰、特效与迷雾正确 |
| **M4 局域网联机模块** | `src/net/mod.rs` | 非阻塞 UDP、广播发现、大厅与配置同步、星型中继、延迟输入 `INPUT_DELAY` 锁步、`try_consume_turn` 缓冲、丢包窗口补发、100 tick 哈希校验 | 30% 人为丢包下仍能推进且两端 hash 一致；本机双进程 LAN tick/hash 完全一致 |

---

## 5. 跨平台原生与双输入适配（M5）

- **桌面（Windows / macOS / Linux）**：
  - 左键点选 / 左键拖框选（Shift 加选、双击选同类），右键上下文指令，中键拖动或边缘平移，滚轮缩放，Q/E 旋转视角。
  - 键盘：WASD/方向键移屏，`1..9` 选编队、`Ctrl+1..9` 存编队，`S` 停止、`A` 攻击移动、`D` 展开基地车、`Space` 回基地、`Esc` 取消/菜单。
- **移动端（Android / iOS）触控 + 外接键鼠双适配**：
  - 同时监听 `MouseButton`/`KeyCode`（外接键鼠在移动端即插即用）与 `Touches` 触控事件。
  - 触控：**单指轻点**＝选择或按上下文下达指令（选中部队时点地面移动、点敌人攻击），**单指按住拖动**＝平移镜头，**双指捏合**＝缩放（双指拖动同时平移）；底部常驻战术指令按钮（攻击移动/停止/驻守/展开/全选），所有按钮同时支持触控点击。
  - 入口：`src/lib.rs` 用 `#[bevy::prelude::bevy_main] pub fn main()` 生成 Android `android_main`，`src/main.rs` 调用 `modern_rts::run()`（配 `android-native-activity` 与 `android/` 原生 `NativeActivity` Gradle 工程）；iOS 由 `lib.rs` 暴露 `#[unsafe(no_mangle)] pub extern "C" fn iron_frontier_ios_main()`（`src/lib.rs` 中 `#[bevy_main] pub fn main()` 自动生成 Android `android_main`） 供原生壳链接 `staticlib` 调用。
- **CI（`.github/workflows/build-all-platforms.yml`）**：桌面四目标真二进制 + macOS `.app` zip + Android `cargo-ndk` 与 Gradle `assembleDebug` 真 APK + iOS 真 `staticlib` 与 `xcodebuild` 未签名 `.app`（明确标注未签名，真机安装需证书重签，绝不把库文件改名伪装 IPA）。

---

## 6. 常用构建、测试与资产命令

本机离线环境：`export PATH="$HOME/.cargo/bin:$PATH"`，cargo 一律加 `--offline`，不新增本地缓存没有的 crate。

```bash
cargo test --offline                                  # 全部核心与联机单元测试
cargo build --release --offline                       # release 构建
SKIP_BUILD=1 OUT_ZIP=/abs/out.zip bash tools/package_macos.sh  # macOS 双击 .app 包

python3 tools/generate_tactical_icons.py               # SVG 战术图标 + PNG
python3 tools/generate_audio_dsp.py                    # DSP 音效与 BGM (.wav)
python3 tools/generate_models_glb.py                   # 几何组合低多边形 .glb 模型
```

开发自验环境变量：
- `RTS_CONFIG_DIR=/tmp/xxx`：隔离配置目录，不污染真实用户配置。
- `RTS_AUTOSTART=1|host|join`：跳过主菜单直接进入单机/主机/客户端。
- `RTS_DEMO=base|combat|strike`：自动部署演示基地与桥口会战编队（配合 `RTS_CAM_X/Y/ZOOM`）。
- `RTS_SCREENSHOT=/abs/a.png RTS_SCREENSHOT_DELAY=8 RTS_SCREENSHOT_EXIT_MS=3000`：自动截图并退出。

---

## 7. 里程碑规划

- **当前阶段：MVP（最小可玩原型）** — 3D 低多边形战场完整可玩、双阵营各具经济链与五大核心机制、AI 遭遇战、本机 UDP 帧同步双人联机、原创图标与合成音效、桌面三平台 + 移动端双平台构建管线与触控键鼠双适配。
- **Alpha**：更多地图模板、进阶科技树、回放播放器 UI、移动端安全区与画质档位精调。
- **移动端真机交付说明**：仓库 CI 负责真实交叉编译与未签名验证包产出；上架或装机需开发者证书签名并在 iOS/Android 真机实测帧率与触控。
