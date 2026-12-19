# Flutter may reject a usable VS installation that lacks the workload marker.
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '../client')
try {
    flutter pub get --enforce-lockfile
    if ($LASTEXITCODE) { throw 'Flutter dependencies failed' }
    $messages = flutter build windows --debug --no-pub 2>&1
    if (!$LASTEXITCODE) {
        $messages
        return
    }
    if (($messages -join ' ') -notmatch 'Unable to find suitable Visual Studio toolchain' -or
        !(Test-Path -LiteralPath 'windows/flutter/ephemeral/generated_config.cmake')) {
        throw ($messages -join [Environment]::NewLine)
    }
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
    $vs = & $vswhere -latest -products '*' -version '[17.0,18.0)' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (!$vs) { throw 'Visual Studio 2022 with MSVC x64 is required' }
    $cmake = Join-Path $vs 'Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe'
    Write-Output 'Using Visual Studio 2022 CMake directly'
    & $cmake -S windows -B build/windows/x64 -G 'Visual Studio 17 2022' -A x64 -DFLUTTER_TARGET_PLATFORM=windows-x64
    if ($LASTEXITCODE) { throw 'CMake generation failed' }
    & $cmake --build build/windows/x64 --config Debug --target INSTALL
    if ($LASTEXITCODE) { throw 'Windows build failed' }
} finally {
    Pop-Location
}
