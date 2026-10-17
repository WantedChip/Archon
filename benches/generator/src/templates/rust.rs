//! Rust code templates for Clean Architecture layers.

use crate::rng::DeterministicRng;

/// Generates Rust source files and manifests for a Clean Architecture package.
#[derive(Debug)]
pub struct RustTemplate;

impl RustTemplate {
    /// Generates domain entity structs and implementations.
    pub fn generate_domain_entities(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 500);
        out.push_str("//! Clean Architecture: Domain Layer - Entities\n\n");
        out.push_str("use std::collections::HashMap;\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"/// UserEntity{i} represents core business entity data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserEntity{i} {{
    pub id: String,
    pub username: String,
    pub email: String,
    pub is_active: bool,
    pub created_at: u64,
    pub metadata: HashMap<String, String>,
}}

impl UserEntity{i} {{
    /// Validates core domain invariants.
    pub fn validate(&self) -> bool {{
        !self.id.is_empty() && !self.username.is_empty() && self.email.contains('@')
    }}

    /// Deactivates user account.
    pub fn deactivate(&mut self) {{
        self.is_active = false;
    }}

    /// Updates email address with invariant check.
    pub fn update_email(&mut self, new_email: impl Into<String>) -> Result<(), &'static str> {{
        let email = new_email.into();
        if !email.contains('@') {{
            return Err("Invalid email address format");
        }}
        self.email = email;
        Ok(())
    }}
}}

"#
            ));
        }

        out
    }

    /// Generates domain value objects.
    pub fn generate_domain_value_objects(
        items_count: usize,
        _rng: &mut DeterministicRng,
    ) -> String {
        let mut out = String::with_capacity(items_count * 350);
        out.push_str("//! Clean Architecture: Domain Layer - Value Objects\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"/// EmailAddressVO{i} provides an immutable email value object.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EmailAddressVO{i}(String);

impl EmailAddressVO{i} {{
    /// Validates and constructs an email value object.
    pub fn parse(raw: &str) -> Result<Self, &'static str> {{
        let trimmed = raw.trim();
        if !trimmed.contains('@') {{
            return Err("Missing @ character in email");
        }}
        Ok(Self(trimmed.to_lowercase()))
    }}

    /// Returns string slice.
    pub fn as_str(&self) -> &str {{
        &self.0
    }}
}}

"#
            ));
        }

        out
    }

    /// Generates domain repository trait.
    pub fn generate_domain_repository(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 300);
        out.push_str("//! Clean Architecture: Domain Layer - Repository Interfaces\n\n");
        out.push_str("use super::entity::UserEntity0;\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"/// UserRepositoryTrait{i} defines persistence interface port.
pub trait UserRepositoryTrait{i} {{
    fn find_by_id(&self, id: &str) -> Option<UserEntity0>;
    fn find_by_email(&self, email: &str) -> Option<UserEntity0>;
    fn save(&mut self, user: UserEntity0) -> Result<(), &'static str>;
    fn delete(&mut self, id: &str) -> bool;
    fn count(&self) -> usize;
}}

"#
            ));
        }

        out
    }

    /// Generates domain events.
    pub fn generate_domain_events(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 250);
        out.push_str("//! Clean Architecture: Domain Layer - Events\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"/// DomainEvent{i} defines an immutable domain event notification.
#[derive(Debug, Clone)]
pub struct DomainEvent{i} {{
    pub event_id: String,
    pub aggregate_id: String,
    pub occurred_at: u64,
}}

impl DomainEvent{i} {{
    pub fn new(event_id: impl Into<String>, aggregate_id: impl Into<String>) -> Self {{
        Self {{
            event_id: event_id.into(),
            aggregate_id: aggregate_id.into(),
            occurred_at: 0,
        }}
    }}
}}

"#
            ));
        }

        out
    }

    /// Generates domain `mod.rs`.
    pub fn generate_domain_mod(has_leak: bool) -> String {
        let mut out = r#"pub mod entity;
pub mod value_objects;
pub mod repository;
pub mod events;
"#
        .to_string();
        if has_leak {
            out.push_str("pub mod leak;\n");
        }
        out
    }

    /// Generates application DTOs.
    pub fn generate_app_dtos(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 300);
        out.push_str("//! Clean Architecture: Application Layer - DTOs\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"/// CreateUserRequestDto{i} represents input parameters.
#[derive(Debug, Clone)]
pub struct CreateUserRequestDto{i} {{
    pub username: String,
    pub email: String,
}}

/// UserResponseDto{i} represents output response model.
#[derive(Debug, Clone)]
pub struct UserResponseDto{i} {{
    pub id: String,
    pub username: String,
    pub email: String,
    pub is_active: bool,
}}

"#
            ));
        }

        out
    }

    /// Generates application use cases.
    pub fn generate_app_use_cases(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 450);
        out.push_str("//! Clean Architecture: Application Layer - Use Cases\n\n");
        out.push_str("use std::collections::HashMap;\n");
        out.push_str("use crate::domain::entity::UserEntity0;\n");
        out.push_str("use crate::domain::repository::UserRepositoryTrait0;\n");
        out.push_str("use super::dto::{CreateUserRequestDto0, UserResponseDto0};\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"/// CreateUserUseCase{i} orchestrates user creation logic.
pub struct CreateUserUseCase{i}<R: UserRepositoryTrait0> {{
    pub repo: R,
}}

impl<R: UserRepositoryTrait0> CreateUserUseCase{i}<R> {{
    pub fn new(repo: R) -> Self {{
        Self {{ repo }}
    }}

    pub fn execute(&mut self, req: CreateUserRequestDto0) -> Result<UserResponseDto0, &'static str> {{
        let entity = UserEntity0 {{
            id: format!("usr_{{}}", self.repo.count() + 1),
            username: req.username,
            email: req.email,
            is_active: true,
            created_at: 1000,
            metadata: HashMap::new(),
        }};
        self.repo.save(entity.clone())?;
        Ok(UserResponseDto0 {{
            id: entity.id,
            username: entity.username,
            email: entity.email,
            is_active: entity.is_active,
        }})
    }}
}}

