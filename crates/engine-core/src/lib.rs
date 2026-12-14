/// Returns basic engine metadata for smoke-testing the core + WASM bridge.
pub fn engine_info() -> &'static str {
    "scrl-engine-core v0.1.0"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_info_is_non_empty() {
        assert!(engine_info().contains("scrl-engine-core"));
    }
}
