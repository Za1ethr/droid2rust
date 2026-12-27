# Changelog

## 0.2.0

- `droid2rust check`: run `cargo check` on the generated workspace, parse JSON
  diagnostics, map errors back to the original Android source via
  `rust/task-map.json`, write `check.md` / `check.json`.
- `droid2rust status`: derive progress from generated modules
  (`todo` / `partial` / `done` / `bridge`) and write `progress.md` /
  `progress.json`.
- Method-level tasks: `context/tasks.json` now includes `method_details`
  (signature, line, static/native) and per-file `blockers`.
- `droid2rust.toml`: `exclude`, `type_map`, `crate_map`.
- Emit writes `rust/task-map.json`.
- Better type mapping: unknown generics fall back to `String`, known classes are
  imported across domain modules, fields/methods are deduplicated, overloads get
  unique names.

## 0.1.0

- Initial release: scan, plan, context, emit, all.
