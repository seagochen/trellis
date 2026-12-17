# Trellis 开发约定

入口仅按 feature 重新导出四个模块。基础层的 i18n 和 fonts 各自独立，fonts 仅在测试中使用 i18n。winframe 封装平台接口，egui 组合三个模块。依赖规则见 crates/trellis/tests/layers.rs，改动时同步 .shenshi 下的分层配置。

禁止依赖宿主应用、SSH 实现和远程执行库。主机密钥对话框只接收 HostKeyFacts。翻译键以 trellis- 开头，修改后核对八种语言。只允许 winframe 的 ffi 模块使用 unsafe。生产代码禁止 panic 和未经处理的解包。代码注释用英文。

提交前运行以下检查。

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-features
shenshi scan && shenshi check
```
