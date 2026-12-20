param(
    [string]$Python = "python",
    [switch]$BaselineOnly
)
$ErrorActionPreference = 'Stop'
$env:CARGO_BUILD_JOBS = '4'
$env:RAYON_NUM_THREADS = '4'
$manifest = Join-Path $PSScriptRoot 'Cargo.toml'
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot 'target' }
$exe = Join-Path $target 'release/overlay-lab'
if ($IsWindows) { $exe += '.exe' }
function Assert-OverlayExit {
    if ($LASTEXITCODE -ne 0) { throw "overlay command failed ($LASTEXITCODE)" }
}
cargo fmt --check --manifest-path $manifest
Assert-OverlayExit
cargo test --locked --offline --release --manifest-path $manifest -j 4 -- --test-threads=4
Assert-OverlayExit
cargo clippy --locked --offline --release --manifest-path $manifest -j 4 --all-targets -- -D warnings
Assert-OverlayExit
cargo build --locked --offline --release --manifest-path $manifest -j 4
Assert-OverlayExit
& $exe smoke | Out-Null
Assert-OverlayExit
& $exe motion smoke | Out-Null
Assert-OverlayExit
& $exe motion pilot | Out-Null
Assert-OverlayExit
$names = @('join','sweep','fault','scale','long')
if (-not $BaselineOnly) {
    $names += @('join-10k','join-large','join-1m','large12','large20')
}
foreach ($name in $names) {
    [string[]]$cli = if ($name -like 'join*') { @($name) } else { @('motion',$name) }
    $actual = & $exe @cli
    Assert-OverlayExit
    $expected = Get-Content -LiteralPath "$PSScriptRoot/$name.csv"
    if (($expected -join "`n") -cne ($actual -join "`n")) { throw "CSV differs: $name" }
    Write-Output "Matched $name"
}
& $Python -I -B "$PSScriptRoot/summarize.py"
Assert-OverlayExit
