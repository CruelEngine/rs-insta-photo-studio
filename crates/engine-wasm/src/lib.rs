use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
pub fn smoke_check() -> String {
    format!("WASM ready: {}", engine_core::engine_info())
}
