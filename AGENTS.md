## Rules

**Do:**

- No code duplication (check stdlib, library, user components, and user own function)
- [!IMPORTANT] Run `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo check` after every implementation.
- [ALWAYS!] Clasify the task and read relevant guidelines
- [ALWAYS!] Always use relevant skills
- [ALWAYS!] Always use code-humanizer skills
- [ALWAYS!] Always ask user if prompts does not clear
- Prefer follow clippy best practice

**Don't:**

- [NEVER!] Write comments, except the code block not self described
- Add crates or change features in `Cargo.toml` without permission
- Create other feature even it's related, it must be user asked
- Run the app `cargo run`
- Use `unwrap()` / `expect()` outside tests and `main`

## Guidelines

| Topic                                                                  | File                                                    |
| ---------------------------------------------------------------------- | ------------------------------------------------------- |
| Module paths, naming, imports, app copy                                | [general.md](.ai/guidelines/general.md)                 |
| Tech stack & folder structure                                          | [stack.md](.ai/guidelines/stack.md)                     |
| Rust (ownership, errors, async, state, logic outside the UI)           | [rust.md](.ai/guidelines/rust.md)                       |
| Frontend (pages, components, views, styling, routing, forms)           | [frontend.md](.ai/guidelines/frontend.md)               |
| Design tokens — single source of truth (Tailwind `@theme` equivalent)  | [frontend/tokens.md](.ai/guidelines/frontend/tokens.md) |
| Page & routing examples                                                | [frontend/page.md](.ai/guidelines/frontend/page.md)     |
| Forms & validation                                                     | [frontend/form.md](.ai/guidelines/frontend/form.md)     |

