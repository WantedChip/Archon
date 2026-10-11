//! WebAssembly bridge for in-browser Archon architectural linting and playground execution.

use wasm_bindgen::prelude::*;

/// Returns the Archon core version.
#[wasm_bindgen]
pub fn archon_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_archon_version() {
        assert_eq!(archon_version(), env!("CARGO_PKG_VERSION"));
    }
}
