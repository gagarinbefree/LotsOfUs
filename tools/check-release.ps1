# Verify the release metadata and the audience order in the project README.
# Append verified application and API versions to OutputFile when supplied by Actions.
# Write the human-readable result only after every check succeeds. Throw on a mismatch.
param([string]$OutputFile)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
# Return the UTF-8 text of repository-relative Name or throw if the file cannot be read.
function Get-ProjectText([string]$Name) {
    Get-Content -Raw -LiteralPath (Join-Path $root $Name) -Encoding UTF8
}
$version = [regex]::Match((Get-ProjectText 'Cargo.toml'), '(?m)^version = "([0-9]+\.[0-9]+\.[0-9]+)"').Groups[1].Value
if (!$version) { throw 'Missing workspace version' }
$readme = Get-ProjectText 'README.md'
$sections = [regex]::Matches($readme, '(?m)^## ([^\r\n]+)') | ForEach-Object { $_.Groups[1].Value.Trim() }
if (($sections -join '|') -cne 'Users|Developers|Contributors') {
    throw 'README.md must address users, developers, then contributors'
}
$readmes = @(git -C $root ls-files --cached --others --exclude-standard -- 'README.md' '*/README.md')
if ($LASTEXITCODE -or !$readmes.Count) { throw 'Cannot enumerate project READMEs' }
foreach ($file in $readmes) {
    if ((Get-ProjectText $file) -match '[\p{IsCyrillic}]') {
        throw "$file must be in English"
    }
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
if ((Get-ProjectText 'client/rust/Cargo.toml') -notmatch ('(?m)^version = "' + [regex]::Escape($version) + '"')) {
    throw 'The Rust bridge must match the workspace version'
}
foreach ($crate in 'lotsofus_bridge','lotsofus-core') {
    $record = 'name = "' + $crate + '"\r?\nversion = "' + [regex]::Escape($version) + '"'
    if ((Get-ProjectText 'client/rust/Cargo.lock') -notmatch $record) { throw "Bridge lock mismatch for $crate" }
}
$apiVersion = [regex]::Match((Get-ProjectText 'api/Cargo.toml'), '(?m)^version = "([0-9]+\.[0-9]+\.[0-9]+)"').Groups[1].Value
if (!$apiVersion -or !$readme.Contains("Client API $apiVersion")) {throw 'Update the Client API section in README.md'}
foreach ($file in 'Cargo.lock','client/rust/Cargo.lock') {
    $record = 'name = "lotsofus-api"\r?\nversion = "' + [regex]::Escape($apiVersion) + '"'
    if ((Get-ProjectText $file) -notmatch $record) { throw "API version mismatch in $file" }
}
Write-Output "Release documents match $version and Client API $apiVersion"
if ($OutputFile) {
    Add-Content -LiteralPath $OutputFile -Value @("version=$version", "api=$apiVersion") -Encoding utf8
}
