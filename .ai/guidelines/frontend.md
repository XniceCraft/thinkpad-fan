# Frontend Guidelines

## A. Elements

- Minimize element depth: one `div()` per layout need, no wrapper-only divs
- No element ids (`.id(...)`) unless the element is interactive (click, hover state, scroll, focus) or gpui requires it
- Use `gpui-elements` and `gpui-patterns` skills for code generation

## B. Rust & Views

- No `unwrap()`; no `clone()` in `render` without a reason
- A view is a struct implementing `Render`; a stateless view is a `#[derive(IntoElement)]` struct implementing `RenderOnce`
- Prefer `RenderOnce` components in `components/`; use `Render` + entity only when the view owns state
- Never write once-used variable
- Function-style builders: chain `div()` calls, extract a `fn` or component only when reused or `render` exceeds ~60 lines
- Props are struct fields set by builder methods (`Foo::new(a).b(c)`). **Never** create a separate props struct unless it's reused
- Public items only where another module needs them (`pub(crate)` by default)
- Use `gpui-fundamentals`, `gpui-entities`, `m01-ownership`, `m02-resource` skills for code generation

## C. Styling & Tokens

- No hardcoded colors, sizes, radii, font sizes or font weights in `pages/` and `components/`
- Colors: `cx.theme().<token>` (via `ActiveTheme`)
- Scale values: constants from `crate::theme::tokens` (`space`, `radius`, `font_size`)
- Never write `rgb(`, `rgba(`, `hsla(`, `px(<number>)` or `rems(<number>)` outside `src/theme/`
- Dynamic values only (computed from data, e.g. progress width) → inline style call with the computed value
- See `frontend/tokens.md`
- Use `gpui-styling` skill for code generation

> [!WARN] Add a new token to `tokens.rs` first, then use it. Never use a one-off value "for now".

## D. Components (Shadcn-style, `components/ui/`)

- `components/ui/` holds primitives, one file per component, wrapping `gpui-kit` components with this app's variants and tokens
- Treat as owned code; edit directly
- Check `components/ui/` before building custom primitives
- Check `gpui-kit` for an existing component before writing a new primitive; wrap it, don't reimplement it
- Pages and `components/{group}/` import from `components/ui/` — **never** from `gpui_kit::component` directly
- Variants are enums (`ButtonVariant::{Default, Destructive, Ghost}`), mapped to tokens inside the component
- `components/{group}/` — app-specific compositions (`components/post/post_card.rs`)

## E. Pages & Local Parts

- One file per route; path matches the `Route` variant exactly (`Route::AuthSignUp` ↔ `pages/auth/sign_up.rs`)
- Page-local parts: `pages/{route}/{name}.rs` (≈ `_components/`), declared in `pages/{route}.rs`
- Group by subfolder if more than one domain
- Pages hold no business logic; they read state from providers/entities and dispatch actions
- Page struct is named `{Route}Page` and exposes `pub fn new(window, cx) -> Self`
- See `frontend/page.md`

## F. State & Providers (≈ Backend Props)

- Shared state is an entity registered as a gpui `Global` in `providers/`; pages read it with `cx.global::<…>()` or hold an `Entity<…>`
- Typed state only — no `HashMap<String, Value>` blobs
- Subscribe with `cx.observe` / `cx.subscribe`; store the `Subscription` in the view struct
- Use `gpui-entities` skill for code generation

## G. Routing, Actions & Window

- Routes are the `Route` enum in `routes.rs`. Navigate with `Router::navigate(Route::X, cx)`, never by constructing a page directly
- Route params are typed fields on the variant (`Route::PostShow { id: PostId }`)
- Window title is set per page through the router, not inside the page
- Actions are declared once in `actions.rs` with `actions!`; key bindings are registered in `main.rs`
- Use `gpui-actions` skill for code generation

## H. Forms & Validation

- Validators are pure functions in `lib/validators/{domain}.rs` returning `Result<T, ValidationErrors>`
- Fields use `gpui-kit` inputs wrapped in `components/ui/`
- Submit handler: validate → on error set per-field error state → on success call the provider action
- See `frontend/form.md`

## I. Notifications & Overlays

- Dialogs, sheets and notifications go through the window `Root` that `open_window` creates — don't create a second `Root`
- Use `gpui-patterns` skill for modals, dropdowns, lists
