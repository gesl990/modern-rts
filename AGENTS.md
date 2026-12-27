# AGENTS.md - 现代无人化战争 RTS（Rust + Bevy）多智能体协作规范

## 1. 核心架构与技术约束（所有智能体必须遵守）

- **引擎与语言**：纯 Rust + Bevy（推荐 `0.15` 或最新稳定版），100% 原生跨平台代码，**严禁使用任何平台专属原生 API**（如 `winapi`、`cocoa`、`jni` 直接调用），所有系统交互必须通过 Bevy 插件抽象层。
- **确定性数学计算**：所有影响战斗结果、寻路、雷达探测、拦截弹道的计算（`src/sim/` 与 `src/combat/`），**必须使用定点数库 `fixed`（如 `I32F32`）**，严禁使用原生 `f32`/`f64` 浮点运算，确保 Windows / macOS / Linux / Android / iOS 跨平台联机帧同步零误差（Zero Desync）。
- **GPU 硬件加速**：所有战场单位、无人机蜂群、导弹轨迹必须采用 Bevy 的 2D 批量渲染 / GPU 实例化渲染管线，严禁在 CPU 端进行逐像素软件绘制。
- **强制编译自检闭环**：任何子智能体修改代码后，**必须自动运行 `cargo check` 和 `cargo test`**，确保零错误、零警告后才允许提交代码或向主智能体汇报。

---

## 2. 子智能体目录隔离与分工边界（防止 Git 合并冲突）

主智能体（Captain）在派发并行任务时，必须严格限制每个子智能体的文件写入权限，严禁跨目录修改：

- **共享契约层 (`src/shared/`)** —— *仅限主智能体修改，子智能体只读*
  - `components.rs`：全军通用 ECS 组件（`PositionFixed`、`Health`、`TeamId`、`StealthSignature` 隐身特征值、`ComputeCost` 算力占用）。
  - `events.rs`：跨模块通信事件（`FireLoiteringMunitionEvent` 发射巡飞弹、`RadarDetectedEvent` 雷达发现目标、`JammingActiveEvent` 电子干扰生效）。
  - `resources.rs`：全局资源（`FactionResources` 能源与算力池、`GameTick` 固定时间步长计数器）。

- **子智能体 1：底层模拟与流场寻路 (`src/sim/`)**
  - **职责**：基于定点数实现大地图网格、流场寻路（Flow Field）、单位避障与地形阻挡。
  - **导出接口**：`SimPlugin`（注册到 Bevy `FixedUpdate` 调度阶段）。

- **子智能体 2：现代武器与电子战系统 (`src/combat/`)**
  - **职责**：侦察无人机视野与战争迷雾、巡飞弹蜂群自主索敌与俯冲攻击、近防炮/防空导弹提前量拦截算法、电子干扰机致盲半径计算。
  - **导出接口**：`CombatPlugin`（读取 `src/shared/` 事件并更新单位状态）。

- **子智能体 3：现代战术风格 GPU 渲染 (`src/render/`)**
  - **职责**：将 `PositionFixed` 转换为屏幕渲染坐标 `Transform`，绘制现代指挥室风格矢量战术符号、地形等高线、雷达扫描波纹、发光弹道轨迹与爆炸粒子特效。
  - **导出接口**：`RenderPlugin`（仅读取模拟层数据，严禁在渲染层修改战斗数值）。

- **子智能体 4：全平台原生输入与 UI 界面 (`src/ui/`)**
  - **职责**：自适应桌面端（键鼠框选、滚轮缩放）与移动端（单指点选、双指捏合缩放、虚拟战术侧边栏），展示能源/算力条、无人战车模块化生产队列与战术小地图。
  - **导出接口**：`UiPlugin`。

---

## 3. 代码提交与交接规范

1. **模块化插件注册**：`src/main.rs` 仅负责初始化 Bevy `App` 并挂载 `SimPlugin`、`CombatPlugin`、`RenderPlugin`、`UiPlugin`。
2. **禁止占位符偷懒**：不得留下 `todo!()` 或 `unimplemented!()` 导致其他子智能体运行崩溃。
3. **自包含单元测试**：`src/sim/` 与 `src/combat/` 下的核心算法（如导弹拦截命中判定、流场向量生成）必须附带 `#[cfg(test)]` 单元测试。
