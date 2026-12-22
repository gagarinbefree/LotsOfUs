# Transfer a fixed source allowlist to a new private build directory and run Docker on Linux.
# Login and optional IdentityFile select the SSH account and local key.
# Resilience selects isolation controls and recovery. Load selects controls, stress runs and replays.
# Nodes selects the population unless Suite selects all sizes. Seed drives scheduling.
# Loss is a percentage and Rounds bounds recovery. KeepPartition leaves the bridge down.
# Trace emits event metadata. Return the remote exit status or throw on setup failure.
# DockerContext selects a remote engine only for this invocation.
# CheckNode builds and smoke-tests the standalone Docker image instead of simulating.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^[a-z_][a-z0-9_-]*$')][string]$Login,
    [string]$IdentityFile,
    [ValidateRange(10,1000)][int]$Nodes = 10,
    [uint64]$Seed = 42,
    [ValidateRange(0,100)][int]$Loss = 20,
    [ValidateRange(1,64)][int]$Rounds = 48,
    [switch]$Resilience,
    [switch]$Load,
    [switch]$Suite,
    [switch]$KeepPartition,
    [switch]$Trace,
    [ValidatePattern('^[a-zA-Z0-9][a-zA-Z0-9_.-]*$')][string]$DockerContext,
    [switch]$CheckNode
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$server = git -C $root config --local --get lotsofus.simulatorHost
if ($LASTEXITCODE -or $server -notmatch '^[a-zA-Z0-9][a-zA-Z0-9.-]*$') {
    throw 'Set the Linux hostname with git config --local lotsofus.simulatorHost HOST'
}
$remote = "$Login@$server"
$options = @('-o','BatchMode=yes','-o','StrictHostKeyChecking=yes','-o','ConnectTimeout=10')
if ($IdentityFile) {
    $options += @('-o','IdentitiesOnly=yes','-i',(Resolve-Path -LiteralPath $IdentityFile).Path)
}
if (($Resilience -or $Load) -and (($Resilience -and $Load) -or $Suite -or $KeepPartition -or $Trace -or $CheckNode -or
    $PSBoundParameters.ContainsKey('Nodes') -or $PSBoundParameters.ContainsKey('Loss') -or
    $PSBoundParameters.ContainsKey('Seed') -or $PSBoundParameters.ContainsKey('Rounds'))) {
    throw 'Load and Resilience each use fixed scenarios. Choose just one and omit other scenario options.'
}
$arguments = if ($Suite) { '--suite' } else { "--nodes $Nodes" }
$arguments += " --seed $Seed --loss $Loss --rounds $Rounds"
if ($KeepPartition) { $arguments += ' --keep-partition' }
if ($Trace) { $arguments += ' --trace' }
if ($Resilience) { $arguments = '--resilience' }
if ($Load) { $arguments = '--load' }
$inputs = @('Cargo.toml','Cargo.lock','core/Cargo.toml','api/Cargo.toml','node/Cargo.toml','simulator/Cargo.toml',
    'simulator/Dockerfile','simulator/Dockerfile.dockerignore',
    'simulator/run.sh','simulator/load.sh','simulator/coverage.sh','simulator/fixtures/messages.hex')
foreach ($folder in 'core/src','api/src','node/src','simulator/src','simulator/tests','simulator/examples') {
    $inputs += Get-ChildItem -LiteralPath (Join-Path $root $folder) -Filter '*.rs' -Recurse -File |
        ForEach-Object { [IO.Path]::GetRelativePath($root, $_.FullName).Replace('\','/') }
}
if ($CheckNode) { $inputs += @('node/Dockerfile','node/Dockerfile.dockerignore','node/example.conf','node/smoke.sh') }
$staging = Join-Path $root 'target'
[void][IO.Directory]::CreateDirectory($staging)
$file = Join-Path $staging ('simulator-' + [guid]::NewGuid().ToString('N') + '.tar.gz')
try {
    tar.exe -czf $file -C $root @inputs
    if ($LASTEXITCODE) { throw 'Source packaging failed' }
    $dir = ssh.exe @options $remote 'umask 077; mkdir -p "$HOME/LotsOfUs" && mktemp -d "$HOME/LotsOfUs/build.XXXXXXXX"'
    if ($LASTEXITCODE -or $dir -notmatch '^/home/[a-z_][a-z0-9_-]*/LotsOfUs/build\.[a-zA-Z0-9]{8}$') {
        throw 'Unable to create an isolated Linux workspace'
    }
    scp.exe @options $file "${remote}:$dir/source.tar.gz"
    if ($LASTEXITCODE) { throw 'Source transfer failed' }
    $script = if ($CheckNode) { 'node/smoke.sh' } else { "simulator/run.sh $arguments" }
    $context = if ($DockerContext) { "export DOCKER_CONTEXT=$DockerContext;" } else { '' }
    ssh.exe @options $remote "set -eu; cd $dir; tar -xzf source.tar.gz; $context bash $script"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
} finally {
    if (Test-Path -LiteralPath $file) { Remove-Item -LiteralPath $file }
}
