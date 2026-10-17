//! Python code templates for Clean Architecture layers.

use crate::rng::DeterministicRng;

/// Generates Python files for a Clean Architecture package.
#[derive(Debug)]
pub struct PythonTemplate;

impl PythonTemplate {
    /// Generates domain entity models.
    pub fn generate_domain_models(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 500);
        out.push_str("\"\"\"Clean Architecture: Domain Layer - Entities\"\"\"\n\n");
        out.push_str("from dataclasses import dataclass, field\n");
        out.push_str("from datetime import datetime\n");
        out.push_str("from typing import Dict, Any, Optional\n\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"@dataclass
class UserEntity{i}:
    """Domain model entity representing a registered system user."""
    id: str
    username: str
    email: str
    is_active: bool = True
    created_at: datetime = field(default_factory=datetime.utcnow)
    metadata: Dict[str, Any] = field(default_factory=dict)

    def validate(self) -> bool:
        """Validates fundamental business invariants."""
        return len(self.id) > 0 and len(self.username) > 0 and "@" in self.email

    def deactivate(self) -> None:
        """Deactivates user account."""
        self.is_active = False

    def update_email(self, new_email: str) -> None:
        """Updates user email address."""
        if "@" not in new_email:
            raise ValueError(f"Invalid email: {{new_email}}")
        self.email = new_email

    def to_dict(self) -> Dict[str, Any]:
        """Serializes entity to standard Python dictionary."""
        return {{
            "id": self.id,
            "username": self.username,
            "email": self.email,
            "is_active": self.is_active,
            "created_at": self.created_at.isoformat(),
            "metadata": self.metadata,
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
        out.push_str("\"\"\"Clean Architecture: Domain Layer - Value Objects\"\"\"\n\n");
        out.push_str("from dataclasses import dataclass\n");
        out.push_str("from typing import Any\n\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"@dataclass(frozen=True)
class EmailAddressVO{i}:
    """Immutable value object representing an email address."""
    value: str

    def __post_init__(self) -> None:
        if "@" not in self.value:
            raise ValueError(f"Invalid email: {{self.value}}")

    def __str__(self) -> str:
        return self.value


@dataclass(frozen=True)
class MonetaryAmountVO{i}:
    """Immutable monetary representation."""
    amount: float
    currency: str = "USD"

    def __post_init__(self) -> None:
        if self.amount < 0.0:
            raise ValueError("Amount cannot be negative")

    def add(self, other: "MonetaryAmountVO{i}") -> "MonetaryAmountVO{i}":
        if self.currency != other.currency:
            raise ValueError("Currency mismatch")
        return MonetaryAmountVO{i}(self.amount + other.amount, self.currency)


"#
            ));
        }

        out
    }