"#
            ));
        }

        out
    }

    /// Generates application `mod.rs`.
    pub fn generate_app_mod() -> String {
        r#"pub mod dto;
pub mod use_cases;
"#
        .to_string()
    }

    /// Generates infrastructure database adapter.
    pub fn generate_infra_database(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 450);
        out.push_str("//! Clean Architecture: Infrastructure Layer - Database Repositories\n\n");
        out.push_str("use std::collections::HashMap;\n");
        out.push_str("use crate::domain::entity::UserEntity0;\n");
        out.push_str("use crate::domain::repository::UserRepositoryTrait0;\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"/// PostgresUserRepository{i} implements concrete repository storage.
#[derive(Debug, Default, Clone)]
pub struct PostgresUserRepository{i} {{
    store: HashMap<String, UserEntity0>,
}}

impl PostgresUserRepository{i} {{
    pub fn new() -> Self {{
        Self {{
            store: HashMap::new(),
        }}
    }}
}}

impl UserRepositoryTrait0 for PostgresUserRepository{i} {{
    fn find_by_id(&self, id: &str) -> Option<UserEntity0> {{
        self.store.get(id).cloned()
    }}

    fn find_by_email(&self, email: &str) -> Option<UserEntity0> {{
        self.store.values().find(|u| u.email == email).cloned()
    }}

    fn save(&mut self, user: UserEntity0) -> Result<(), &'static str> {{
        self.store.insert(user.id.clone(), user);
        Ok(())
    }}

    fn delete(&mut self, id: &str) -> bool {{
        self.store.remove(id).is_some()
    }}

    fn count(&self) -> usize {{
        self.store.len()
    }}
}}

"#
            ));
        }

        out
    }

    /// Generates infrastructure `mod.rs`.
    pub fn generate_infra_mod() -> String {
        r#"pub mod database;
"#
        .to_string()
    }

    /// Generates API route controllers.
    pub fn generate_api_routes(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 400);
        out.push_str("//! Clean Architecture: Presentation/API Layer - Routes\n\n");
        out.push_str("use crate::application::use_cases::CreateUserUseCase0;\n");
        out.push_str("use crate::application::dto::{CreateUserRequestDto0, UserResponseDto0};\n");
        out.push_str("use crate::domain::repository::UserRepositoryTrait0;\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"/// ApiUserController{i} handles HTTP requests.
pub struct ApiUserController{i}<R: UserRepositoryTrait0> {{
    pub use_case: CreateUserUseCase0<R>,
}}

impl<R: UserRepositoryTrait0> ApiUserController{i}<R> {{
    pub fn new(use_case: CreateUserUseCase0<R>) -> Self {{
        Self {{ use_case }}
    }}

    pub fn handle_create(&mut self, req: CreateUserRequestDto0) -> Result<UserResponseDto0, &'static str> {{
        self.use_case.execute(req)
    }}
}}

"#
            ));
        }

        out
    }

    /// Generates API `mod.rs`.
    pub fn generate_api_mod() -> String {
        r#"pub mod routes;
"#
        .to_string()
    }

    /// Generates `src/lib.rs`.
    pub fn generate_lib_rs() -> String {
        r#"pub mod domain;
pub mod application;
pub mod infrastructure;
pub mod api;
"#
        .to_string()
    }

    /// Generates intentional domain leak violation.
    pub fn generate_intentional_domain_leak() -> String {
        r#"//! INTENTIONAL ARCHITECTURAL VIOLATION
//! Domain layer must not import concrete database adapters from Infrastructure.

use crate::infrastructure::database::PostgresUserRepository0;

/// LeakedDomainAdapter couples domain to concrete infrastructure.
pub struct LeakedDomainAdapter {
    pub repo: PostgresUserRepository0,
}

impl LeakedDomainAdapter {
    pub fn new(repo: PostgresUserRepository0) -> Self {
        Self { repo }
    }

    pub fn has_repo(&self) -> bool {
        true
    }
}
"#
        .to_string()
    }

    /// Generates `Cargo.toml`.
    pub fn generate_cargo_toml(pkg_name: &str) -> String {
        format!(
            r#"[package]
name = "{pkg_name}"
version = "0.1.0"
edition = "2021"

[dependencies]
"#
        )
    }
}
