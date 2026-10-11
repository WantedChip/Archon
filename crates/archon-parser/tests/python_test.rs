use std::path::Path;
use tree_sitter::InputEdit;

use archon_core::types::entity::{EntityKind, Visibility};
use archon_core::types::relation::DependencyKind;
use archon_parser::{LanguageParser, PythonParser};

#[test]
fn test_supported_file_extensions() {
    let parser = PythonParser::new();

    assert!(parser.can_parse(Path::new("app/main.py")));
    assert!(parser.can_parse(Path::new("stubs/types.pyi")));
    assert!(parser.can_parse(Path::new("src/MODULE.PY")));
    assert!(parser.can_parse(Path::new("typing/STUB.PYI")));

    assert!(!parser.can_parse(Path::new("src/index.ts")));
    assert!(!parser.can_parse(Path::new("src/App.tsx")));
    assert!(!parser.can_parse(Path::new("src/main.rs")));
    assert!(!parser.can_parse(Path::new("cmd/server.go")));
    assert!(!parser.can_parse(Path::new("README.md")));
}

#[test]
fn test_absolute_and_multi_imports() {
    let parser = PythonParser::new();
    let source = r#"
import os
import sys, math
import urllib.request
"#;

    let result = parser
        .parse("services/worker.py", source)
        .expect("parsing succeeds");

    assert_eq!(result.dependencies.len(), 4);

    let os_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "os")
        .expect("os import found");
    assert_eq!(os_dep.kind, DependencyKind::RuntimeImport);
    assert!(os_dep.is_runtime());
    assert!(!os_dep.is_type_only());
    assert!(os_dep.symbols.contains(&"os".to_string()));

    let sys_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "sys")
        .expect("sys import found");
    assert_eq!(sys_dep.kind, DependencyKind::RuntimeImport);
    assert!(sys_dep.symbols.contains(&"sys".to_string()));

    let math_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "math")
        .expect("math import found");
    assert_eq!(math_dep.kind, DependencyKind::RuntimeImport);
    assert!(math_dep.symbols.contains(&"math".to_string()));

    let urllib_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "urllib.request")
        .expect("urllib.request import found");
    assert_eq!(urllib_dep.kind, DependencyKind::RuntimeImport);
    assert!(urllib_dep.symbols.contains(&"urllib.request".to_string()));
}

#[test]
fn test_relative_package_imports() {
    let parser = PythonParser::new();
    let source = r#"
from . import config
from ..models import UserProfile, Account
from ...core.utils import security_hash
from .services.auth import authenticate_request
"#;

    let result = parser
        .parse("pkg/api/endpoints.py", source)
        .expect("parsing succeeds");

    assert_eq!(result.dependencies.len(), 4);

    let config_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == ".")
        .expect("current package relative import found");
    assert_eq!(config_dep.kind, DependencyKind::RuntimeImport);
    assert!(config_dep.symbols.contains(&"config".to_string()));

    let models_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "..models")
        .expect("parent models relative import found");
    assert_eq!(models_dep.kind, DependencyKind::RuntimeImport);
    assert!(models_dep.symbols.contains(&"UserProfile".to_string()));
    assert!(models_dep.symbols.contains(&"Account".to_string()));

    let core_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "...core.utils")
        .expect("deep relative import found");
    assert_eq!(core_dep.kind, DependencyKind::RuntimeImport);
    assert!(core_dep.symbols.contains(&"security_hash".to_string()));

    let auth_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == ".services.auth")
        .expect("subpackage relative import found");
    assert_eq!(auth_dep.kind, DependencyKind::RuntimeImport);
    assert!(auth_dep
        .symbols
        .contains(&"authenticate_request".to_string()));
}