    /// Generates domain repository interfaces.
    pub fn generate_domain_repository(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 350);
        out.push_str("\"\"\"Clean Architecture: Domain Layer - Repository Interfaces\"\"\"\n\n");
        out.push_str("from abc import ABC, abstractmethod\n");
        out.push_str("from typing import List, Optional\n");
        out.push_str("from .models import UserEntity0\n\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"class UserRepositoryInterface{i}(ABC):
    """Abstract port for User persistence operations."""

    @abstractmethod
    def find_by_id(self, user_id: str) -> Optional[UserEntity0]:
        """Finds user by unique ID."""
        pass

    @abstractmethod
    def find_by_email(self, email: str) -> Optional[UserEntity0]:
        """Finds user by email address."""
        pass

    @abstractmethod
    def save(self, user: UserEntity0) -> None:
        """Persists user entity."""
        pass

    @abstractmethod
    def delete(self, user_id: str) -> bool:
        """Deletes user by ID."""
        pass

    @abstractmethod
    def list_all(self, offset: int = 0, limit: int = 100) -> List[UserEntity0]:
        """Lists user entities with pagination."""
        pass


"#
            ));
        }

        out
    }

    /// Generates domain events.
    pub fn generate_domain_events(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 250);
        out.push_str("\"\"\"Clean Architecture: Domain Layer - Events\"\"\"\n\n");
        out.push_str("from dataclasses import dataclass, field\n");
        out.push_str("from datetime import datetime\n");
        out.push_str("from typing import Dict, Any\n\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"@dataclass(frozen=True)
class DomainEvent{i}:
    """Base domain event record."""
    event_id: str
    aggregate_id: str
    occurred_at: datetime = field(default_factory=datetime.utcnow)
    payload: Dict[str, Any] = field(default_factory=dict)


@dataclass(frozen=True)
class UserRegisteredEvent{i}(DomainEvent{i}):
    """Event emitted upon successful user registration."""
    pass


"#
            ));
        }

        out
    }

    /// Generates domain `__init__.py`.
    pub fn generate_domain_init() -> String {
        r#"# Clean Architecture Domain Layer package.
from .models import UserEntity0
from .value_objects import EmailAddressVO0
from .repository import UserRepositoryInterface0
from .events import DomainEvent0
"#
        .to_string()
    }

    /// Generates application DTOs.
    pub fn generate_app_dtos(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 300);
        out.push_str("\"\"\"Clean Architecture: Application Layer - DTOs\"\"\"\n\n");
        out.push_str("from dataclasses import dataclass\n");
        out.push_str("from typing import Optional, Dict, Any\n\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"@dataclass
class CreateUserRequestDto{i}:
    """Request payload to create a new user."""
    username: str
    email: str
    metadata: Optional[Dict[str, Any]] = None


@dataclass
class UserResponseDto{i}:
    """Serialized response representing user details."""
    id: str
    username: str
    email: str
    is_active: bool
    created_at: str


"#
            ));
        }

        out
    }

    /// Generates application services and use cases.
    pub fn generate_app_services(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 450);
        out.push_str("\"\"\"Clean Architecture: Application Layer - Use Cases\"\"\"\n\n");
        out.push_str("import uuid\n");
        out.push_str("from datetime import datetime\n");
        out.push_str("from typing import Optional\n");
        out.push_str("from ..domain.models import UserEntity0\n");
        out.push_str("from ..domain.repository import UserRepositoryInterface0\n");
        out.push_str("from .dto import CreateUserRequestDto0, UserResponseDto0\n\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"class CreateUserUseCase{i}:
    """Orchestrates user creation workflow."""

    def __init__(self, repo: UserRepositoryInterface0):
        self.repo = repo

    def execute(self, request: CreateUserRequestDto0) -> UserResponseDto0:
        user_id = f"usr_{{uuid.uuid4().hex[:12]}}"
        entity = UserEntity0(
            id=user_id,
            username=request.username,
            email=request.email,
            is_active=True,
            created_at=datetime.utcnow(),
            metadata=request.metadata or {{}},
        )
        self.repo.save(entity)
        return UserResponseDto0(
            id=entity.id,
            username=entity.username,
            email=entity.email,
            is_active=entity.is_active,
            created_at=entity.created_at.isoformat(),
        )


class GetUserDetailsUseCase{i}:
    """Queries user profile details."""

    def __init__(self, repo: UserRepositoryInterface0):
        self.repo = repo

    def execute(self, user_id: str) -> Optional[UserResponseDto0]:
        entity = self.repo.find_by_id(user_id)
        if not entity:
            return None
        return UserResponseDto0(
            id=entity.id,
            username=entity.username,
            email=entity.email,
            is_active=entity.is_active,
            created_at=entity.created_at.isoformat(),
        )


"#
            ));
        }

        out
    }

    /// Generates application `__init__.py`.
    pub fn generate_app_init() -> String {
        r#"# Clean Architecture Application Layer package.
from .dto import CreateUserRequestDto0, UserResponseDto0
from .services import CreateUserUseCase0, GetUserDetailsUseCase0
"#
        .to_string()
    }

    /// Generates infrastructure database adapter.
    pub fn generate_infra_database(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 450);
        out.push_str(
            "\"\"\"Clean Architecture: Infrastructure Layer - Database Repositories\"\"\"\n\n",
        );
        out.push_str("from typing import Dict, List, Optional\n");
        out.push_str("from ..domain.models import UserEntity0\n");
        out.push_str("from ..domain.repository import UserRepositoryInterface0\n\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"class SqlAlchemyUserRepository{i}(UserRepositoryInterface0):
    """In-memory simulated SQLAlchemy database repository adapter."""

    def __init__(self):
        self._store: Dict[str, UserEntity0] = {{}}

    def find_by_id(self, user_id: str) -> Optional[UserEntity0]:
        return self._store.get(user_id)

    def find_by_email(self, email: str) -> Optional[UserEntity0]:
        for user in self._store.values():
            if user.email == email:
                return user
        return None

    def save(self, user: UserEntity0) -> None:
        self._store[user.id] = user

    def delete(self, user_id: str) -> bool:
        if user_id in self._store:
            del self._store[user_id]
            return True
        return False

    def list_all(self, offset: int = 0, limit: int = 100) -> List[UserEntity0]:
        items = list(self._store.values())
        return items[offset:offset + limit]


"#
            ));
        }

        out
    }

    /// Generates infrastructure HTTP client adapter.
    pub fn generate_infra_http_client(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 300);
        out.push_str("\"\"\"Clean Architecture: Infrastructure Layer - HTTP Clients\"\"\"\n\n");
        out.push_str("from typing import Dict, Any\n\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"class NotificationHttpClient{i}:
    """External HTTP notification webhook client."""

    def __init__(self, base_url: str = "https://notify.internal"):
        self.base_url = base_url

    def send_notification(self, recipient: str, text: str) -> bool:
        if not recipient or not text:
            return False
        return True

    def health_check(self) -> Dict[str, str]:
        return {{"status": "ok", "service": "notifier"}}


"#
            ));
        }

        out
    }

    /// Generates infrastructure `__init__.py`.
    pub fn generate_infra_init() -> String {
        r#"# Clean Architecture Infrastructure Layer package.
from .database import SqlAlchemyUserRepository0
from .http_client import NotificationHttpClient0
"#
        .to_string()
    }

    /// Generates API FastAPI handlers.
    pub fn generate_api_handlers(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 400);
        out.push_str("\"\"\"Clean Architecture: Presentation/API Layer - Route Handlers\"\"\"\n\n");
        out.push_str("from typing import Dict, Any, Optional\n");
        out.push_str(
            "from ..application.services import CreateUserUseCase0, GetUserDetailsUseCase0\n",
        );
        out.push_str("from ..application.dto import CreateUserRequestDto0\n\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"class FastApiUserRouter{i}:
    """HTTP Controller for User endpoints."""

    def __init__(
        self,
        create_user_use_case: CreateUserUseCase0,
        get_user_details_use_case: GetUserDetailsUseCase0,
    ):
        self.create_user_use_case = create_user_use_case
        self.get_user_details_use_case = get_user_details_use_case

    def handle_create(self, payload: Dict[str, Any]) -> Dict[str, Any]:
        req = CreateUserRequestDto0(
            username=payload.get("username", ""),
            email=payload.get("email", ""),
            metadata=payload.get("metadata"),
        )
        result = self.create_user_use_case.execute(req)
        return {{"status": 201, "data": result}}

    def handle_get(self, user_id: str) -> Dict[str, Any]:
        result = self.get_user_details_use_case.execute(user_id)
        if not result:
            return {{"status": 404, "error": "User not found"}}
        return {{"status": 200, "data": result}}


"#
            ));
        }

        out
    }

    /// Generates API serializers.
    pub fn generate_api_serializers(items_count: usize, _rng: &mut DeterministicRng) -> String {
        let mut out = String::with_capacity(items_count * 250);
        out.push_str("\"\"\"Clean Architecture: Presentation/API Layer - Serializers\"\"\"\n\n");
        out.push_str("from typing import Dict, Any\n");
        out.push_str("from ..domain.models import UserEntity0\n\n\n");

        for i in 0..items_count {
            out.push_str(&format!(
                r#"def serialize_user_entity{i}(entity: UserEntity0) -> Dict[str, Any]:
    """Formats UserEntity for JSON responses."""
    return {{
        "id": entity.id,
        "username": entity.username,
        "email": entity.email,
        "active": entity.is_active,
    }}


"#
            ));
        }

        out
    }

    /// Generates API `__init__.py`.
    pub fn generate_api_init() -> String {
        r#"# Clean Architecture Presentation/API Layer package.
from .handlers import FastApiUserRouter0
from .serializers import serialize_user_entity0
"#
        .to_string()
    }

    /// Generates intentional domain leak violation.
    pub fn generate_intentional_domain_leak() -> String {
        r#"# INTENTIONAL ARCHITECTURAL VIOLATION
# Domain layer must not import concrete database adapters from Infrastructure.
from ..infrastructure.database import SqlAlchemyUserRepository0


class LeakedDomainEntity:
    """Violating entity that couples domain logic directly to infrastructure."""

    def __init__(self, repo: SqlAlchemyUserRepository0):
        self.repo = repo

    def execute_violating_operation(self) -> bool:
        return self.repo is not None
"#
        .to_string()
    }

    /// Generates intentional circular import cycle file A.
    pub fn generate_cycle_a() -> String {
        r#"# INTENTIONAL ARCHITECTURAL VIOLATION: Circular Dependency Step A
from .cycle_b import CycleBHandler


class CycleAHandler:
    """First participant in circular dependency cycle."""

    def __init__(self, peer: CycleBHandler = None):
        self.peer = peer

    def ping(self) -> str:
        return "pong-a"
"#
        .to_string()
    }

    /// Generates intentional circular import cycle file B.
    pub fn generate_cycle_b() -> String {
        r#"# INTENTIONAL ARCHITECTURAL VIOLATION: Circular Dependency Step B
from .cycle_a import CycleAHandler


class CycleBHandler:
    """Second participant in circular dependency cycle."""

    def __init__(self, peer: CycleAHandler = None):
        self.peer = peer

    def ping(self) -> str:
        return "pong-b"
"#
        .to_string()
    }

    /// Generates `pyproject.toml`.
    pub fn generate_pyproject_toml(pkg_name: &str) -> String {
        format!(
            r#"[project]
name = "{pkg_name}"
version = "0.1.0"
description = "Synthetic Clean Architecture Python Package"
dependencies = []

[build-system]
requires = ["setuptools>=61.0"]
build-backend = "setuptools.build_meta"
"#
        )
    }
}
