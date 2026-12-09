//! Compiles the markup (ADR-0019). On other targets it is still compiled, so CI on Linux
//! catches markup errors; only Windows builds include the generated code.
fn main() {
    if let Err(e) = slint_build::compile("ui/app.slint") {
        println!("cargo::error=app.slint: {e}");
    }
}
