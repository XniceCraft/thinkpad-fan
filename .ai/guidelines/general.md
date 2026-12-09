# General Guidelines

## 1. Module Paths

> [!CRITICAL] Never use `super::super::` chains. Use `crate::` absolute paths for anything outside the current module's direct parent or children.

```rust
use crate::components::ui::button::AppButton;
use crate::theme::tokens::space;

use self::parts::HeroSection;
```

- `use super::*` is allowed only inside `#[cfg(test)] mod tests`.
- No glob imports except `gpui::prelude::*` and `gpui::*` in view files.
- Import order (enforced by `cargo fmt`): std → external → `crate::`.
- Module style: `foo.rs` + `foo/` directory. Do **not** create `mod.rs` files.
- Re-export through the parent module only when it removes a path segment from every caller. Don't create barrel modules.

## 2. Naming

- Files, modules, functions: `snake_case`. Types, traits: `PascalCase`. Consts: `SCREAMING_SNAKE_CASE`.
- View structs are named after the page/component: `pages/auth/sign_up.rs` → `SignUpPage`, `components/ui/button.rs` → `AppButton`.
- Components wrapping a `gpui-kit` component get the `App` prefix to avoid clashing with the upstream name.
- No `get_` prefix on getters. Boolean methods start with `is_`, `has_`, `can_`.
- Follow `coding-guidelines` for anything not listed here.

