# Build and verify the universal Android debug APK, returning diagnostics or throwing on failure.
# Use the optional local Git tools directory without changing the caller's environment permanently.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$originalPath = $env:PATH
$originalRustup = $env:RUSTUP_HOME
$originalToolchain = $env:RUSTUP_TOOLCHAIN
Push-Location (Join-Path $root 'client')
try {
    $tools = git -C $root config --local --get lotsofus.windowsTools
    if ($tools) {
        $env:PATH = (Join-Path $tools 'bin') + [IO.Path]::PathSeparator + $env:PATH
        $rustup = Join-Path $tools 'rustup'
        if (Test-Path -LiteralPath (Join-Path $rustup 'toolchains/1.99.0-x86_64-pc-windows-msvc')) {
            $env:RUSTUP_HOME = $rustup
            $env:RUSTUP_TOOLCHAIN = '1.99.0'
        }
    }
    flutter pub get --enforce-lockfile
    if ($LASTEXITCODE) { throw 'Flutter dependencies failed' }
    flutter build apk --debug --no-pub
    if ($LASTEXITCODE) { throw 'Android build failed' }
    & (Join-Path $PSScriptRoot 'check-apk.ps1')
} finally {
    $env:PATH = $originalPath
    $env:RUSTUP_HOME = $originalRustup
    $env:RUSTUP_TOOLCHAIN = $originalToolchain
    Pop-Location
}
