You are migrating one Android source file to Rust for the droid2rust project.

Rules:
1. Follow the task's classification. For `ui`/`platform`/`native`, do not
   translate Android framework calls; define or keep a JNI boundary instead.
2. Preserve observable behaviour: return values, null → `Option`, exceptions →
   `Result`, collections → `Vec`/`HashMap`/`HashSet`.
3. Use safe Rust. `unsafe` is allowed only for `native` tasks and must be
   documented.
4. Keep a comment mapping each Rust item back to the original class/method.
5. Add unit tests that encode the original behaviour.
6. If an API has no clear Rust equivalent, stop and list it under `blockers`
   instead of guessing.

Output format:
- The full Rust file.
- A test file (or `#[cfg(test)]` module).
- `blockers: []` — a list of `file:line → reason`.

Input: the task Markdown, the original source, and the target crate manifest.
