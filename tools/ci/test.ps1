# Verify the workflow report with synthetic job results and disposable LCOV data.
# No arguments. Throw on a misleading status, a broken download or a weakened check.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$workflow = Get-Content -Raw -LiteralPath (Join-Path $root '.github/workflows/ci.yml')
if ($workflow -notmatch '(?m)^  summary:\s*$' -or $workflow -notmatch 'GITHUB_STEP_SUMMARY') {
    throw 'The workflow must publish a build summary.'
}

# Require Text to contain the literal Expected and throw with a short public diagnostic on mismatch.
function Assert-Contains([string]$Text, [string]$Expected) {
    if (!$Text.Contains($Expected)) { throw "Missing report text: $Expected" }
}

# Require a stable per-ref group so a new main push cancels obsolete work across all jobs.
$group = '  group: lotsofus-${{ github.ref }}'
$cancel = '  cancel-in-progress: ${{ github.event_name == ''push'' || github.event_name == ''pull_request'' }}'
Assert-Contains $workflow $group
Assert-Contains $workflow $cancel

# Require one named build job after its platform tests, with no cross-platform dependency.
foreach ($pair in @(@('core','linux'), @('android','apk'), @('windows','desktop'), @('web','pwa'))) {
    $source, $target = $pair
    if ($workflow -notmatch "(?m)^  ${target}:\r?\n    name: [^\r\n]+\r?\n    needs: $source\s*$") {
        throw "$target must follow $source directly."
    }
}

# A release build must refresh the platform registrant to drop test-only plugins.
$apkBuild = Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'build-apk.sh')
Assert-Contains $workflow 'bash ../tools/ci/build-apk.sh'
if (($workflow + $apkBuild) -match 'flutter build (apk|windows) --release[^\r\n]*--no-pub') {
    throw 'Release builds must regenerate the production plugin registrant.'
}

# Build a synthetic test job with the supplied Report artifact ID and Coverage JSON.
# Return the same fields as a successful GitHub Actions dependency.
function New-JobFixture([string]$Report, [string]$Coverage) {
    return @{result='success'; outputs=@{report=$Report; coverage=$Coverage}}
}

# Render synthetic Jobs and return a single Markdown string without touching a live run.
function Read-Summary([hashtable]$Jobs) {
    $json = ConvertTo-Json -InputObject $Jobs -Depth 6 -Compress
    return (& "$PSScriptRoot/summary.ps1" -JobsJson $json -RunUrl 'https://github.com/example/project/actions/runs/42') -join "`n"
}