#[test]
fn test_aliased_and_star_imports() {
    let parser = PythonParser::new();
    let source = r#"
import numpy as np
import tensorflow.keras as keras
from math import sin, cos as cosine, pi as PI
from typing import *
"#;

    let result = parser
        .parse("analytics/compute.py", source)
        .expect("parsing succeeds");

    assert_eq!(result.dependencies.len(), 4);

    let np_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "numpy")
        .expect("numpy import found");
    assert_eq!(np_dep.kind, DependencyKind::RuntimeImport);
    assert!(np_dep.symbols.contains(&"np".to_string()));

    let keras_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "tensorflow.keras")
        .expect("keras import found");
    assert_eq!(keras_dep.kind, DependencyKind::RuntimeImport);
    assert!(keras_dep.symbols.contains(&"keras".to_string()));

    let math_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "math")
        .expect("math import found");
    assert_eq!(math_dep.kind, DependencyKind::RuntimeImport);
    assert!(math_dep.symbols.contains(&"sin".to_string()));
    assert!(math_dep.symbols.contains(&"cos".to_string()));
    assert!(math_dep.symbols.contains(&"pi".to_string()));

    let typing_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "typing")
        .expect("typing import found");
    assert_eq!(typing_dep.kind, DependencyKind::RuntimeImport);
    assert!(typing_dep.symbols.contains(&"*".to_string()));
}

#[test]
fn test_type_checking_guards() {
    let parser = PythonParser::new();
    let source = r#"
import os
from typing import Optional

if typing.TYPE_CHECKING:
    import mypy_boto3
    from heavy_framework import HeavyModel

if TYPE_CHECKING:
    from typing_extensions import Protocol
    import pandas as pd
else:
    import dummy_pandas as pd

if not TYPE_CHECKING:
    import runtime_metrics
else:
    import type_metrics

from math import sqrt
"#;

    let result = parser
        .parse("app/handlers.py", source)
        .expect("parsing succeeds");

    let os_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "os")
        .expect("os found");
    assert_eq!(os_dep.kind, DependencyKind::RuntimeImport);
    assert!(os_dep.is_runtime());

    let typing_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "typing")
        .expect("typing found");
    assert_eq!(typing_dep.kind, DependencyKind::RuntimeImport);

    let boto_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "mypy_boto3")
        .expect("mypy_boto3 found");
    assert_eq!(boto_dep.kind, DependencyKind::TypeOnlyImport);
    assert!(boto_dep.is_type_only());
    assert!(!boto_dep.is_runtime());

    let heavy_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "heavy_framework")
        .expect("heavy_framework found");
    assert_eq!(heavy_dep.kind, DependencyKind::TypeOnlyImport);
    assert!(heavy_dep.is_type_only());

    let proto_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "typing_extensions")
        .expect("typing_extensions found");
    assert_eq!(proto_dep.kind, DependencyKind::TypeOnlyImport);
    assert!(proto_dep.is_type_only());

    let pd_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "pandas")
        .expect("pandas found");
    assert_eq!(pd_dep.kind, DependencyKind::TypeOnlyImport);

    let dummy_pd = result
        .dependencies
        .iter()
        .find(|d| d.target == "dummy_pandas")
        .expect("dummy_pandas found");
    assert_eq!(dummy_pd.kind, DependencyKind::RuntimeImport);

    let runtime_m = result
        .dependencies
        .iter()
        .find(|d| d.target == "runtime_metrics")
        .expect("runtime_metrics found");
    assert_eq!(runtime_m.kind, DependencyKind::RuntimeImport);

    let type_m = result
        .dependencies
        .iter()
        .find(|d| d.target == "type_metrics")
        .expect("type_metrics found");
    assert_eq!(type_m.kind, DependencyKind::TypeOnlyImport);

    let sqrt_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "math")
        .expect("math found");
    assert_eq!(sqrt_dep.kind, DependencyKind::RuntimeImport);
}

