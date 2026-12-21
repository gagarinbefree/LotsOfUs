# Render the direct job dependencies in JobsJson as one Markdown summary.
# RunUrl anchors numeric artifact IDs to this run. Return Markdown lines and never
# echo job logs, commit messages, branch names or arbitrary output strings.
param(
    [Parameter(Mandatory)][string]$JobsJson,
    [Parameter(Mandatory)][string]$RunUrl
)
$ErrorActionPreference = 'Stop'
$jobs = $JobsJson | ConvertFrom-Json -AsHashtable
$labels = [ordered]@{
    core = 'Core and API'
    android = 'Android'
    windows = 'Windows'
}
$builds = @{core='linux'; android='apk'; windows='desktop'}
$downloads = @{core='Linux x64 · TAR.GZ'; android='Universal APK'; windows='Windows x64 · ZIP'}
$statuses = @{success='✅ Passed'; failure='❌ Failed'; skipped='⏭️ Skipped'; cancelled='⏹️ Cancelled'}

# Return a download for numeric Id under this run using static Title, or a placeholder.
function Format-Artifact([string]$Id, [string]$Title) {
    if ($Id -cmatch '^[1-9][0-9]*$') { return "[$Title]($RunUrl/artifacts/$Id)" }
    return 'Unavailable'
}

# Format a measured Row as a locale-independent percentage. Reject invalid totals.
function Format-Rate($Row) {
    if ($Row.Found -le 0 -or $Row.Hit -lt 0 -or $Row.Hit -gt $Row.Found) {
        throw 'Invalid line counters in the coverage report.'
    }
    return (100.0 * $Row.Hit / $Row.Found).ToString('F2', [Globalization.CultureInfo]::InvariantCulture) + '%'
}

$version = $jobs.project.outputs.version
$api = $jobs.project.outputs.api
$passed = $jobs.project.result -eq 'success'
foreach ($key in 'web','pwa') {
    if ($jobs[$key].result -ne 'success') { $passed = $false }
}
if ($jobs.pwa.outputs.package -notmatch '^[1-9][0-9]*$') { $passed = $false }
foreach ($key in 'pages','sign','release') {
    if ($jobs[$key].result -in 'failure','cancelled') { $passed = $false }
}
$measured = @{}
foreach ($key in $labels.Keys) {
    $job = $jobs[$key]
    $build = $jobs[$builds[$key]]
    if ($job.result -ne 'success' -or $build.result -ne 'success' -or $build.outputs.package -notmatch '^[1-9][0-9]*$' -or
        $job.outputs.report -notmatch '^[1-9][0-9]*$' -or !$job.outputs.coverage) {
        $passed = $false
    }
    $measured[$key] = @()
    if ($job.outputs.coverage) {
        $measured[$key] = @($job.outputs.coverage | ConvertFrom-Json)
    }
}
if ($version -match '^[0-9]+\.[0-9]+\.[0-9]+$' -and $api -match '^[0-9]+\.[0-9]+\.[0-9]+$') {
    "## LotsOfUs $version · Client API $api"
} else {
    '## LotsOfUs'
    $passed = $false
}
''
if ($passed) {
    '**✅ All checks passed**'
} else {
    "**Checks need attention** · Project checks $($statuses[$jobs.project.result])"
}
''
'| Component | Tests | Build | Line coverage | Download | Report |'
'| :--- | :--- | :--- | ---: | :--- | :--- |'
foreach ($key in $labels.Keys) {
    $job = $jobs[$key]
    $build = $jobs[$builds[$key]]
    $package = 'Unavailable'
    if ($job.result -eq 'success' -and $build.result -eq 'success') {
        $package = Format-Artifact $build.outputs.package $downloads[$key]
        if ($key -eq 'android' -and $jobs.sign) {
            $package = if ($jobs.sign.result -eq 'success') {
                Format-Artifact $jobs.sign.outputs.package 'Signed APK'
            } else {
                Format-Artifact $build.outputs.package 'Unsigned APK (ZIP)'
            }
        }
    }
    $report = Format-Artifact $job.outputs.report 'LCOV'
    $rows = $measured[$key]
    $score = 'Unavailable'
    if ($rows.Count) {
        # Rust targets overlap. Never sum their line counts into a single percentage.
        $score = if ($key -eq 'core') { "$($rows.Count) components" } else {
            $overall = $rows | Where-Object Source -eq 'lib/'
            if ($overall) { Format-Rate $overall } else { 'Unavailable' }
        }
    }
    "| $($labels[$key]) | $($statuses[$job.result]) | $($statuses[$build.result]) | $score | $package | $report |"
}
$web = if ($jobs.pwa.result -eq 'success') { Format-Artifact $jobs.pwa.outputs.package 'Flutter Web ZIP' } else { 'Unavailable' }
"| Web | $($statuses[$jobs.web.result]) | $($statuses[$jobs.pwa.result]) | Chrome | $web | Offline test |"
''
if ($jobs.pages.result -eq 'success') {
    '[GitHub Pages](https://gagarinbefree.github.io/LotsOfUs/)'
}
if ($jobs.release.result -eq 'success') {
    '[Releases](https://github.com/gagarinbefree/LotsOfUs/releases)'
}
''
'Workflow downloads expire after 7 days. Use disposable accounts. Verify the source before running a pull request build.'
foreach ($key in $labels.Keys) {
    if (!$measured[$key].Count) { continue }
    ''
    "<details><summary>$($labels[$key]) · Line coverage</summary>"
    ''
    '| Source | Lines hit | Coverage | Minimum | Result |'
    '| :--- | ---: | ---: | ---: | :--- |'
    foreach ($row in $measured[$key]) {
        if ($row.Source -cnotmatch '^[a-zA-Z0-9_./-]+$') { throw 'Unexpected coverage path.' }
        $status = if ($row.Hit * 100 -ge $row.Found * $row.Minimum) { '✅' } else { '❌' }
        '| `{0}` | {1} / {2} | {3} | {4}% | {5} |' -f $row.Source,$row.Hit,$row.Found,(Format-Rate $row),$row.Minimum,$status
    }
    ''
    '</details>'
}
