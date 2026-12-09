# Rust Guidelines

Rules:

- Use `leonardomso/rust-skills` for rule lookup and `actionbook/rust-skills` `m*` skills for design reasoning. This only contains project-specific decisions.

## A. Ownership & State

- Borrow in function parameters (`&str`, `&[T]`, `&Path`); own in struct fields.
- UI state lives in gpui entities (`Entity<T>`), not in `Rc<RefCell<_>>` / `Arc<Mutex<_>>`.
- Back-references from child to parent: `WeakEntity<T>`. Never a strong cycle.
- Use `SharedString` for any text rendered in the UI that's cloned per frame.
- Call `cx.notify()` after every state mutation that affects rendering.
- `Clone` on a hot path (render) needs a reason; prefer borrowing or `Arc`.

## B. Errors

- Library-style modules (`lib/`, `providers/`): `thiserror` enum per module, `Result<T, ModuleError>`.
- `main.rs` only: `anyhow::Result`.
- Never `unwrap()`/`expect()` outside tests and `main`. Use `?`, or `let Some(x) = … else { return }` in event handlers.
- Errors surfaced to users are mapped in the view into a notification — never `Display` of internals.
- Expected failure → `Result`. Bug → `panic!`/`debug_assert!`. See `m06-error-handling`.

## C. Types

- Newtype for IDs and units (`UserId(Uuid)`), not bare primitives.
- Enums over `bool` pairs and stringly-typed state.
- Make invalid states unrepresentable (`m05-type-driven`).
- Derive order: `Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize`.

## D. Async

- UI-thread work: `cx.spawn` / `cx.spawn_in`. CPU or blocking IO: `cx.background_spawn`.
- Always store the returned `Task` in a field, or `.detach()` deliberately. A dropped `Task` cancels the work.
- Never block inside `render`. Never hold an entity borrow across an `.await`.
- Don't mix in `tokio` unless a crate needs it and it was approved. Follow `gpui-async`.

## E. Lints

`Cargo.toml`:

```toml
[lints.rust]
unsafe_code = "forbid"

[lints.clippy]
all = { level = "warn", priority = -1 }
pedantic = { level = "warn", priority = -1 }
unwrap_used = "deny"
expect_used = "deny"
dbg_macro = "deny"
todo = "deny"
module_name_repetitions = "allow"
missing_errors_doc = "allow"
missing_panics_doc = "allow"
must_use_candidate = "allow"
```

- `#[allow(...)]` needs approval, and must be as narrow as possible.

## F. Testing

- Unit tests: `#[cfg(test)] mod tests` at the bottom of the file, logic only (validators, formatting, state transitions).
- gpui view/entity tests: `#[gpui::test]` with `TestAppContext`. Follow `gpui-testing`.
- Test names describe behavior: `rejects_short_password`, not `test1`.
- Don't test rendering output pixels.
