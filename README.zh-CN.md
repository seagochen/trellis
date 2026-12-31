# Trellis

[English](README.md) | **简体中文**

Trellis 是基于 [egui](https://github.com/emilk/egui) 的桌面应用框架：一套外观、一套组件、一套图标、一套程序外壳，由建在它上面的所有程序共用。这些程序的颜色、尺寸、字号、按钮图标和窗口外壳都来自这里，产品只提供页面内容、业务数据、文案、应用 logo 与插画，以及菜单和命令的具体条目。连接管理和密钥信任决策留给应用。

应用只依赖入口包 `trellis`。默认关闭全部功能，按需启用下表中的同名 feature（实时画面的 GPU 来源另有 feature `live-wgpu`）。

| 模块 | 用途 |
|---|---|
| i18n | 八种语言的 Fluent 文案与回退、进程唯一的语言状态、系统 locale、按英文宽度选写法、语言包检查 |
| fonts | 系统字体查找、CJK 字体排序和基线；文件经程序传入的来源读取（`LocalFiles` 读本机磁盘，每个文件每个进程只读一次） |
| winframe | 窗口与系统的接口：自绘标题栏下保留的 Windows 原生窗口框架与命中测试（每个进程一个窗口，即第一个接管的窗口）、窗口背后的系统材质（Mica、Acrylic、vibrancy），以及系统关于窗口外观的设置（高对比、减少透明度） |
| egui | 统一外观 `look`（深浅两套色板，各有实色/玻璃两种材质与标准/高对比两种对比度；间距/圆角/高度/字号刻度）、组件（controls、feedback、dialog、text、nav、layout、data、canvas、shortcuts、history）、唯一一套图标 `icons`、程序外壳 `shell`（标题栏、菜单栏、命令中心、工作台骨架、分栏、欢迎页、偏好窗口）、主机密钥对话框，以及供各仓库测试调用的源码约定检查 `conventions` |
| egui · live | 带状态的实时画面：任意线程把 CPU 帧放进只留最新一帧的槽位，或（feature `live-wgpu`）由程序自己的渲染器画进 wgpu 目标纹理、不经拷贝显示；2D 模式在画布上平移缩放，3D 模式把指针、滚轮和按键交给程序的相机。解码与拉流归程序 |
| markdown | Markdown 渲染：表格、代码块、公式、Mermaid 流程图，宿主注入打开链接与代码着色 |
| files | 不阻塞窗口的系统文件对话框 |
| chart | 参考 seaborn 的统计与声明式映射、用 egui painter 自绘的统计图表：列式数据 `Frame`；十一种图（scatter、line、hist、kde、ecdf、bar、count、box、violin、heatmap、reg），hue/size/style 语义、图例、悬停提示、缩放平移、表格视图；实时数据（`Frame::push_row` 与 `Frame::set_max_rows` 的滚动窗口、`Chart::revision`、`Chart::follow_x` 跟随）；数值图像：范围选择控件 `RangePicker`，显示范围与色图取自 `colormap` 模块。只有一个 y 轴。开启时连带开启 `colormap` |
| colormap | 图表与数值图像共用的显示范围（自动、百分位、手动，附数值直方图）和色图（grayscale、viridis、inferno、turbo、jet、ironbow、hot）：取样、反转、色条、范围外与无效值的颜色、数值在范围上的位置。只是数字的纯函数，不依赖 egui 或任何 crate，没有界面的程序（图像库、渲染器）也能用，颜色与图表完全一致 |
| annotate | 画布上的形状编辑：多边形、四边形、正/旋转矩形、点及其命中测试与手柄；放置与编辑它们的工具。数据与撤销历史由程序持有。像素编辑（mask、画笔）由程序在 `canvas` 与 `texture` 之上自建：这两个模块的文档说明画布在哪里、怎么读取指针、怎么绘制与上传像素 |

外观的颜色和尺寸只来自 `look`。控件（按钮、输入框、导航等）不接收颜色或圆角。基础绘制函数（文字、图标、边框、标签与 chip、树行与标签页的图标色）也不接收 `Color32`，只接收“颜色画成什么”：`look::Ink`（文字、图标、chip 的色相）、`look::Fill`（文字下面的底色）或 `look::Edge`（框的边），取值是色板槽位、语气色、程序在配色 schema 里声明的颜色或数据色。程序自己的界面色（例如品牌色）在 schema 里声明一次：一个用 `include_str!` 嵌入的小 TOML 文件，每个颜色写明用途（`text`、`fill`、`border` 或 `data`）和浅色、深色取值（玻璃和高对比可省略，按规则推导）；`Scheme::parse` 在启动时按与内置色板相同的对比度契约校验，返回全部错误，每条带颜色名和主题名；`Scheme::require` 检查程序用到的颜色都已声明；`Scheme::install` 安装后，这些颜色随主题一起变化。schema 也可以覆盖色板的任意槽位（例如把 accent 换成品牌色），前提是覆盖后每个主题的整套色板仍通过契约。图表绘图区是单独的槽位 `plot`，在所有主题下都不透明：覆盖 surface 不影响图表，覆盖 plot 时系列色、Other 灰、轴线和网格在其上仍须达到对比度要求。程序运行时由数据给出的颜色（色图算出的颜色、标注或 chip 的类别色）以 `look::ClassColour` 传入，经 `look::data_colour` 进入，作为文字或图标颜色时写 `Ink::Data`。egui 自己的 `Painter` 和 `RichText::color` 仍可传任意颜色：这一层靠 `conventions` 推荐的 `clippy.toml` 列表拦截按数值造颜色、conventions 拦截具名颜色，其余靠评审；程序要把颜色交给它们时，用 `Ink::resolve` 从 look 取。通用词以 `trellis-` 为前缀放在 `crates/trellis-egui/locales/`。

## 主题

主题有三个维度：

- **深浅**：egui 自己的浅色/深色主题，程序不指定时跟随系统；
- **材质**：实色，或玻璃（`Material::Glass`）：页面、表面和弱底色半透明，透出系统的窗口材质；画布、代码、图表绘图区、日志、输入框、菜单和对话框始终不透明；
- **对比度**：标准（正文至少 7:1，次要文字和一切当文字用的墨色——语气色、强调色、chip 文字——在其实际所在的底色上至少 4.5:1，玻璃按任意桌面计；控件边界至少 3:1），或高对比（`Contrast::High`）：所有文字对背景至少 7:1，边框至少 3:1，边框和焦点框加粗，状态不只靠颜色区分。禁用意味着不可操作，不意味着不可阅读：标准和玻璃主题下，禁用控件只淡化一次（WCAG 对不可用控件不设对比度下限）；高对比下不淡化，禁用控件用专用颜色，对背景至少 7:1，并加颜色以外的标记（虚线边或下划线、倾斜文字、菜单项行尾 ⊘），不是控件的文字保持原墨色。高对比时忽略玻璃。

程序用 `Look { material, contrast }.install(ctx)` 装入主题；`Look::STANDARD.install(ctx)` 即实色、标准对比度。`Look::with_system` 合并系统的设置（用 `trellis::winframe::system_look` 读取），窗口没拿到系统材质时退回实色。`Scheme::install` 把程序的配色 schema 加到每个主题上：它声明的颜色，以及它覆盖的色板槽位，六个主题都经过校验；画廊的 look 页有演示，并可开关一套品牌配色。

面向平板布局的程序，在安装外观时一并调用 `Density::Touch.install(ctx)`：行、标签、按钮和输入框的高度都不低于 44 点，原本只在指针悬停时出现的操作始终显示，窄窗口里侧栏盖住正文区而不是把它挤窄，文字可以用手指滚动、选择、复制和粘贴。不调用时（`Density::Pointer`），所有尺寸保持不变。

| 平台 | 玻璃材质 | 系统高对比 | 系统减少透明度 |
|---|---|---|---|
| Windows | Windows 11 用 Mica，否则 Acrylic（Windows 10 1809 起） | 读取 | 读取（透明效果开关） |
| macOS | vibrancy | 读取（“增强对比度”） | 读取 |
| Linux | 无，玻璃退回实色 | 不读取 | 不读取 |

macOS 的实现已在 macOS 虚拟机上验证，尚未在真机上验证。

## 使用

```toml
[dependencies]
trellis = { git = "https://github.com/seagochen/trellis", tag = "v0.0.2", features = ["egui", "i18n"] }
```

程序自己的颜色写在代码旁的 `colours.toml` 里，绘制时按名字引用：

```rust
use trellis::egui::look::{self, Handle, Ink, Scheme, TextColour};

const BRAND: TextColour = TextColour::named("brand");

fn start(ctx: &egui::Context) -> Result<(), look::SchemeErrors> {
    let scheme = Scheme::parse(include_str!("colours.toml"))?;
    scheme.require(&[Handle::from(BRAND)])?;
    scheme.install(ctx);
    Ok(())
}
// 绘制处：trellis::egui::icons::paint(painter, rect, icon, Ink::Custom(BRAND))。
```

## 画廊

`examples/gallery`（包名 `trellis-gallery`）按分区展示全部组件、外壳和 131 个图标，可在标题栏切换深浅主题、材质、对比度和八种语言：

```sh
cargo run -p trellis-gallery
```

不开窗口、把每个分区按深浅主题各写成一张 PNG（egui_kittest 的 wgpu 渲染，软件渲染器也可）：

```sh
cargo run -p trellis-gallery -- --shots <目录> [--only <分区名>] [--themes all|<主题>,…]
```

默认只出浅色和深色；`--themes all` 另出 `glass-light`、`glass-dark`、`contrast-light`、`contrast-dark`。

下面的截图就是这样生成的，放在 [`docs/screenshots/`](docs/screenshots/)，点开看原图。截图更新后用 256 色调色板重新压缩再提交，文字看不出差别，体积约为原图的四分之一。

| 分区 | 浅色 | 深色 |
|---|---|---|
| `look`<br>两套色板、色调、配色 schema、字体、间距与圆角刻度、高度 | <a href="docs/screenshots/01-look-light.png"><img src="docs/screenshots/01-look-light.png" width="360" alt="look, 浅色"></a> | <a href="docs/screenshots/01-look-dark.png"><img src="docs/screenshots/01-look-dark.png" width="360" alt="look, 深色"></a> |
| `controls`<br>按钮、工具按钮、输入框、chip、开关、滑块、选择 | <a href="docs/screenshots/02-controls-light.png"><img src="docs/screenshots/02-controls-light.png" width="360" alt="controls, 浅色"></a> | <a href="docs/screenshots/02-controls-dark.png"><img src="docs/screenshots/02-controls-dark.png" width="360" alt="controls, 深色"></a> |
| `feedback`<br>横幅、提示框、toast、通知 | <a href="docs/screenshots/03-feedback-light.png"><img src="docs/screenshots/03-feedback-light.png" width="360" alt="feedback, 浅色"></a> | <a href="docs/screenshots/03-feedback-dark.png"><img src="docs/screenshots/03-feedback-dark.png" width="360" alt="feedback, 深色"></a> |
| `dialog`<br>对话框构建器、宽度与种类、确认框 | <a href="docs/screenshots/04-dialog-light.png"><img src="docs/screenshots/04-dialog-light.png" width="360" alt="dialog, 浅色"></a> | <a href="docs/screenshots/04-dialog-dark.png"><img src="docs/screenshots/04-dialog-dark.png" width="360" alt="dialog, 深色"></a> |
| `text`<br>中文换行规则、截断名称、按英文宽度选写法 | <a href="docs/screenshots/05-text-light.png"><img src="docs/screenshots/05-text-light.png" width="360" alt="text, 浅色"></a> | <a href="docs/screenshots/05-text-dark.png"><img src="docs/screenshots/05-text-dark.png" width="360" alt="text, 深色"></a> |
| `nav`<br>标签页、分段、步骤、导航与树行、菜单 | <a href="docs/screenshots/06-nav-light.png"><img src="docs/screenshots/06-nav-light.png" width="360" alt="nav, 浅色"></a> | <a href="docs/screenshots/06-nav-dark.png"><img src="docs/screenshots/06-nav-dark.png" width="360" alt="nav, 深色"></a> |
| `layout`<br>标题、卡片、网格、看板、浮层、分栏、空状态 | <a href="docs/screenshots/07-layout-light.png"><img src="docs/screenshots/07-layout-light.png" width="360" alt="layout, 浅色"></a> | <a href="docs/screenshots/07-layout-dark.png"><img src="docs/screenshots/07-layout-dark.png" width="360" alt="layout, 深色"></a> |
| `history`<br>有上限的撤销与重做 | <a href="docs/screenshots/08-history-light.png"><img src="docs/screenshots/08-history-light.png" width="360" alt="history, 浅色"></a> | <a href="docs/screenshots/08-history-dark.png"><img src="docs/screenshots/08-history-dark.png" width="360" alt="history, 深色"></a> |
| `data`<br>只绘制可见行、数据表、快速选择 | <a href="docs/screenshots/09-data-light.png"><img src="docs/screenshots/09-data-light.png" width="360" alt="data, 浅色"></a> | <a href="docs/screenshots/09-data-dark.png"><img src="docs/screenshots/09-data-dark.png" width="360" alt="data, 深色"></a> |
| `canvas`<br>原大与填满两种适配、缩放按钮 | <a href="docs/screenshots/10-canvas-light.png"><img src="docs/screenshots/10-canvas-light.png" width="360" alt="canvas, 浅色"></a> | <a href="docs/screenshots/10-canvas-dark.png"><img src="docs/screenshots/10-canvas-dark.png" width="360" alt="canvas, 深色"></a> |
| `shortcuts`<br>组合键、键帽、绑定表、快捷键速查 | <a href="docs/screenshots/11-shortcuts-light.png"><img src="docs/screenshots/11-shortcuts-light.png" width="360" alt="shortcuts, 浅色"></a> | <a href="docs/screenshots/11-shortcuts-dark.png"><img src="docs/screenshots/11-shortcuts-dark.png" width="360" alt="shortcuts, 深色"></a> |
| `shell`<br>标题栏、菜单栏、命令中心、工作台、欢迎页、偏好窗口 | <a href="docs/screenshots/12-shell-light.png"><img src="docs/screenshots/12-shell-light.png" width="360" alt="shell, 浅色"></a> | <a href="docs/screenshots/12-shell-dark.png"><img src="docs/screenshots/12-shell-dark.png" width="360" alt="shell, 深色"></a> |
| `markdown`<br>块、表格、代码、公式、Mermaid 流程图 | <a href="docs/screenshots/13-markdown-light.png"><img src="docs/screenshots/13-markdown-light.png" width="360" alt="markdown, 浅色"></a> | <a href="docs/screenshots/13-markdown-dark.png"><img src="docs/screenshots/13-markdown-dark.png" width="360" alt="markdown, 深色"></a> |
| `files`<br>不阻塞窗口的系统文件对话框 | <a href="docs/screenshots/14-files-light.png"><img src="docs/screenshots/14-files-light.png" width="360" alt="files, 浅色"></a> | <a href="docs/screenshots/14-files-dark.png"><img src="docs/screenshots/14-files-dark.png" width="360" alt="files, 深色"></a> |
| `icons`<br>131 个图标，四种尺寸与三种状态 | <a href="docs/screenshots/15-icons-light.png"><img src="docs/screenshots/15-icons-light.png" width="360" alt="icons, 浅色"></a> | <a href="docs/screenshots/15-icons-dark.png"><img src="docs/screenshots/15-icons-dark.png" width="360" alt="icons, 深色"></a> |
| `chart`<br>各类图表、色图、范围选择控件、实时曲线 | <a href="docs/screenshots/16-chart-light.png"><img src="docs/screenshots/16-chart-light.png" width="360" alt="chart, 浅色"></a> | <a href="docs/screenshots/16-chart-dark.png"><img src="docs/screenshots/16-chart-dark.png" width="360" alt="chart, 深色"></a> |
| `live`<br>画布上的 CPU 帧、wgpu 场景、状态与帧率 | <a href="docs/screenshots/17-live-light.png"><img src="docs/screenshots/17-live-light.png" width="360" alt="live, 浅色"></a> | <a href="docs/screenshots/17-live-dark.png"><img src="docs/screenshots/17-live-dark.png" width="360" alt="live, 深色"></a> |
| `annotate`<br>画布上的多边形、矩形与手柄，基于 canvas 与 texture 的像素画笔 | <a href="docs/screenshots/18-annotate-light.png"><img src="docs/screenshots/18-annotate-light.png" width="360" alt="annotate, 浅色"></a> | <a href="docs/screenshots/18-annotate-dark.png"><img src="docs/screenshots/18-annotate-dark.png" width="360" alt="annotate, 深色"></a> |

`controls` 分区的六种主题：

| | 浅色 | 深色 |
|---|---|---|
| 实色 | <a href="docs/screenshots/02-controls-light.png"><img src="docs/screenshots/02-controls-light.png" width="360" alt="controls, 浅色"></a> | <a href="docs/screenshots/02-controls-dark.png"><img src="docs/screenshots/02-controls-dark.png" width="360" alt="controls, 深色"></a> |
| 玻璃 | <a href="docs/screenshots/02-controls-glass-light.png"><img src="docs/screenshots/02-controls-glass-light.png" width="360" alt="controls, 玻璃浅色"></a> | <a href="docs/screenshots/02-controls-glass-dark.png"><img src="docs/screenshots/02-controls-glass-dark.png" width="360" alt="controls, 玻璃深色"></a> |
| 高对比 | <a href="docs/screenshots/02-controls-contrast-light.png"><img src="docs/screenshots/02-controls-contrast-light.png" width="360" alt="controls, 高对比浅色"></a> | <a href="docs/screenshots/02-controls-contrast-dark.png"><img src="docs/screenshots/02-controls-contrast-dark.png" width="360" alt="controls, 高对比深色"></a> |

玻璃截图画在画廊代替桌面绘制的柔和背景上。

## 开发

开发约定和提交前要运行的检查见 [AGENTS.md](AGENTS.md)。

## 第三方数据

`crates/trellis-colormap/src/tables.rs` 中的色图数据来源：

- turbo：Copyright 2019 Google LLC，Apache License 2.0；
- viridis、inferno：Nathaniel J. Smith、Stéfan van der Walt、Eric Firing，CC0；
- jet、hot：matplotlib 的分段色图数据，Copyright (c) 2012- Matplotlib Development Team，matplotlib 许可证。

许可证全文与对数据所做修改的说明见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)；`crates/trellis-colormap/tools/generate_tables.py` 可重新生成色表。

## 许可证

Trellis 采用 [PolyForm Small Business License 1.0.0](LICENSE.md)。简单说：员工和合同工合计少于 100 人、上一纳税年度收入低于 100 万美元（2019 年币值，按通胀调整）的公司，可以为自身业务使用、修改和分发；规模更大的公司不在许可范围内，需要另行向作者取得许可。以许可证原文为准。
