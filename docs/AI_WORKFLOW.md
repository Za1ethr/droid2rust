# AI workflow

`droid2rust` produces the context; an AI agent (or a human) performs the
translation. Keep the loop small and verifiable.

## 1. Generate the pack

```sh
droid2rust all ./my-android-app --out ./droid2rust-out
```

## 2. Pick tasks in plan order

`plan.json` → `order` is dependency order. Start with `pure` and `logic` tasks:
they have no Android dependency and give the fastest green tests.

## 3. Prompt the agent

Give the agent:

- `context/RULES.md`
- the single `context/tasks/<id>.md`
- the original source file
- the target crate's `Cargo.toml`

Use `prompts/translate-file.md` as the system prompt.

Ask for a patch, not a whole-repo rewrite. Require:

- the translated Rust file,
- unit tests,
- a list of blockers (unmapped APIs, behaviour that cannot be preserved).

## 4. Review checklist

- [ ] Behaviour matches the original for the covered cases.
- [ ] No `unsafe` outside `native` tasks.
- [ ] `null` → `Option`, exceptions → `Result`.
- [ ] Android calls stay on the Java/Kotlin side.
- [ ] Public names map cleanly back to the original class/method.
- [ ] `cargo test` passes; new tests fail before the change.

## 5. Bridge tasks

For `platform`, `ui`, and `native` files, do **not** translate the framework
calls. Instead:

1. Keep the Java/Kotlin class.
2. Define a narrow JNI function (name and signature).
3. Implement the Rust side of that function.
4. Add an integration test that exercises the Java → Rust call.

## 6. Iterate

Re-run `droid2rust plan` after large refactors so the classification and order
stay current. Treat `plan.json` as the source of truth for progress.