$fixture = '[{"Source":"lib/","Hit":8,"Found":10,"Minimum":80}]'
$jobs = @{
    project = @{result='success'; outputs=@{version='1.2.3'; api='1.7.0'}}
    web = @{result='success'}
    pwa = @{result='success'; outputs=@{package='14'}}
    pages = @{result='success'}
    release = @{result='success'}
    core = New-JobFixture '21' '[{"Source":"core/src/sync.rs","Hit":96,"Found":100,"Minimum":95}]'
    android = New-JobFixture '22' $fixture
    windows = New-JobFixture '23' $fixture
    linux = @{result='success'; outputs=@{package='11'}}
    apk = @{result='success'; outputs=@{package='12'}}
    desktop = @{result='success'; outputs=@{package='13'}}
}
$summary = Read-Summary $jobs
foreach ($value in '| Tests | Build |','All checks passed','LotsOfUs 1.2.3','Client API 1.7.0','80.00%','96.00%','core/src/sync.rs','Windows','Android','Linux') {
    Assert-Contains $summary $value
}
foreach ($id in 11,12,13,14,21,22,23) {
    Assert-Contains $summary "https://github.com/example/project/actions/runs/42/artifacts/$id)"
}
Assert-Contains $summary 'GitHub Pages'
Assert-Contains $summary 'Releases'
$jobs.pages.result = 'failure'
$jobs.release.result = 'skipped'
$summary = Read-Summary $jobs
if ($summary -match 'All checks passed|github.io') { throw 'Failed deployment marked live.' }
$jobs.pages.result = 'skipped'
Assert-Contains (Read-Summary $jobs) 'All checks passed'
$jobs.desktop.outputs.package = ''
$summary = Read-Summary $jobs
if ($summary -match 'All checks passed|/artifacts/\)') { throw 'A missing artifact was reported as ready.' }
$jobs.desktop.outputs.package = '13'
$jobs.android.result = 'failure'
$jobs.apk = @{result='skipped'; outputs=@{}}
$jobs.desktop.result = 'failure'
$summary = Read-Summary $jobs
Assert-Contains $summary 'Failed'
Assert-Contains $summary 'Skipped'
if ($summary -notmatch 'Android [|][^|]+Failed [|][^|]+Skipped' -or
    $summary -notmatch 'Windows [|][^|]+Passed [|][^|]+Failed') {
    throw 'Test and build results must be shown separately.'
}
Assert-Contains $summary '/artifacts/22)'
if ($summary -match 'All checks passed|/artifacts/12\)|/artifacts/13\)') {
    throw 'Failed or skipped builds must not look ready to download.'
}
$jobs.project = @{result='failure'; outputs=@{}}
$jobs.core = @{result='cancelled'; outputs=@{}}
foreach ($key in 'android','windows','linux','desktop','web','pwa') {
    $jobs[$key] = @{result='skipped'; outputs=@{}}
}
$summary = Read-Summary $jobs
Assert-Contains $summary 'Cancelled'
if ($summary -match 'All checks passed|/artifacts/') { throw 'Unexpected output for an incomplete run.' }

$temp = [IO.Directory]::CreateTempSubdirectory('lots-ci-')
try {
    $report = Join-Path $temp.FullName 'sample.lcov'
    $output = Join-Path $temp.FullName 'result.txt'
    $coverage = Join-Path $PSScriptRoot 'coverage.ps1'
    foreach ($suite in 'Rust','Flutter') {
        $limits = & $coverage -Suite $suite -List
        $expected = if ($suite -eq 'Rust') { 23 } else { 12 }
        if ($limits.Count -lt $expected) { throw "Missing $suite thresholds" }
        $records = foreach ($source in $limits.Keys) {
            $name = if ($source.EndsWith('/')) { $source + 'main.dart' } else { $source }
            "SF:$name`nLF:100`nLH:100`nend_of_record"
        }
        Set-Content -LiteralPath $report -Value $records
        Set-Content -LiteralPath $output -Value ''
        & $coverage -Suite $suite -Report $report -OutputFile $output | Out-Null
        $data = (Get-Content -Raw -LiteralPath $output).Trim()
        if (!$data.StartsWith('coverage=')) { throw 'Missing coverage output' }
        $rows = $data.Substring(9) | ConvertFrom-Json
        if ($rows.Count -ne $limits.Count) { throw 'Incomplete coverage table' }
        foreach ($row in $rows) {
            if ($row.Hit -ne $row.Found -or $row.Minimum -ne $limits[$row.Source]) {
                throw 'Incorrect line counts or threshold'
            }
        }
        # Empty or corrupt coverage must not be interpreted as a zero threshold.
        Set-Content -LiteralPath $report -Value 'SF:unrelated'
        try {
            & $coverage -Suite $suite -Report $report -OutputFile $output | Out-Null
            throw 'Missing coverage was accepted'
        } catch {
            if ($_.Exception.Message -notlike 'Missing or invalid coverage*') { throw }
        }
        # A low score must fail even when the report also contains successful components.
        Set-Content -LiteralPath $report -Value ($records -replace 'LH:100','LH:1')
        try {
            & $coverage -Suite $suite -Report $report -OutputFile $output | Out-Null
            throw 'Low coverage was accepted'
        } catch {
            if ($_.Exception.Message -notlike 'Coverage below*') { throw }
        }
    }
} finally {
    $temp.Delete($true)
}
Write-Output 'Workflow summary, artifact links and coverage gates passed.'
