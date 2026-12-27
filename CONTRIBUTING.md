# Contributing

Thanks for helping improve droid2rust.

## Development

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The fixture Android project in `fixtures/android-sample` is used by the
integration tests. Add new fixtures when you add a parser or classification
rule.

## Ground rules

- Keep `scan`/`plan` output deterministic and JSON-serializable.
- New classification rules need a unit test and a fixture update.
- Do not claim semantic equivalence: the generated Rust is a skeleton.
- Prefer small, focused PRs (one feature or one bug fix).

## Reporting issues

Include:

- the command you ran,
- the relevant part of `plan.json` / `report.md`,
- the Android file that caused the problem (redact secrets).