#[test]
fn test_class_inheritance_decorators_and_dataclasses() {
    let parser = PythonParser::new();
    let source = r#"
@dataclass
@custom_schema(version=2)
class UserProfile(BaseModel, Sequence[T]):
    """User profile data entity."""
    user_id: str
    is_active: bool = True

    @property
    def display_tag(self) -> str:
        """Formatted user tag."""
        return f"@{self.user_id}"

    @staticmethod
    def validate_id(val: str) -> bool:
        return len(val) > 0

    async def sync_remote(self) -> None:
        """Asynchronously sync profile with upstream."""
        pass
"#;

    let result = parser
        .parse("models/user.py", source)
        .expect("parsing succeeds");

    let class_entity = result
        .entities
        .iter()
        .find(|e| e.name == "UserProfile")
        .expect("UserProfile class found");
    assert_eq!(class_entity.kind, EntityKind::Class);
    assert_eq!(class_entity.visibility, Visibility::Public);
    assert_eq!(class_entity.id, "models/user.py::UserProfile");
    assert!(class_entity
        .doc_comments
        .contains(&"User profile data entity.".to_string()));

    let class_decs = class_entity
        .metadata
        .get("decorators")
        .expect("decorators metadata found");
    assert!(class_decs.contains("@dataclass"));
    assert!(class_decs.contains("@custom_schema(version=2)"));
    assert!(class_entity.metadata.contains_key("decorator:dataclass"));

    let extends_meta = class_entity
        .metadata
        .get("extends")
        .expect("extends metadata found");
    assert!(extends_meta.contains("BaseModel"));
    assert!(extends_meta.contains("Sequence[T]"));

    let extends_deps: Vec<_> = result
        .dependencies
        .iter()
        .filter(|d| d.kind == DependencyKind::Extends)
        .collect();
    assert_eq!(extends_deps.len(), 2);
    assert!(extends_deps.iter().any(|d| d.target == "BaseModel"));
    assert!(extends_deps.iter().any(|d| d.target == "Sequence[T]"));

    let display_prop = result
        .entities
        .iter()
        .find(|e| e.name == "display_tag")
        .expect("display_tag method found");
    assert_eq!(display_prop.kind, EntityKind::Method);
    assert_eq!(display_prop.id, "models/user.py::UserProfile::display_tag");
    assert!(display_prop
        .doc_comments
        .contains(&"Formatted user tag.".to_string()));
    assert!(display_prop.metadata.contains_key("decorator:property"));

    let static_method = result
        .entities
        .iter()
        .find(|e| e.name == "validate_id")
        .expect("validate_id method found");
    assert_eq!(static_method.kind, EntityKind::Method);
    assert!(static_method
        .metadata
        .contains_key("decorator:staticmethod"));

    let async_method = result
        .entities
        .iter()
        .find(|e| e.name == "sync_remote")
        .expect("sync_remote method found");
    assert_eq!(async_method.kind, EntityKind::Method);
    assert_eq!(
        async_method.metadata.get("async"),
        Some(&"true".to_string())
    );
    assert!(async_method
        .doc_comments
        .contains(&"Asynchronously sync profile with upstream.".to_string()));
}

#[test]
fn test_async_and_sync_functions_with_docstrings() {
    let parser = PythonParser::new();
    let source = r#"
"""
Primary background orchestration module.
Contains asynchronous task runners and sync utilities.
"""

async def run_pipeline(stage_id: int, options: dict) -> bool:
    """Execute pipeline stage asynchronously."""
    return True

def compute_checksum(data: bytes) -> str:
    """Compute deterministic payload checksum."""
    return "abc-123"

def _internal_helper():
    pass
"#;

    let result = parser
        .parse("pipeline/runner.py", source)
        .expect("parsing succeeds");

    let module_entity = result
        .entities
        .iter()
        .find(|e| e.kind == EntityKind::Module)
        .expect("module entity found");
    assert_eq!(module_entity.id, "pipeline/runner.py");
    assert_eq!(module_entity.name, "runner");
    assert_eq!(module_entity.visibility, Visibility::Public);
    assert!(module_entity.doc_comments[0].contains("Primary background orchestration module."));

    let async_func = result
        .entities
        .iter()
        .find(|e| e.name == "run_pipeline")
        .expect("run_pipeline found");
    assert_eq!(async_func.kind, EntityKind::Function);
    assert_eq!(async_func.visibility, Visibility::Public);
    assert_eq!(async_func.id, "pipeline/runner.py::run_pipeline");
    assert_eq!(async_func.metadata.get("async"), Some(&"true".to_string()));
    assert!(async_func
        .doc_comments
        .contains(&"Execute pipeline stage asynchronously.".to_string()));

    let sync_func = result
        .entities
        .iter()
        .find(|e| e.name == "compute_checksum")
        .expect("compute_checksum found");
    assert_eq!(sync_func.kind, EntityKind::Function);
    assert_eq!(sync_func.visibility, Visibility::Public);
    assert_eq!(sync_func.metadata.get("async"), None);
    assert!(sync_func
        .doc_comments
        .contains(&"Compute deterministic payload checksum.".to_string()));

    let private_func = result
        .entities
        .iter()
        .find(|e| e.name == "_internal_helper")
        .expect("_internal_helper found");
    assert_eq!(private_func.visibility, Visibility::Private);
}

