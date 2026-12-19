# Verify the release metadata and the audience order in the project README.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
# Read a release file relative to the repository root using UTF-8.
function Get-ProjectText([string]$Name) {
    Get-Content -Raw -LiteralPath (Join-Path $root $Name) -Encoding UTF8
}
$version = [regex]::Match((Get-ProjectText 'Cargo.toml'), '(?m)^version = "([0-9]+\.[0-9]+\.[0-9]+)"').Groups[1].Value
if (!$version) { throw 'Missing workspace version' }
$readme = Get-ProjectText 'README.md'
$sections = [regex]::Matches($readme, '(?m)^## ([^\r\n]+)') | ForEach-Object { $_.Groups[1].Value.Trim() }
if (($sections -join '|') -cne 'Пользователям|Разработчикам|Контрибьютерам') {
    throw 'README.md must address users, developers, then contributors'
}
if (!$readme.StartsWith("# LotsOfUs $version`n") -and !$readme.StartsWith("# LotsOfUs $version`r`n")) {
    throw "Update README.md for $version"
}
if (!(Get-ProjectText 'CHANGELOG.md').Contains("## $version.")) { throw "Missing changelog for $version" }
if ((Get-ProjectText 'client/pubspec.yaml') -notmatch ('(?m)^version: '+[regex]::Escape($version)+'\+\d+\s*$')) {
    throw "Flutter version differs from $version"
}
foreach ($file in 'interop/package.json','interop/package-lock.json') {
    $package = Get-ProjectText $file | ConvertFrom-Json -AsHashtable
    if ($package.version -ne $version) { throw "Version mismatch in $file" }
    if ($package.packages -and $package.packages[''].version -ne $version) {
        throw 'Root package version differs in package-lock.json'
    }
}
$lock = Get-ProjectText 'Cargo.lock'
foreach ($crate in 'lotsofus-core','lotsofus-node','lotsofus-simulator') {
    $record = 'name = "' + $crate + '"\r?\nversion = "' + [regex]::Escape($version) + '"'
    if ($lock -notmatch $record) { throw "Cargo.lock does not match $crate $version" }
}
Write-Output "Release documents match $version"
