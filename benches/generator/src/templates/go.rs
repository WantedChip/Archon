//! Go code templates for Clean Architecture layers.

use crate::rng::DeterministicRng;

/// Generates Go source files and module files for a Clean Architecture package.
#[derive(Debug)]
pub struct GoTemplate;

impl GoTemplate {
    /// Generates domain entity structs and methods.
    pub fn generate_domain_entities(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 450);
        out.push_str("// Package domain defines enterprise business models.\npackage domain\n\n");
        out.push_str("import \"time\"\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"// UserEntity{i} represents a core user entity in domain logic.
type UserEntity{i} struct {{
	ID        string            `json:"id"`
	Username  string            `json:"username"`
	Email     string            `json:"email"`
	IsActive  bool              `json:"is_active"`
	CreatedAt time.Time         `json:"created_at"`
	Metadata  map[string]string `json:"metadata"`
}}

// Validate checks business invariants for UserEntity{i}.
func (u *UserEntity{i}) Validate() bool {{
	return len(u.ID) > 0 && len(u.Username) > 0 && len(u.Email) > 0
}}

// Deactivate sets user status to inactive.
func (u *UserEntity{i}) Deactivate() {{
	u.IsActive = false
}}

// UpdateEmail updates the email address.
func (u *UserEntity{i}) UpdateEmail(newEmail string) {{
	u.Email = newEmail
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
        out.push_str("// Package domain value objects.\npackage domain\n\n");
        out.push_str("import (\n\t\"errors\"\n\t\"strings\"\n)\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"// EmailAddressVO{i} is an immutable domain value object for email validation.
type EmailAddressVO{i} struct {{
	value string
}}

// NewEmailAddressVO{i} validates and constructs an EmailAddressVO{i}.
func NewEmailAddressVO{i}(raw string) (EmailAddressVO{i}, error) {{
	trimmed := strings.TrimSpace(raw)
	if !strings.Contains(trimmed, "@") {{
		return EmailAddressVO{i}{{}}, errors.New("invalid email address")
	}}
	return EmailAddressVO{i}{{value: strings.ToLower(trimmed)}}, nil
}}

// Value returns string representation.
func (e EmailAddressVO{i}) Value() string {{
	return e.value
}}

// Equals compares two email addresses.
func (e EmailAddressVO{i}) Equals(other EmailAddressVO{i}) bool {{
	return e.value == other.value
}}

"#
            ));
        }

        out
    }

