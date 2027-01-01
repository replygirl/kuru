//! Developer-only, synthetic evaluations. No scores depend on private state.
mod harness;
mod permissions;

pub(crate) fn report(value: serde_json::Value) {
    println!("\nKURU_EVAL {value}");
}
