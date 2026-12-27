# droid2rust

**AI-assisted Android (Java/Kotlin) → Rust migration toolkit.**

`droid2rust` does the parts an LLM should not improvise: it inventories an
Android project, extracts symbols and Android API usage, classifies what can be
translated to Rust and what must stay behind a JNI boundary, and produces a
structured context pack plus a Cargo workspace skeleton.

It is a *planner and scaffold generator*, not a magic decompiler. The actual
translation is done by a human or an AI agent following the generated tasks.

```
Android project ──scan──▶ inventory.json
                 ──plan──▶ plan.json + report.md
                 ──context──▶ context/tasks/*.md + RULES.md + tasks.json
                 ──emit──▶ rust/ (Cargo workspace skeleton)
```

## Why

- Rust rewrites of Android apps are increasingly requested, but a blind
  file-by-file translation loses the Android boundaries (lifecycle, resources,
  JNI, framework APIs).
- LLMs work better with a small, explicit task and a fixed rule set than with a
  whole repository.
- Teams need a repeatable audit trail: which file is pure logic, which needs a
  bridge, what the risk is, and in what order to migrate.

## Install

Requires Rust 1.85+ (developed with 1.100.1).

```sh
cargo build --release
./target/release/droid2rust --help
```

Or install locally:

```sh
cargo install --path .
```

## Quick start

```sh
droid2rust all ./my-android-app --out ./droid2rust-out
```

Outputs:

```
droid2rust-out/
  plan.json                 # full machine-readable plan
  report.md                 # human-readable report
  context/
    README.md               # how an AI agent should use this pack
    RULES.md                # mandatory translation rules
    tasks.json              # task list (methods + blockers)
    tasks/001_*.md          # one translation unit per source file
  rust/
    Cargo.toml              # workspace
    task-map.json           # generated module -> original source
    MIGRATION_PLAN.md
    API_MAPPING.md
  check.md / check.json     # after `droid2rust check`
  progress.md / progress.json  # after `droid2rust status`
    crates/domain/          # pure/logic Rust modules (todo!() stubs)
    crates/android-bridge/  # JNI stubs + bridge notes
```

Other commands:

```sh
droid2rust scan    ./app                     # inventory JSON
droid2rust plan    ./app --out ./out         # plan.json + report.md
droid2rust context ./app --out ./out         # AI context pack
droid2rust emit    ./app --out ./out         # Rust workspace skeleton
droid2rust check   --out ./out               # cargo check + map errors to source
droid2rust status  --out ./out               # progress.md / progress.json
```

`check` runs `cargo check --message-format=json` in `out/rust` and resolves each
error back to the original Android file through `rust/task-map.json`.

`status` derives progress from the generated modules: `todo` (still contains
`todo!()`), `partial` (some methods translated), `done`, or `bridge` (kept in
Java/Kotlin).

## Configuration

Put `droid2rust.toml` in the Android project root (see
[`droid2rust.example.toml`](droid2rust.example.toml)):

```toml
exclude = ["build/", "app/src/androidTest/"]

[type_map]
"android.content.Context" = "String"

[crate_map]
platform = "android-bridge"
```

## Classification

| Class | Meaning | Target |
|---|---|---|
| `pure` | no Android imports, no JNI/reflection | `domain` |
| `logic` | pure + coroutines/async | `domain` |
| `platform` | uses Android framework APIs, not UI | `android-bridge` |
| `ui` | Activity/Fragment/View/Compose/ViewModel etc. | `android-bridge` |
| `native` | `native` methods or `System.loadLibrary` | `android-bridge` |
| `unsupported` | reflection-heavy code needing manual review | manual |

## What v0.1 does not do

- It does not read APKs/DEX; input is a source tree.
- It does not translate resources (layouts, strings, drawables).
- Generated Rust modules are **skeletons with `todo!()`** — they compile, but
  are not semantically equivalent.
- It does not prove equivalence; tests and review are still required.
- Kotlin parsing covers common declarations; exotic DSLs may be skipped.

## Related work

See [docs/RELATED_WORK.md](docs/RELATED_WORK.md). Short version:

- [expo/exact](https://github.com/expo/exact) — Rust-based, agent-native
  cross-platform app framework; a possible future UI target for `ui` files.
- [rust-anything](https://github.com/erkamyaman/rust-anything) — differential
  record/replay verification for Rust ports.
- [fast-anything](https://github.com/EL4CTEO/fast-anything) — profiling and
  before/after timing.
- [zword](https://github.com/sai2fast/zword) — agent-native binary
  decompilation; a possible APK/DEX input backend later.

## Development

```sh
cargo test
cargo clippy --all-targets
```

The fixture project lives in `fixtures/android-sample` and is used by the
integration tests.

## License

MIT. See [LICENSE](LICENSE).

## Credits

- **Claude (Anthropic)** — the initial code and documentation in this repository
  were written by Claude under the maintainer's direction.
- **Za1ethr** — project direction, review, testing and maintenance.
