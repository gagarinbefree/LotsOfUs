# Check the Rust or Flutter Suite against its original per-source LCOV limits.
# With List, return the threshold table without opening files. Otherwise read Report,
# write measured rows to the Actions OutputFile, and fail on any missing or low result.
[CmdletBinding(DefaultParameterSetName='Measure')]
param(
    [Parameter(Mandatory)][ValidateSet('Rust','Flutter')][string]$Suite,
    [Parameter(Mandatory, ParameterSetName='List')][switch]$List,
    [Parameter(Mandatory, ParameterSetName='Measure')][string]$Report,
    [Parameter(Mandatory, ParameterSetName='Measure')][string]$OutputFile
)
$ErrorActionPreference = 'Stop'
$limits = if ($Suite -eq 'Rust') {
    [ordered]@{
        'api/src/v1.rs' = 95
        'api/src/v1/portable.rs' = 95
        'api/src/browser.rs' = 95
        'api/src/v1/device.rs' = 95
        'core/src/identity/vault.rs' = 95
        'api/src/v1/messages.rs' = 95
        'api/src/v1/network.rs' = 95
        'api/src/v1/history.rs' = 95
        'core/src/identity/messages.rs' = 95
        'api/src/v1/archive.rs' = 95
        'core/src/identity/replay.rs' = 95
        'api/src/main.rs' = 85
        'core/src/lib.rs' = 95
        'core/src/identity.rs' = 95
        'core/src/wire.rs' = 100
        'core/src/envelope.rs' = 100
        'core/src/storage' = 95
        'core/src/storage/segment.rs' = 100
        'core/src/storage/disk/retention.rs' = 95
        'core/src/sync.rs' = 95
        'node/src/network.rs' = 85
        'node/src/network/profile.rs' = 85
        'node/src/network/circuit.rs' = 85
        'node/src/network/embedded.rs' = 85
        'node/src/codec.rs' = 85
    }
} else {
    [ordered]@{
        'lib/' = 80
        'lib/native_core.dart' = 95
        'lib/registration.dart' = 95
        'lib/recovery.dart' = 95
        'lib/device.dart' = 95
        'lib/archive_panel.dart' = 95
        'lib/chat.dart' = 95
        'lib/groups.dart' = 95
        'lib/portable_home.dart' = 95
        'lib/network.dart' = 95
        'lib/background.dart' = 95
        'lib/retrieve.dart' = 95
        'lib/messenger.dart' = 95
        'lib/history.dart' = 95
    }
}
if ($List) { return $limits }

$rows = [Collections.Generic.List[object]]::new()
$errors = @()
foreach ($source in $limits.Keys) {
    try {
        & "$PSScriptRoot/../check-coverage.ps1" -Report $Report -Source $source -Minimum $limits[$source] -PassThru |
            ForEach-Object {
                $rows.Add($_)
                Write-Output ("{0} {1}/{2} lines ({3:P2}), minimum {4}%" -f $_.Source,$_.Hit,$_.Found,($_.Hit / $_.Found),$_.Minimum)
            }
    } catch {
        $errors += $_.Exception.Message
    }
}
$json = ConvertTo-Json -InputObject $rows.ToArray() -Compress
Add-Content -LiteralPath $OutputFile -Value "coverage=$json" -Encoding utf8
if ($errors.Count) { throw ($errors -join [Environment]::NewLine) }