    /// Generates domain repository interface.
    pub fn generate_domain_repository(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 300);
        out.push_str("// Package domain repository interfaces.\npackage domain\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"// UserRepositoryInterface{i} specifies data access contracts for users.
type UserRepositoryInterface{i} interface {{
	FindByID(id string) (*UserEntity0, error)
	FindByEmail(email string) (*UserEntity0, error)
	Save(user *UserEntity0) error
	Delete(id string) error
	List(offset, limit int) ([]*UserEntity0, error)
	Count() (int, error)
}}

"#
            ));
        }

        out
    }

    /// Generates domain events.
    pub fn generate_domain_events(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 250);
        out.push_str("// Package domain events.\npackage domain\n\n");
        out.push_str("import \"time\"\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"// DomainEvent{i} defines domain event metadata.
type DomainEvent{i} struct {{
	EventID     string                 `json:"event_id"`
	AggregateID string                 `json:"aggregate_id"`
	OccurredAt  time.Time              `json:"occurred_at"`
	Payload     map[string]interface{{}} `json:"payload"`
}}

// NewDomainEvent{i} initializes a DomainEvent{i}.
func NewDomainEvent{i}(eventID, aggregateID string) DomainEvent{i} {{
	return DomainEvent{i}{{
		EventID:     eventID,
		AggregateID: aggregateID,
		OccurredAt:  time.Now().UTC(),
		Payload:     make(map[string]interface{{}}),
	}}
}}

"#
            ));
        }

        out
    }

    /// Generates application DTOs.
    pub fn generate_app_dtos(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 250);
        out.push_str("// Package application DTO definitions.\npackage application\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"// CreateUserRequestDTO{i} holds inbound parameters for user creation.
type CreateUserRequestDTO{i} struct {{
	Username string            `json:"username"`
	Email    string            `json:"email"`
	Metadata map[string]string `json:"metadata"`
}}

// UserResponseDTO{i} holds outbound user response payload.
type UserResponseDTO{i} struct {{
	ID        string `json:"id"`
	Username  string `json:"username"`
	Email     string `json:"email"`
	IsActive  bool   `json:"is_active"`
	CreatedAt string `json:"created_at"`
}}

"#
            ));
        }

        out
    }

    /// Generates application services and use cases.
    pub fn generate_app_services(
        items_count: usize,
        _pkg_name: &str,
        _rng: &mut DeterministicRng,
    ) -> String {
        let mut out = String::with_capacity(items_count * 450);
        out.push_str("// Package application contains use cases and orchestration logic.\npackage application\n\n");
        out.push_str("import (\n\t\"fmt\"\n\t\"time\"\n\t\"../domain\"\n)\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"// CreateUserUseCase{i} orchestrates user creation.
type CreateUserUseCase{i} struct {{
	Repo domain.UserRepositoryInterface0
}}

// Execute creates and saves a new user.
func (uc *CreateUserUseCase{i}) Execute(req CreateUserRequestDTO0) (*UserResponseDTO0, error) {{
	id := fmt.Sprintf("usr_%d", time.Now().UnixNano())
	entity := &domain.UserEntity0{{
		ID:        id,
		Username:  req.Username,
		Email:     req.Email,
		IsActive:  true,
		CreatedAt: time.Now().UTC(),
		Metadata:  req.Metadata,
	}}
	if err := uc.Repo.Save(entity); err != nil {{
		return nil, err
	}}
	return &UserResponseDTO0{{
		ID:        entity.ID,
		Username:  entity.Username,
		Email:     entity.Email,
		IsActive:  entity.IsActive,
		CreatedAt: entity.CreatedAt.Format(time.RFC3339),
	}}, nil
}}

// GetUserDetailsUseCase{i} fetches user details by ID.
type GetUserDetailsUseCase{i} struct {{
	Repo domain.UserRepositoryInterface0
}}

// Execute retrieves user information.
func (uc *GetUserDetailsUseCase{i}) Execute(id string) (*UserResponseDTO0, error) {{
	entity, err := uc.Repo.FindByID(id)
	if err != nil || entity == nil {{
		return nil, err
	}}
	return &UserResponseDTO0{{
		ID:        entity.ID,
		Username:  entity.Username,
		Email:     entity.Email,
		IsActive:  entity.IsActive,
		CreatedAt: entity.CreatedAt.Format(time.RFC3339),
	}}, nil
}}

"#
            ));
        }

        out
    }

    /// Generates infrastructure database repository adapter.
    pub fn generate_infra_database(
        items_count: usize,
        _pkg_name: &str,
        _rng: &mut DeterministicRng,
    ) -> String {
        let mut out = String::with_capacity(items_count * 450);
        out.push_str("// Package infrastructure provides concrete database and client adapters.\npackage infrastructure\n\n");
        out.push_str("import (\n\t\"errors\"\n\t\"sync\"\n\t\"../domain\"\n)\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"// PostgresUserRepository{i} implements domain.UserRepositoryInterface0.
type PostgresUserRepository{i} struct {{
	mu    sync.RWMutex
	store map[string]*domain.UserEntity0
}}

// NewPostgresUserRepository{i} constructs a new in-memory mock repository.
func NewPostgresUserRepository{i}() *PostgresUserRepository{i} {{
	return &PostgresUserRepository{i}{{
		store: make(map[string]*domain.UserEntity0),
	}}
}}

func (r *PostgresUserRepository{i}) FindByID(id string) (*domain.UserEntity0, error) {{
	r.mu.RLock()
	defer r.mu.RUnlock()
	user, ok := r.store[id]
	if !ok {{
		return nil, errors.New("user not found")
	}}
	return user, nil
}}

func (r *PostgresUserRepository{i}) FindByEmail(email string) (*domain.UserEntity0, error) {{
	r.mu.RLock()
	defer r.mu.RUnlock()
	for _, u := range r.store {{
		if u.Email == email {{
			return u, nil
		}}
	}}
	return nil, errors.New("user not found")
}}

func (r *PostgresUserRepository{i}) Save(user *domain.UserEntity0) error {{
	r.mu.Lock()
	defer r.mu.Unlock()
	r.store[user.ID] = user
	return nil
}}

func (r *PostgresUserRepository{i}) Delete(id string) error {{
	r.mu.Lock()
	defer r.mu.Unlock()
	delete(r.store, id)
	return nil
}}

func (r *PostgresUserRepository{i}) List(offset, limit int) ([]*domain.UserEntity0, error) {{
	r.mu.RLock()
	defer r.mu.RUnlock()
	var result []*domain.UserEntity0
	for _, u := range r.store {{
		result = append(result, u)
	}}
	if offset >= len(result) {{
		return []*domain.UserEntity0{{}}, nil
	}}
	end := offset + limit
	if end > len(result) {{
		end = len(result)
	}}
	return result[offset:end], nil
}}

func (r *PostgresUserRepository{i}) Count() (int, error) {{
	r.mu.RLock()
	defer r.mu.RUnlock()
	return len(r.store), nil
}}

"#
            ));
        }

        out
    }

    /// Generates API route handlers.
    pub fn generate_api_routes(
        items_count: usize,
        _pkg_name: &str,
        _rng: &mut DeterministicRng,
    ) -> String {
        let mut out = String::with_capacity(items_count * 400);
        out.push_str("// Package api defines HTTP route controllers.\npackage api\n\n");
        out.push_str("import (\n\t\"../application\"\n)\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"// ApiUserController{i} handles user requests.
type ApiUserController{i} struct {{
	CreateUserUC *application.CreateUserUseCase0
	GetDetailsUC *application.GetUserDetailsUseCase0
}}

// HandleCreate processes inbound user creation.
func (c *ApiUserController{i}) HandleCreate(req application.CreateUserRequestDTO0) (*application.UserResponseDTO0, error) {{
	return c.CreateUserUC.Execute(req)
}}

// HandleGetByID processes user fetch requests.
func (c *ApiUserController{i}) HandleGetByID(id string) (*application.UserResponseDTO0, error) {{
	return c.GetDetailsUC.Execute(id)
}}

"#
            ));
        }

        out
    }

    /// Generates intentional domain leak violation.
    pub fn generate_intentional_domain_leak(_pkg_name: &str) -> String {
        r#"// Package domain intentional violation
package domain

import "../infrastructure"

// LeakedDomainAdapter couples domain directly to infrastructure repository.
type LeakedDomainAdapter struct {
	Repo *infrastructure.PostgresUserRepository0
}

// HasRepository returns true if concrete adapter is initialized.
func (l *LeakedDomainAdapter) HasRepository() bool {
	return l.Repo != nil
}
"#
        .to_string()
    }

    /// Generates `go.mod`.
    pub fn generate_go_mod(pkg_name: &str) -> String {
        format!(
            r#"module monorepo/packages/{pkg_name}

go 1.21
"#
        )
    }
}
