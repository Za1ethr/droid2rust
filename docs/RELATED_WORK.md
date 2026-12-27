# Related work and how droid2rust fits

These projects solve adjacent parts of the Android → Rust problem. droid2rust
deliberately focuses on the planning layer and leaves translation/verification
to agents and existing tools.

## expo/exact

<https://github.com/expo/exact>

An agent-native, Rust-based app framework that targets web, iOS, macOS, Android,
Windows, Linux and terminals from one source. Apps are described by a contract
(`app.contract`) and checked with `exact check`.

Relevance to droid2rust:

- **Possible UI target.** Today droid2rust keeps `ui` files in Java/Kotlin and
  emits a JNI boundary. A future `--ui exact` backend could instead generate an
  `app.contract` skeleton for each screen and map the existing Activity/Fragment
  lifecycle to Exact components.
- **Contract-first fits the task model.** droid2rust's `tasks.json` and Exact's
  contract are both machine-checkable interfaces; a future integration can emit
  a task list that references Exact components.
- **Not a drop-in replacement.** Exact requires JDK/Android SDK/NDK and Rust
  targets; droid2rust v0.1 only reads source and never builds an APK.

## erkamyaman/rust-anything

<https://github.com/erkamyaman/rust-anything>

Records what a program does, replays the same inputs against the Rust port, and
shows where they differ.

Relevance: this is the natural **verification** layer after `emit`. A future
`droid2rust verify` command can generate differential test cases from the
migration plan (inputs, expected outputs) and hand them to a record/replay tool.

## EL4CTEO/fast-anything

<https://github.com/EL4CTEO/fast-anything>

Profiles a command, applies a change in a private copy, and reports time/memory
diff.

Relevance: **performance validation** after a module is translated. droid2rust
does not measure performance; pair it with fast-anything for the before/after
numbers.

## sai2fast/zword

<https://github.com/sai2fast/zword>

Agent-native binary reverse engineering engine: decompiles binaries and app
packages to typed C, with an MCP server.

Relevance: **optional APK/DEX input**. v0.1 reads source trees only; a later
version can accept an APK and use a decompiler to recover Java/Kotlin-like
sources before running `scan`.
