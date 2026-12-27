# Design

## Pipeline

1. **scan** — walk the project (skipping `build/`, `.gradle/`, `.git/`, ...),
   parse every `AndroidManifest.xml` with `roxmltree`, list Java/Kotlin sources,
   classify `res/` entries and native `.so` files.
2. **analyze** — parse each source file with tree-sitter (Java grammar 0.21,
   Kotlin grammar 0.3.8) and extract package, imports, classes, methods, fields,
   annotations, JNI/reflection/coroutine flags, and Android API imports.
3. **plan** — classify each file, estimate risk, assign a target crate/module,
   and topologically order files by local import dependencies.
4. **context** — write one Markdown task per file (source + symbols +
   instructions), a machine-readable `tasks.json`, and the rule set.
5. **emit** — write a Cargo workspace with `domain` and `android-bridge` crates:
   - `domain`: structs and `impl` blocks with `todo!()` bodies for pure/logic
     files;
   - `android-bridge`: JNI symbol stubs for `native` methods, notes for UI and
     platform files;
   - `MIGRATION_PLAN.md` and `API_MAPPING.md`.

## Model

All intermediate data is `serde`-serializable (`src/model.rs`):

- `Inventory` — project-level facts.
- `SourceAnalysis` — per-file symbols and API usage.
- `MigrationPlan` — inventory + analyses + per-file plan + order + stats.

The JSON files are the stable interface; downstream tools can consume
`plan.json` without re-parsing the Android project.

## Classification rules

- `native`: any `native` method, `external fun`, or `System.loadLibrary`.
- `ui`: extends/implements a UI/lifecycle base (`Activity`, `Fragment`,
  `Service`, `View`, `Application`, `ContentProvider`, `BroadcastReceiver`,
  `Worker`, `ViewModel`, `Composable`) or imports Compose/ViewModel.
- `platform`: any `android.*`, `androidx.*`, `com.android.*`, `dalvik.*`
  import.
- `unsupported`: reflection (`Class.forName`, `getDeclaredMethod`, ...).
- `logic`: coroutines/async without Android imports.
- `pure`: everything else.

Risk: `high` for reflection or >20 Android API imports, `medium` for any
Android API/JNI, otherwise `low`.

## Ordering

Imports are resolved against local fully-qualified class names; a file depends
on the files it imports. Kahn's algorithm produces the order; cycles are
appended deterministically.

## Extending

- **New language**: add a tree-sitter grammar dependency, a `language` value in
  `SourceInfo`, and an `analyze_*` function in `src/analyze.rs`.
- **New classification rule**: extend `classify()` in `src/plan.rs`.
- **New emit target**: add a module in `src/emit.rs` and call it from
  `write_rust_workspace`.
- **API mapping**: edit `API_MAPPING` in `src/emit.rs` (or the generated
  `rust/API_MAPPING.md`).

## Non-goals for v0.1

- APK/DEX decompilation.
- Resource compilation.
- Automatic semantic-equivalence proofs.
- Android build system integration (Gradle/NDK).

## v0.2 additions

- `check`: runs `cargo check --message-format=json` in `rust/` and parses
  `compiler-message` errors; `rust/task-map.json` resolves module paths back to
  the original Android source.
- `status`: reads `plan.json` and generated modules; counts `todo!()` to derive
  `todo` / `partial` / `done`; non-domain classes report `bridge`.
- `config`: `droid2rust.toml` in the project root (`exclude`, `type_map`,
  `crate_map`).
- Tasks: `method_details` and `blockers` per file.
