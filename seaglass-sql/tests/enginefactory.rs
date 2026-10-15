#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

#[test]
fn create_engine_returns_wasm_engine() {
    let _: seaglass_sql::engine::WasmEngine = seaglass_sql::engine::create_engine();
}
