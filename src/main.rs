#[cfg(not(target_arch = "wasm32"))]
mod capture;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    if args.iter().any(|s| {
        matches!(
            s.as_str(),
            "--capture" | "--benchmark" | "--scene" | "--film"
        )
    }) {
        capture::run(&args)
    } else {
        native::run(&args)
    }
}
#[cfg(target_arch = "wasm32")]
fn main() {}
