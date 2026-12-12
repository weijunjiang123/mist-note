# 参与开发

从 main 创建短分支，提交范围清晰的 PR。描述问题、改动和验证平台。界面截图请使用虚构内容。只提交源码和必要资源，保留 Cargo.lock。

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

数据库变更需新增迁移脚本，保留旧脚本，使用临时数据库测试升级、失败回滚和重启。请勿用真实数据做破坏性测试。

## 维护者发布

更新 Cargo.toml、Cargo.lock 和 CHANGELOG.md，合并并检查 main。推送与包版本一致的 vX.Y.Z 标签，或在 main 手动运行 Desktop 工作流并选中 publish。以 release: vX.Y.Z 为完整标题的 main 提交也会触发发布。每个版本只需使用一种方式。发布任务校验三个压缩包并生成 SHA256SUMS，不覆盖已发布的版本。
