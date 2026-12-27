# droid2rust

**AI 辅助的 Android（Java/Kotlin）→ Rust 迁移工具包。**

`droid2rust` 负责 LLM 不该即兴发挥的部分：清点 Android 工程、提取符号和
Android API 用法、判断哪些能翻译成 Rust、哪些必须留在 JNI 边界后面，并生成
结构化的 AI 上下文包和 Cargo 工作区骨架。

它是**规划器 + 脚手架生成器**，不是魔法反编译器；真正的翻译由人或 AI
按照生成的任务完成。

```
Android 工程 ──scan──▶ inventory.json
             ──plan──▶ plan.json + report.md
             ──context──▶ context/tasks/*.md + RULES.md + tasks.json
             ──emit──▶ rust/（Cargo 工作区骨架）
```

## 快速开始

需要 Rust 1.85+（开发环境为 1.100.1）。

```sh
cargo build --release
./target/release/droid2rust all ./my-android-app --out ./droid2rust-out
```

产物：

```
droid2rust-out/
  plan.json
  report.md
  context/            # 给 AI 的任务包
  rust/               # Cargo 工作区骨架
```

子命令：`scan` / `plan` / `context` / `emit` / `all` / `check` / `status`。

- `check --out ./out`：对生成的 Rust 工作区跑 `cargo check`，把报错通过 `task-map.json` 映射回原 Android 文件。
- `status --out ./out`：根据生成的模块统计进度（`todo` / `partial` / `done` / `bridge`），写 `progress.md`。

配置文件 `droid2rust.toml` 放在 Android 工程根目录，见 [`droid2rust.example.toml`](droid2rust.example.toml)：

```toml
exclude = ["build/", "app/src/androidTest/"]

[type_map]
"android.content.Context" = "String"

[crate_map]
platform = "android-bridge"
```

## 分类

| 类别 | 含义 | 目标 crate |
|---|---|---|
| `pure` | 无 Android 导入、无 JNI/反射 | `domain` |
| `logic` | pure + 协程/异步 | `domain` |
| `platform` | 用了 Android 框架 API 但非 UI | `android-bridge` |
| `ui` | Activity/Fragment/View/Compose 等 | `android-bridge` |
| `native` | `native` 方法或 `System.loadLibrary` | `android-bridge` |
| `unsupported` | 反射较多，需人工确认 | 人工 |

## v0.1 不做什么

- 不解析 APK/DEX，输入是源码树。
- 不翻译资源（布局、字符串、图片）。
- 生成的 Rust 模块是带 `todo!()` 的骨架：能编译，但不等价。
- 不证明语义等价；测试与审查仍需人工完成。

## 相关工作

详见 [docs/RELATED_WORK.md](docs/RELATED_WORK.md)。简述：

- [expo/exact](https://github.com/expo/exact)：Rust 编写、面向 Agent 的跨平台应用框架；未来可作为 `ui` 文件的可选 UI 目标。
- [rust-anything](https://github.com/erkamyaman/rust-anything)：录制原程序行为并对 Rust 版本回放对比，适合作为 `verify` 步骤。
- [fast-anything](https://github.com/EL4CTEO/fast-anything)：性能剖析与前后对比。
- [zword](https://github.com/sai2fast/zword)：面向 AI Agent 的二进制反编译；后续可作为 APK/DEX 输入后端。

## 许可

MIT。

## 致谢

- **Claude（Anthropic）** — 本仓库的初始代码与文档由 Claude 按维护者要求编写。
- **Za1ethr** — 项目方向、审阅、测试与维护。
