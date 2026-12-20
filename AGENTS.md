# Trellis 开发约定

入口仅按 feature 重新导出九个模块（i18n、fonts、winframe、egui、markdown、files、colormap、chart、annotate，chart 连带开启 colormap，另有 live-wgpu 透传 egui 的 wgpu feature；egui 内含 live 与 texture）。基础层的 i18n 和 fonts 各自独立，fonts 仅在测试中使用 i18n。winframe 封装平台接口，egui 组合三个模块；egui 的 live 模块只收已解码的帧，不引入解码或拉流依赖，GPU 来源在 egui 的 wgpu feature（入口 live-wgpu）后面，只可选依赖 egui-wgpu。egui 的 texture 负责 RGBA 校验与整帧/局部上传，live 复用它，程序自建的像素编辑（mask、画笔）也建在 canvas 与 texture 之上，canvas 与 texture 的模块文档是这类程序的使用指南。markdown 建在 egui 之上。colormap 没有任何依赖，是图表与无界面程序共用的色图表（turbo、viridis、inferno、jet、hot 的数据来源与许可证写在 crate 文档里，许可证全文与修改说明在根目录和 crate 目录的 THIRD_PARTY_NOTICES.md（两份相同，测试检查），README 的第三方数据一节同步；色表由 crate 的 tools/generate_tables.py 生成，不手改）与数值落在范围上的位置（place、position、share_of），只是数字的纯函数，不得引入 egui。chart 只依赖 egui 与 colormap（统计、刻度与绘制自己写，不引入绘图库；图表配色与 CHART_* 尺寸在 look 里，词在 egui 的词表里，只有一个 y 轴）：scale 是显示范围的纯函数，RangePicker 是在直方图与色条上选范围的控件；实时数据靠 Frame 的滚动窗口（push_row、set_max_rows）、Chart::revision 与 follow_x，耗时统计限频。annotate 只依赖 egui：几何是不画不读输入的纯运算，工具是事件进、编辑结果出的状态机，数据与撤销由程序持有；形状颜色是程序给的数据色（egui 的 look::chart::ClassColour，经 look::chart::data_colour 进 painter），绘制尺寸与标记色取 look::annotate；像素编辑不在 annotate 里。files 只依赖 egui 与 rfd。依赖规则见 crates/trellis/tests/layers.rs，改动时同步 .shenshi 下的分层配置。examples/gallery 是程序不是库，只经入口调用 Trellis，没有 crate 依赖它。

外观只有 egui 的 look 一份：外观颜色与尺寸只来自 look。控件（按钮、输入框、导航等）的公开参数不接收颜色或圆角；基础绘制函数（文字、图标、边框、标签与 chip，nav 的 tint 与 quick_row 图标色）的颜色参数只收 `look::Ink`、`Fill`、`Edge`，没有接收 `Color32` 的入口（crates/trellis/tests/colour_parameters.rs 检查公开函数与字段，Ink 的 compile_fail 文档测试为证）。程序自己的界面色只在配色 schema（look::scheme）里声明，经 TextColour、FillColour、BorderColour、DataHue 句柄引用，加载时套用 look::contract 的契约（与内置色板测试同一份实现）；schema 可覆盖任意槽位，覆盖后的整套色板须在六种主题下通过契约；图表绘图区是独立槽位 plot（覆盖 surface 不影响图表），帮助图标 info_ink 平时（Palette::info_resting）与悬停都在契约内。运行时数据色经 `Ink::Data(ClassColour)`，ClassColour 的数值经 `look::chart::data_colour` 进入。组件内部自己算出的状态色（控件状态、淡化、on_*）走 crate 私有的 raw 版本，不进公开枚举。egui 自己的 Painter 与 RichText::color 仍可传任意颜色，由 clippy.toml 拦截按数值造颜色（程序照抄这份列表）、conventions 拦截具名颜色，其余靠评审。按钮图标只在 trellis-egui 的 icons 中，规则见 .claude/skills/project-notes/design-product-icons.md。源码约定分两处检查：直接构造 egui 原生部件与按数值造颜色由 clippy.toml 的 disallowed-methods 拦，确需使用处写 `#[expect(clippy::disallowed_methods, reason = "…")]`；间距、边距、圆角、字号、线宽、透明度、混合比例与具名颜色由 conventions 的规则表扫描（trellis 自检扫 crates 与 examples，look 是各规则的 owner），例外写在调用处的 `// conventions: allow <规则>: <理由>` 注释里。新增或改动组件时补单元测试（深浅主题、高对比、玻璃（适用时）、禁用、关键交互、尺寸取自 look），并在画廊相应分区加条目；`cargo run -p trellis-gallery -- --shots <目录>` 生成深浅主题截图供评审（`--themes all` 出六种主题）。仓库会公开：代码、注释、文档里不写本机路径、用户名、邮箱、本地计划文件或其他仓库的 issue 编号，crates/trellis/tests/public_text.rs 检查。

公开路径：同一 crate 内父模块可以转出子模块的常用项（chart 根上的 `Frame` 与 `frame` 模块）；不跨 crate 转出别的 crate 的项，入口 crate 按模块整体转出是它的职责，例外只有 crates/trellis/tests/layers.rs 的 CROSS_CRATE 所列、各写理由（`look::SystemLook` 让只开 egui feature 的程序也能调用 `Look::with_system`；`egui_wgpu`、`fluent_bundle` 让程序用同一版本）；不保留兼容转发或别名。进程级状态：i18n 的界面语言、shortcuts 的用户绑定（`use_overrides`）与速查表（`set_sheet_open`）、winframe 接管的窗口与标题栏区域、fonts 的 `LocalFiles` 读过的文件在整个进程内共用，不随 egui `Context` 区分：一个进程服务一个程序、winframe 只接管第一个窗口，rustdoc 写明；录键（`recording`）跟随改键表的绘制，按 egui `Context` 保存。锁中毒：临界区可能中途 panic 的共享状态在中毒后照常使用（`PoisonError::into_inner`）；临界区只有一次赋值或复制的（i18n 的语言、winframe 的区域）不会中毒，读失败退回默认值、写失败忽略即可。

禁止依赖宿主应用、SSH 实现和远程执行库。主机密钥对话框只接收 HostKeyFacts。翻译键以 trellis- 开头，修改后核对八种语言。只允许 winframe 的 ffi 模块使用 unsafe。生产代码禁止 panic 和未经处理的解包。代码注释用英文。

提交前运行以下检查。

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-features --no-fail-fast
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --workspace --all-features
```
