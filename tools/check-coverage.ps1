# Read the line summaries produced by flutter test and cargo-llvm-cov.
# Report is the LCOV path, Source selects files and Minimum is the required percentage.
# PassThru returns measured counts and the threshold for CI in place of formatted text.
# Write the coverage ratio or throw when data is missing or falls below the threshold.
param(
    [Parameter(Mandatory)][string]$Report,
    [Parameter(Mandatory)][string]$Source,
    [Parameter(Mandatory)][ValidateRange(0,100)][int]$Minimum,
    [switch]$PassThru
)
$ErrorActionPreference = 'Stop'
$selected = $false
$found = 0
$hit = 0
foreach ($line in Get-Content -LiteralPath $Report) {
    if ($line.StartsWith('SF:')) {
        $path = '/' + $line.Substring(3).Replace('\', '/')
        $selected = $path.Contains('/' + $Source) -and !$path.Contains('/l10n/generated/')
    }
    if ($selected -and $line -match '^LF:(\d+)$') { $found += [int]$Matches[1] }
    if ($selected -and $line -match '^LH:(\d+)$') { $hit += [int]$Matches[1] }
}
if ($found -eq 0 -or $hit -gt $found) { throw "Missing or invalid coverage for $Source" }
if ($PassThru) {
    [pscustomobject]@{Source=$Source; Hit=$hit; Found=$found; Minimum=$Minimum}
} else {
    Write-Output ("{0} {1}/{2} lines ({3:P2})" -f $Source,$hit,$found,($hit / $found))
}
if ($hit * 100 -lt $Minimum * $found) { throw "Coverage below $Minimum% for $Source" }
