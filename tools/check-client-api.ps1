# Validate the single public dependency path for every Messenger build and test.
# No arguments. Throw on a direct engine dependency or an FFI import outside the adapter.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$manifest = Join-Path $root 'client/rust/Cargo.toml'
$metadata = cargo metadata --format-version 1 --no-deps --manifest-path $manifest | ConvertFrom-Json
if ($LASTEXITCODE) {throw 'Cannot inspect bridge dependencies'}
$bridge = @($metadata.packages | Where-Object name -eq 'lotsofus_bridge')
if ($bridge.Count -ne 1) {throw 'Missing bridge'}
$local = @($bridge[0].dependencies | Where-Object { $_.path -or $_.name -like 'lotsofus-*' })
$api = Join-Path $root 'api'
if ($local.Count -ne 1 -or $local[0].name -ne 'lotsofus-api' -or
    $local[0].path -ne $api -or $local[0].kind) {
    throw 'Messenger must depend on lotsofus-api only. Direct engine dependencies are forbidden.'
}
$paths = git -C $root ls-files --cached --others --exclude-standard -- 'client/*.dart' 'client/*.rs'
if ($LASTEXITCODE) {throw 'Cannot inspect Messenger files'}
foreach ($path in $paths) {
    if ($path -eq 'client/lib/native_core.dart' -or $path.StartsWith('client/lib/src/rust/')) {continue}
    $source = Get-Content -Raw -LiteralPath (Join-Path $root $path)
    if ($path.EndsWith('.dart') -and $source -match '(?s)\b(import|export|part)\s+[''"][^''"]*(src/rust/|dart:ffi|package:flutter_rust_bridge/)') {
        throw "Only native_core.dart may import bindings. Review $path"
    }
    if ($path.EndsWith('.rs') -and $source -match '\blotsofus_core\b|core/src/') {
        throw "Only the public API may access engine types. Review $path"
    }
}
Write-Output 'Messenger -> lotsofus-api -> lotsofus-core'
