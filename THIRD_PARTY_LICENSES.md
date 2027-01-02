# 第三方资源许可证清单（Third-Party Licenses）

本仓库所有图标、3D 模型、地形贴图、特效贴图、音效与配乐均由 `tools/` 下的脚本 **100% 程序化原创生成**（见下表后「原创程序化生成资源」说明），不包含任何商业游戏资源。

下表记录 `assets/` 目录中**非程序化生成**的外部资源；`tools/check_licenses.py` 会在 CI 中校验该清单与实际文件一致。

| 文件路径 | 来源 URL | 作者 | 许可证 | 日期 | 再分发限制 |
|---|---|---|---|---|---|
| `assets/fonts/ui_regular.otf` | https://github.com/notofonts/noto-cjk | Google LLC（Noto CJK 项目） | SIL Open Font License 1.1 | 2026-12-29 | 允许自由使用、修改与再分发（含商用）；不得单独出售字体本身；须随附 `assets/fonts/OFL.txt` |
| `assets/fonts/ui_bold.otf` | https://github.com/notofonts/noto-cjk | Google LLC（Noto CJK 项目） | SIL Open Font License 1.1 | 2026-12-29 | 同上；须随附 `assets/fonts/OFL.txt` |
| `assets/fonts/OFL.txt` | https://openfontlicense.org | SIL International | SIL Open Font License 1.1 全文 | 2026-12-29 | 许可证原文，须随字体一同分发，不得移除 |

## 原创程序化生成资源（非第三方）

以下目录中的文件全部由本仓库脚本生成，无外部素材输入，版权归本项目所有：

| 目录 | 生成脚本 | 说明 |
|---|---|---|
| `assets/icons/`（含 `svg/`） | `tools/generate_tactical_icons.py` | 战术线框图标与 ProxyForce 沙漠黄喷漆风 `px_*` 图标 |
| `assets/ui/icons/` | `tools/generate_industry_icons.py` | 早期工业风界面图标（纯标准库绘制） |
| `assets/models/glb/` | `tools/generate_models_glb.py` | 早期低多边形 GLB 模型（纯几何体拼装） |
| `assets/models/units/`、`assets/models/buildings/` | `tools/generate_faction_models.py` | 三阵营 62 个详细军事装备 GLB 模型（坦克/步战车/自行火炮/火箭炮/无人机/武装皮卡/步兵武器组/基地设施，纯几何体拼装） |
| `assets/audio/` | `tools/generate_audio_dsp.py` | DSP 合成音效与 BGM |
| `assets/fx/` | `tools/generate_art.py` | 爆炸与弹道特效贴图 |
| `assets/terrain/` | `tools/generate_terrain.py` | 小地图与地形预览图 |
| `assets/textures/terrain/` | `tools/generate_terrain_textures.py` | 程序化地形材质贴图（噪声 + 调色板） |
| `assets/brand/` | `tools/generate_tactical_icons.py` / 打包脚本 | 由原创图标衍生的应用图标与徽标 |

## 新增外部资源流程

1. 仅接受 **CC0 / 公有领域 / 明确允许再分发** 的素材（如 Kenney、Quaternius 的 CC0 资产包）。
2. 下载后在 `tools/fetch_cc0_models.py` 中登记来源，并在上表补充对应行（文件路径、来源 URL、作者、许可证、获取日期、再分发限制）。
3. 运行 `python3 tools/check_licenses.py` 确认校验通过后再提交。
