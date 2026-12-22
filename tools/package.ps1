[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^[0-9A-Za-z][0-9A-Za-z._-]*$')][string]$Version,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [string]$Executable,
    [string]$WebDirectory,
    [string]$CreditsPath,
    [switch]$Soundtrack,
    [string]$TrailerPath
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repository = Split-Path $PSScriptRoot -Parent
if (!$Executable) {
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repository 'target' }
    $Executable = Join-Path $target 'release/yoibi.exe'
}
if (!$WebDirectory) { $WebDirectory = Join-Path $repository 'dist' }
if (!$CreditsPath) { $CreditsPath = Join-Path $repository 'docs/credits.md' }
$requirements = @($Executable, $CreditsPath, "$repository/docs/how-to-play.md", "$repository/docs/ledger.md", "$repository/docs/connect.md", "$repository/docs/fleet.md", "$WebDirectory/index.html", "$WebDirectory/pkg/yoibi_bg.wasm", "$repository/docs/third-party.md", "$repository/docs/licenses", "$repository/assets/licenses", "$repository/node_modules/ws/package.json")
foreach ($relative in @('bridge.js','companion.html','companion.js','style.css','audio.js','audio-worklet.js','watch.js','mistlib_wasm_bg.wasm','assets/cinzel.woff2','assets/ship.woff2','assets/licenses','assets/plates/book.mp4')) { $requirements += Join-Path $WebDirectory $relative }
foreach ($song in (Get-ChildItem -LiteralPath "$repository/assets/songs" -File)) { $requirements += Join-Path $WebDirectory "assets/songs/$($song.Name)" }
if ($Soundtrack) { $requirements += @("$repository/tools/soundtrack.mjs", "$repository/docs/media/yoibi.webp") }
if ($TrailerPath) { $requirements += $TrailerPath }
foreach ($item in $requirements) { if (!(Test-Path -LiteralPath $item)) { throw "Missing release input $item" } }
$output = [IO.Path]::GetFullPath($OutputDirectory)
New-Item -ItemType Directory -Path $output -Force | Out-Null
$names = @("yoibi-$Version-windows-x64", "yoibi-$Version-webgpu")
if ($Soundtrack) { $names += "yoibi-$Version-soundtrack" }
if ($TrailerPath -and (Test-Path -LiteralPath (Join-Path $output 'yoibi.mp4'))) { throw 'Output movie already exists.' }
foreach ($name in $names) {
    if ((Test-Path -LiteralPath (Join-Path $output $name)) -or (Test-Path -LiteralPath (Join-Path $output "$name.zip"))) { throw "Output already exists $name. Select a new version or output directory." }
}
$windows = Join-Path $output $names[0]
$web = Join-Path $output $names[1]
foreach ($folder in @($windows, $web)) {
    New-Item -ItemType Directory -Path "$folder/docs" -Force | Out-Null
    foreach ($doc in @('third-party','connect','fleet','ledger','how-to-play')) {
        Copy-Item -LiteralPath "$repository/docs/$doc.md" -Destination "$folder/docs/$doc.md"
    }
    Copy-Item -LiteralPath "$repository/docs/licenses" -Destination "$folder/docs/licenses" -Recurse
    Copy-Item -LiteralPath $CreditsPath -Destination "$folder/docs/credits.md"
    Copy-Item -LiteralPath "$repository/tools/package/README-$(if ($folder -eq $windows) {'windows'} else {'webgpu'}).txt" -Destination "$folder/README.txt"
}
Copy-Item -LiteralPath $Executable -Destination "$windows/yoibi.exe"
Copy-Item -LiteralPath "$repository/assets" -Destination "$windows/assets" -Recurse
Copy-Item -LiteralPath $WebDirectory -Destination "$web/dist" -Recurse
# Bought sounds ship only when YOIBI_EXTRA_PAK names their pak. Without it, no copy may slip in.
$extraPak = $env:YOIBI_EXTRA_PAK
$packed = @("$windows/assets/yoibi.pak", "$web/dist/assets/yoibi.pak")
if ($extraPak) {
    $head = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $extraPak)) | Select-Object -First 8
    if ([Text.Encoding]::ASCII.GetString([byte[]]$head) -ne 'YOIBIPAK') { throw "YOIBI_EXTRA_PAK is not a YOIBI pak: $extraPak" }
    foreach ($target in $packed) { Copy-Item -LiteralPath $extraPak -Destination $target -Force }
} else {
    foreach ($target in $packed) { if (Test-Path -LiteralPath $target) { Remove-Item -LiteralPath $target } }
}
# The page names the pak only when the ZIP carries it, so a build without one never asks for it.
$page = "$web/dist/index.html"
$utf8 = New-Object Text.UTF8Encoding($false)
$html = [Regex]::Replace([IO.File]::ReadAllText($page, $utf8), '\s*<meta name="yoibi-extra"[^>]*>', '')
if ($extraPak) { $html = $html.Replace('<meta charset="utf-8">', "<meta charset=`"utf-8`">`n  <meta name=`"yoibi-extra`" content=`"yoibi.pak`">") }
[IO.File]::WriteAllText($page, $html, $utf8)
New-Item -ItemType Directory -Path "$web/tools", "$web/node_modules" -Force | Out-Null
foreach ($file in @('harbour.mjs', 'relay.mjs', 'relay-core.mjs')) { Copy-Item -LiteralPath "$repository/tools/$file" -Destination "$web/tools/$file" }
Copy-Item -LiteralPath "$repository/node_modules/ws" -Destination "$web/node_modules/ws" -Recurse
Copy-Item -LiteralPath "$repository/tools/package/start-web.cmd" -Destination "$web/start-web.cmd"
Copy-Item -LiteralPath "$repository/tools/package/start-windows.cmd" -Destination "$windows/start.cmd"
function Get-ReleaseDigest([string]$FilePath) {
    [pscustomobject]@{
        file = [IO.Path]::GetFileName($FilePath)
        bytes = (Get-Item -LiteralPath $FilePath).Length
        sha256 = (Get-FileHash -LiteralPath $FilePath -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}
$manifest = @()
if ($Soundtrack) {
    $album = Join-Path $output $names[2]
    node "$repository/tools/soundtrack.mjs" $album
    if ($LASTEXITCODE) { throw 'Soundtrack packaging failed.' }
}
foreach ($name in $names) {
    $folder = Join-Path $output $name
    $archive = "$folder.zip"
    Compress-Archive -Path "$folder/*" -DestinationPath $archive -CompressionLevel Optimal
    $manifest += Get-ReleaseDigest $archive
}
if ($TrailerPath) {
    $movie = Join-Path $output 'yoibi.mp4'
    Copy-Item -LiteralPath $TrailerPath -Destination $movie
    $manifest += Get-ReleaseDigest $movie
}
$manifest | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $output "yoibi-$Version-sha256.json") -Encoding utf8NoBOM
$manifest | Format-Table -AutoSize
