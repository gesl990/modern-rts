# 基地河谷视觉样板

打开 `industrial-valley.html` 可查看离线交互样板。场景支持拖动、缩放、小地图定位和演示建设队列。样板使用原创程序生成场景与图标。

样板用于展示美术方向。建设操作和场景缩放属于网页演示，游戏中的实时视图、地图和建造逻辑由 Rust 程序独立实现。

`industrial-valley.png` 为场景图。可使用 `tools/render_industrial_preview.py` 重新生成，脚本需要 NumPy。`tools/generate_industry_icons.py` 使用 Python 标准库生成新增工业设施图标。