#[test]
fn test_all_export_list_and_visibility() {
    let parser = PythonParser::new();
    let source = r#"
from .service import AuthService

__all__ = ["AuthService", "login_user"]
__all__ += ("refresh_session",)
__all__.append("logout_user")

class AuthService:
    """Public authentication service."""
    pass

def login_user(username: str) -> bool:
    return True

def refresh_session() -> str:
    return "session-token"

def logout_user() -> None:
    pass

def internal_cache_lookup():
    pass

def _private_crypto():
    pass
"#;

    let result = parser
        .parse("auth/gateway.py", source)
        .expect("parsing succeeds");

    let all_entity = result
        .entities
        .iter()
        .find(|e| e.name == "__all__")
        .expect("__all__ entity found");
    assert_eq!(all_entity.kind, EntityKind::Variable);
    assert_eq!(all_entity.visibility, Visibility::Public);
    let exports_meta = all_entity
        .metadata
        .get("exports")
        .expect("exports metadata found");
    assert!(exports_meta.contains("AuthService"));
    assert!(exports_meta.contains("login_user"));
    assert!(exports_meta.contains("refresh_session"));
    assert!(exports_meta.contains("logout_user"));

    let auth_class = result
        .entities
        .iter()
        .find(|e| e.name == "AuthService")
        .expect("AuthService found");
    assert_eq!(auth_class.visibility, Visibility::Public);
    assert_eq!(
        auth_class.metadata.get("exported"),
        Some(&"true".to_string())
    );

    let login_fn = result
        .entities
        .iter()
        .find(|e| e.name == "login_user")
        .expect("login_user found");
    assert_eq!(login_fn.visibility, Visibility::Public);

    let refresh_fn = result
        .entities
        .iter()
        .find(|e| e.name == "refresh_session")
        .expect("refresh_session found");
    assert_eq!(refresh_fn.visibility, Visibility::Public);

    let logout_fn = result
        .entities
        .iter()
        .find(|e| e.name == "logout_user")
        .expect("logout_user found");
    assert_eq!(logout_fn.visibility, Visibility::Public);

    let unexported_fn = result
        .entities
        .iter()
        .find(|e| e.name == "internal_cache_lookup")
        .expect("internal_cache_lookup found");
    assert_eq!(unexported_fn.visibility, Visibility::Internal);

    let private_fn = result
        .entities
        .iter()
        .find(|e| e.name == "_private_crypto")
        .expect("_private_crypto found");
    assert_eq!(private_fn.visibility, Visibility::Private);

    let service_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == ".service")
        .expect(".service import found");
    assert!(service_dep.is_reexport);
}

#[test]
fn test_typing_stubs_pyi() {
    let parser = PythonParser::new();
    let stub_source = r#"
from typing import Generic, TypeVar, Optional

T = TypeVar("T")

class Repository(Generic[T]):
    def get_by_id(self, item_id: str) -> Optional[T]: ...
    def save(self, entity: T) -> bool: ...

def initialize_driver(endpoint: str) -> None: ...
"#;

    let result = parser
        .parse("types/storage.pyi", stub_source)
        .expect("stub parsing succeeds");

    assert!(!result.has_errors());
    assert_eq!(result.diagnostics.len(), 0);

    let repo_class = result
        .entities
        .iter()
        .find(|e| e.name == "Repository")
        .expect("Repository class found in stub");
    assert_eq!(repo_class.kind, EntityKind::Class);

    let get_method = result
        .entities
        .iter()
        .find(|e| e.name == "get_by_id")
        .expect("get_by_id method found in stub");
    assert_eq!(get_method.kind, EntityKind::Method);

    let init_func = result
        .entities
        .iter()
        .find(|e| e.name == "initialize_driver")
        .expect("initialize_driver found in stub");
    assert_eq!(init_func.kind, EntityKind::Function);
}

#[test]
fn test_dynamic_imports() {
    let parser = PythonParser::new();
    let source = r#"
import importlib

def load_backend(name: str):
    backend = importlib.import_module("backends.postgresql")
    fallback = __import__("backends.sqlite")
    return backend
"#;

    let result = parser
        .parse("core/factory.py", source)
        .expect("parsing succeeds");

    let pg_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "backends.postgresql")
        .expect("dynamic postgresql import found");
    assert_eq!(pg_dep.kind, DependencyKind::DynamicImport);
    assert!(pg_dep.is_dynamic());

    let sqlite_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "backends.sqlite")
        .expect("dynamic sqlite import found");
    assert_eq!(sqlite_dep.kind, DependencyKind::DynamicImport);
    assert!(sqlite_dep.is_dynamic());
}

