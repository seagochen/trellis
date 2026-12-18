# design-product-icons：Trellis 项目规则

本文件覆盖通用的 `design-product-icons` 技能，适用于 Trellis 以及所有建在 Trellis 上的程序。两边冲突时以本文件为准。产品仓库不另写覆盖文件，统一指向这里。

## 产品与范围

- 图标只有一套，归 Trellis 所有：`crates/trellis-egui/icons/*.svg`，由 `trellis_egui::icons::Icon` 枚举列出（产品经 `trellis::egui::icons::Icon` 使用）。
- 产品仓库里只留应用 logo 和插画（例如产品的 `assets/illustrations/`），二者不是图标，不受本规则约束，也不进图标集。
- 不设「产品注册图形」的入口：产品要新图标，就在 Trellis 里加一个按语义命名的图标。

## 命名与目录

- 文件名 = 图标名 = 它画的东西或表示的动作，kebab-case，例如 `trash`、`zoom-in`、`bounding-box`；不按页面位置命名，也不按产品分目录。
- 含义相同的只留一个名字（例如「关闭面板」「关闭窗口」都用 `close`）。新增前先在 `Icon::ALL` 里找能复用的。
- 枚举在 `crates/trellis-egui/src/icons/mod.rs` 的 `icons!` 列表中按语义分组：控件字形、窗口按钮、常用动作、查找替换、运行调试与播放、版本控制、连接、状态、事物、文件、代码符号、工作台部件、标注任务、图片工具。新图标放进含义相符的组。
- 含义相近但确有区别的各自命名，并画得能一眼分开：例如 `source-control`（视图）与 `branch`（分支）、`step-forward`（播放条下一帧）与 `continue`（调试继续）、`discard`（丢弃改动）与 `undo`、`pull` 与 `import`。

## 几何规格

- `viewBox="0 0 24 24"`，根元素写 `fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"`；所有描边宽度都是 1.8。
- 主体落在约 3–21 的范围内；同一组图标的视觉重量、圆角和留白保持一致。
- 线稿为主。小面积填充只用于状态或很小的点（`more` 的三个点、`dot`、工具的顶点），用 `fill="#FFFFFF" stroke="none"`；需要浅填充时用 `fill-opacity`。
- 只允许 `svg`、`g`、`path`、`circle`、`ellipse`、`rect`、`line`、`polyline`、`polygon` 元素；不得有 `<text>`、`<image>`、`href`、`url(`、`style`、外部链接、非 ASCII 字符（含 emoji）。唯一允许的颜色是 `#FFFFFF`（和 `none`）。
- 深度副本不写进 SVG：由 `icons::paint` 统一绘制。边长 ≥ `look::ICON_DEPTH_MIN`（24）时，先在右下偏移 `look::ICON_DEPTH_SHIFT`（网格的 1.2 个单位）处画一份 `look::icon_depth(ink)` 的浅色副本，再画主体；16 px 等小尺寸不画，以免线稿发糊。

## egui 中的对应关系

| 通用技能（Web） | Trellis / egui |
|---|---|
| `currentColor` | SVG 只用白色，绘制时用 `tint` 整体着色（`icons::paint(painter, rect, icon, ink)`），颜色取自 `look::Palette` |
| 共享 sprite + 图标组件 | `Icon` 枚举 + `include_bytes!` 内嵌；`icons::paint` 画在任意 `Painter` 上，`icons::image(icon, size, ink)` 作为控件加入布局 |
| 阴影 token | `look::icon_depth`、`ICON_DEPTH_SHIFT`、`ICON_DEPTH_MIN` |
| hover / active / disabled 状态 | 控件按状态选 ink（`Palette` 中的 text、text_muted、accent 等），同一个 SVG |
| `aria-label` | accesskit 名称：图标控件（`icon_action`、`tool_button`、`icon_button`、`close_action`、`more_action`、`dismiss_button`、`refresh`、`nav_item`、标题栏窗口按钮等）都要求传 `label`，经 `WidgetInfo::labeled` 写入 |
| `aria-hidden` 装饰图标 | `icons::paint` 不建 accesskit 节点；`icons::image` 默认不建节点，只有调用 `.label(text)` 才作为带名称的 Image 节点出现 |
| TypeScript 名称白名单 | `Icon` 枚举；测试 `icons::tests` 检查枚举与 `icons/` 下的文件一一对应 |

宿主程序需要安装 SVG 加载器（`egui_extras::install_image_loaders`，开启 `svg` feature）。

## 验证

- `cargo test -p trellis-egui icons`：白名单与文件一一对应；每个 SVG 符合上面的规格；深度副本只在大尺寸出现；未加载时不画；图标控件都有可访问名称，控件内的图标和未标注的 `image` 对读屏隐藏。
- 视觉检查：把所有图标按 16/24/40 px、深浅两种底色渲染成总览图，逐个确认能认出、不糊。总览图放在 `~/projects/.ui-icons-preview/`，不提交。
