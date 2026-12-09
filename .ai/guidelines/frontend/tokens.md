# Design Tokens — Single Source of Truth

The Rust equivalent of Tailwind v4's `@theme {}` block. One file defines every visual value. Everything else references it.

```text
src/theme/tokens.rs   ← the only place a raw color / size / radius / font value is written
src/theme/apply.rs    ← copies semantic tokens into gpui-kit's Theme at startup
```

## Rules

- Raw values exist **only** in `src/theme/tokens.rs`
- Three layers, in order — never skip a layer:
  1. **Palette** — raw colors (`ZINC_950`, `BLUE_500`). Private to `tokens.rs`
  2. **Semantic** — role-based (`background`, `foreground`, `primary`, `destructive`, `border`, `ring`). Light and dark variants. This is what UI code reads
  3. **Scale** — `space`, `radius`, `font_size`, `font_weight`, `duration`
- Components consume only semantic colors and scale constants
- Adding a color or size = add a token, then use it. Rename tokens by role, not by value (`primary`, not `blue`)
- Dark mode is a second semantic set, switched in one place; components never branch on dark/light
- No `tailwind.config` equivalent file, no per-component theme struct, no second token file
- Keep names aligned with gpui-kit's `ThemeColor` fields (`background`, `foreground`, `primary`, `border`, …) so `apply.rs` is a straight mapping. Tokens gpui-kit doesn't have go in `tokens.rs` as app tokens and are read from the `AppTokens` global

> [!WARN] Verify the current `Theme`, `ThemeColor` and `ActiveTheme` API for the pinned `gpui-kit` version on docs.rs before writing `apply.rs`. Field names and the way to mutate the global theme have changed between releases.

## Example

```rust
// src/theme/tokens.rs
use gpui::{Hsla, Pixels, hsla, px, rems, Rems};

mod palette {
    use super::*;
    pub fn zinc_50() -> Hsla { hsla(0.0, 0.0, 0.98, 1.0) }
    pub fn zinc_950() -> Hsla { hsla(0.0, 0.0, 0.04, 1.0) }
    pub fn blue_600() -> Hsla { hsla(217.0 / 360.0, 0.91, 0.60, 1.0) }
    pub fn red_600() -> Hsla { hsla(0.0, 0.72, 0.51, 1.0) }
}

pub struct Semantic {
    pub background: Hsla,
    pub foreground: Hsla,
    pub primary: Hsla,
    pub primary_foreground: Hsla,
    pub destructive: Hsla,
    pub border: Hsla,
    pub ring: Hsla,
}

pub fn light() -> Semantic {
    Semantic {
        background: palette::zinc_50(),
        foreground: palette::zinc_950(),
        primary: palette::blue_600(),
        primary_foreground: palette::zinc_50(),
        destructive: palette::red_600(),
        border: hsla(0.0, 0.0, 0.90, 1.0),
        ring: palette::blue_600(),
    }
}

pub fn dark() -> Semantic {
    Semantic {
        background: palette::zinc_950(),
        foreground: palette::zinc_50(),
        primary: palette::blue_600(),
        primary_foreground: palette::zinc_50(),
        destructive: palette::red_600(),
        border: hsla(0.0, 0.0, 0.16, 1.0),
        ring: palette::blue_600(),
    }
}

pub mod space {
    use super::*;
    pub fn xs() -> Pixels { px(4.0) }
    pub fn sm() -> Pixels { px(8.0) }
    pub fn md() -> Pixels { px(16.0) }
    pub fn lg() -> Pixels { px(24.0) }
    pub fn xl() -> Pixels { px(32.0) }
}

pub mod radius {
    use super::*;
    pub fn sm() -> Pixels { px(4.0) }
    pub fn md() -> Pixels { px(8.0) }
    pub fn card() -> Pixels { px(12.0) }
}

pub mod font_size {
    use super::*;
    pub fn sm() -> Rems { rems(0.875) }
    pub fn base() -> Rems { rems(1.0) }
    pub fn lg() -> Rems { rems(1.25) }
}
```

```rust
// src/theme/apply.rs
pub fn apply(mode: Mode, cx: &mut App) {
    let t = match mode {
        Mode::Light => tokens::light(),
        Mode::Dark => tokens::dark(),
    };
    // map `t` onto gpui-kit's global Theme here (verify the API for the pinned version)
}
```

```rust
// src/main.rs
application().with_assets(Assets).run(|cx| {
    init(cx);
    theme::apply::apply(Mode::Dark, cx);
    // open windows here
});
```

## Usage

```rust
use crate::theme::tokens::{radius, space};
use gpui_kit::component::ActiveTheme;

div()
    .bg(cx.theme().background)
    .text_color(cx.theme().foreground)
    .border_1()
    .border_color(cx.theme().border)
    .rounded(radius::card())
    .p(space::md())
    .gap(space::sm())
```

- gpui's built-in scale methods (`.p_4()`, `.gap_2()`, `.rounded_md()`) are **not** allowed in `pages/` and `components/`, since they bypass the tokens. They are allowed inside `src/theme/` only
- Zero-value and structural helpers are fine: `.flex()`, `.flex_col()`, `.size_full()`, `.items_center()`, `.justify_between()`, `.border_1()`

## Enforcement

Run after every change that touches styling; it must print nothing:

```bash
rg -n '\b(rgba?|hsla?)\(|\bpx\(|\brems?\(|\.(p|px|py|pt|pb|pl|pr|m|mx|my|gap|rounded)_[0-9a-z]+\(' src --glob '!src/theme/**'
```