#[test]
fn test_syntax_error_resilience() {
    let parser = PythonParser::new();
    let malformed = r#"
import os

class StableComponent:
    def execute(self):
        return 42

def broken_syntax():
    1 + * 2 %%% invalid syntax

def recovering_func():
    return "recovered"
"#;

    let result = parser
        .parse("faulty/module.py", malformed)
        .expect("parser recovers without crashing");

    assert!(result.has_errors());
    assert!(!result.diagnostics.is_empty());

    let os_dep = result
        .dependencies
        .iter()
        .find(|d| d.target == "os")
        .expect("os dependency still extracted");
    assert_eq!(os_dep.kind, DependencyKind::RuntimeImport);

    let stable_class = result
        .entities
        .iter()
        .find(|e| e.name == "StableComponent")
        .expect("StableComponent extracted");
    assert_eq!(stable_class.kind, EntityKind::Class);

    let rec_func = result
        .entities
        .iter()
        .find(|e| e.name == "recovering_func")
        .expect("recovering_func extracted despite syntax error");
    assert_eq!(rec_func.kind, EntityKind::Function);
}

#[test]
fn test_incremental_reparsing() {
    let parser = PythonParser::new();
    let v1_source = r#"
import math

def calculate(x: int) -> int:
    return x * 2
"#;

    let r1 = parser
        .parse("calc.py", v1_source)
        .expect("initial parse succeeds");
    let tree1 = r1.tree.expect("tree preserved");

    assert_eq!(r1.entities.len(), 1);
    assert_eq!(r1.entities[0].name, "calculate");

    // Edit v1 into v2: add another function
    let v2_source = r#"
import math

def calculate(x: int) -> int:
    return x * 2

def subtract(x: int, y: int) -> int:
    return x - y
"#;

    let mut edited_tree = tree1.clone();
    edited_tree.edit(&InputEdit {
        start_byte: v1_source.len(),
        old_end_byte: v1_source.len(),
        new_end_byte: v2_source.len(),
        start_position: tree_sitter::Point { row: 5, column: 0 },
        old_end_position: tree_sitter::Point { row: 5, column: 0 },
        new_end_position: tree_sitter::Point { row: 8, column: 0 },
    });

    let r2 = parser
        .parse_source("calc.py", v2_source, Some(&edited_tree))
        .expect("incremental re-parsing succeeds");

    assert_eq!(r2.entities.len(), 2);
    assert!(r2.entities.iter().any(|e| e.name == "calculate"));
    assert!(r2.entities.iter().any(|e| e.name == "subtract"));
}

#[test]
fn test_python_3_10_to_3_13_syntax_variations() {
    let parser = PythonParser::new();
    let source = r#"
# Union syntax (PEP 604)
def handle_value(val: int | str | None) -> float | str:
    # Match-case statement (PEP 634)
    match val:
        case int(x) if x > 0:
            return float(x)
        case str(s):
            return s
        case _:
            return 0.0

# Type alias statement (PEP 695 in Python 3.12+)
type Coordinate = tuple[float, float]

class ModernProcessor:
    async def process_batch(self, items: list[int | str]) -> None:
        pass
"#;

    let result = parser
        .parse("modern/syntax.py", source)
        .expect("modern Python syntax parses cleanly");

    assert!(!result.has_errors());

    let func = result
        .entities
        .iter()
        .find(|e| e.name == "handle_value")
        .expect("handle_value function found");
    assert_eq!(func.kind, EntityKind::Function);

    let cls = result
        .entities
        .iter()
        .find(|e| e.name == "ModernProcessor")
        .expect("ModernProcessor found");
    assert_eq!(cls.kind, EntityKind::Class);

    let method = result
        .entities
        .iter()
        .find(|e| e.name == "process_batch")
        .expect("process_batch method found");
    assert_eq!(method.kind, EntityKind::Method);
    assert_eq!(method.metadata.get("async"), Some(&"true".to_string()));
}
