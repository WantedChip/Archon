//! Language-specific AST/code templates for Clean Architecture layers.

pub mod go;
pub mod python;
pub mod rust;
pub mod typescript;

pub use go::GoTemplate;
pub use python::PythonTemplate;
pub use rust::RustTemplate;
pub use typescript::TypeScriptTemplate;
