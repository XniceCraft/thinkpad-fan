# Forms

- [ALWAYS!] Use `components/ui/` field components (wrapping `gpui-kit` inputs)
- Validation is a pure function in `lib/validators/{domain}.rs`. No validation crate unless approved
- A form is a view that owns one `Entity<InputState>` per field plus a typed error map

## Validator

```rust
// src/lib/validators/user.rs
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FieldError {
    #[error("{0} is too short")]
    TooShort(&'static str),
    #[error("{0} is too long")]
    TooLong(&'static str),
    #[error("Invalid email")]
    InvalidEmail,
    #[error("Password and confirmation password must be same")]
    PasswordMismatch,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SignUpErrors {
    pub name: Option<FieldError>,
    pub email: Option<FieldError>,
    pub password: Option<FieldError>,
    pub password_confirmation: Option<FieldError>,
}

impl SignUpErrors {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

pub struct SignUp {
    pub name: String,
    pub email: String,
    pub password: String,
    pub password_confirmation: String,
}

pub fn validate_sign_up(input: &SignUp) -> Result<(), SignUpErrors> {
    let mut errors = SignUpErrors::default();

    if input.name.chars().count() < 3 {
        errors.name = Some(FieldError::TooShort("Name"));
    }
    if !input.email.contains('@') {
        errors.email = Some(FieldError::InvalidEmail);
    }
    if input.password.chars().count() < 8 {
        errors.password = Some(FieldError::TooShort("Password"));
    }
    if input.password != input.password_confirmation {
        errors.password_confirmation = Some(FieldError::PasswordMismatch);
    }

    if errors.is_empty() { Ok(()) } else { Err(errors) }
}
```

## Form view

```rust
// src/pages/auth/sign_up.rs
pub struct SignUpPage {
    name: Entity<InputState>,
    email: Entity<InputState>,
    password: Entity<InputState>,
    password_confirmation: Entity<InputState>,
    errors: SignUpErrors,
    submitting: bool,
}

impl SignUpPage {
    fn submit(&mut self, cx: &mut Context<Self>) {
        let input = SignUp {
            name: self.name.read(cx).value().to_string(),
            email: self.email.read(cx).value().to_string(),
            password: self.password.read(cx).value().to_string(),
            password_confirmation: self.password_confirmation.read(cx).value().to_string(),
        };

        match validate_sign_up(&input) {
            Ok(()) => {
                self.errors = SignUpErrors::default();
                self.submitting = true;
            }
            Err(errors) => self.errors = errors,
        }
        cx.notify();
    }
}
```

- Render each field as `AppField::new("Name", &self.name).error(self.errors.name.as_ref())`
- Submit button shows `loading(self.submitting)`
- Server/IO failures map back into the same `errors` struct — never a second error path
- Every validator has unit tests for each rule (`rejects_short_password`, …)
