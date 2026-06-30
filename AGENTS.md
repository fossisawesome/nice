# Agents Guidelines

Behavioral guidelines for autonomous task execution in **nice** — iced/Rust text editor.

## 1. Search & Verify First

- Unsure about iced 0.14 API behavior (`text_editor`, `Task`, widget layout): check the locally vendored crate source in `~/.cargo/registry/src/` (often more reliable offline than docs/examples, which lag releases), or search, don't guess.
- Unsure about `rfd` dialog behavior on a platform: verify, don't guess.

## 2. Autonomous Decisions

Proceed without asking:
- `cargo run`, `cargo check`, `cargo build`
- Searching for error messages / iced or rfd issues
- Propose fixes for clear patterns (`Message`/`update` wiring, `Task::perform` async calls)

Ask before acting:
- Adding new files/modules (project is single-file by design — splitting it is a real decision)
- Adding dependencies to `Cargo.toml`
- Deleting or overwriting anything
- Changing release/packaging config

## 3. Error Recovery

- Tool fails: retry once w/ adjusted params, then explain what tried, what failed, what's needed to unblock.
- Don't retry same thing repeatedly.

## 4. Goal Verification

- "Fix bug X" → verify: reproduce in `cargo run`, confirm behavior after fix.
- "Add feature Y" → verify: `Message` variant wired in `update`, triggered from `view`, manually tested via `cargo run`.

## 5. Communication

- Stay quiet on routine, expected results.
- Summarize: what found, what it means, what's next.
