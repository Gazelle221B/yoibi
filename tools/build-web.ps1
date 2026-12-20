# Run from any folder. Requires Rust nightly + rust-src and matching wasm-bindgen-cli.
param([string]$Toolchain = "nightly-2026-03-05", [switch]$RustOnly)
$ErrorActionPreference = 'Stop'
$oldFlags = $env:RUSTFLAGS
$oldTarget = $env:CARGO_TARGET_DIR
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    if (!$env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = (Join-Path (Get-Location) "target") }
    $env:CARGO_TARGET_DIR = Join-Path (Split-Path -Parent $env:CARGO_TARGET_DIR) "web-target"
    $env:RUSTFLAGS = '-C target-feature=+atomics,+bulk-memory,+mutable-globals,+simd128 -C link-arg=--shared-memory -C link-arg=--max-memory=2147483648 -C link-arg=--import-memory -C link-arg=--export=__wasm_init_tls -C link-arg=--export=__tls_size -C link-arg=--export=__tls_align -C link-arg=--export=__tls_base'
    cargo "+$Toolchain" build --locked --lib --profile web --target wasm32-unknown-unknown -Z build-std=std,panic_abort
    if ($LASTEXITCODE -ne 0) {throw "Wasm compilation failed"}
    wasm-bindgen --target web --out-dir web/pkg --no-typescript (Join-Path $env:CARGO_TARGET_DIR "wasm32-unknown-unknown/web/yoibi.wasm")
    if ($LASTEXITCODE -ne 0) {throw "wasm-bindgen failed"}
    if (!$RustOnly) {
        npm.cmd run build
        if ($LASTEXITCODE -ne 0) {throw "Web packaging failed"}
    }
} finally {
    $env:RUSTFLAGS = $oldFlags
    $env:CARGO_TARGET_DIR = $oldTarget
    Pop-Location
}
