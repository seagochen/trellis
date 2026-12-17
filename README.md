# Trellis

Trellis 为 Crescent 和 AnnotaryCat 提供共享桌面组件。代码来自 seagochen/homology 的 d44b466。组件库独立构建，连接管理和密钥信任决策留给应用。

应用只依赖入口包 `trellis`。默认关闭全部功能，按需启用下表中的同名 feature。

| 模块 | 用途 |
|---|---|
| i18n | 八种语言的 Fluent 文案、回退和进程语言状态 |
| fonts | 系统字体查找、CJK 字体排序和基线 |
| winframe | Windows 原生窗口框架和命中测试 |
| egui | 主题、字体安装、标题栏、图标、语义按钮、标签、表单输入、卡片、提示条、空状态、分页、弹窗和主机密钥对话框 |

嵌入编辑器时，应用和编辑器应使用同一 Git URL 和同一提交。用 `cargo tree -d` 检查重复依赖，避免语言状态和主题类型分裂。

本地验证步骤见 [AGENTS.md](AGENTS.md)。
