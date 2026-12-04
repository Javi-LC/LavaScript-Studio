param([switch]$Release, [switch]$Test, [switch]$Smoke, [switch]$LocalTest, [switch]$Curves, [string]$ProjectPath)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo) { $cargo = "$env:USERPROFILE/.cargo/bin/cargo.exe" } else { $cargo = $cargo.Source }
function Invoke-Cargo([string[]]$CargoArgs) {
    $process = Start-Process -FilePath $cargo -ArgumentList $CargoArgs -NoNewWindow -Wait -PassThru
    if ($process.ExitCode -ne 0) { exit $process.ExitCode }
}
if ($Test) { Invoke-Cargo @('fmt', '--all', '--check'); Invoke-Cargo @('test', '--workspace'); Invoke-Cargo @('clippy', '--workspace', '--all-targets', '--', '-D', 'warnings') }
else {
    $buildArgs = @('run', '-p', 'lava-studio', '--bin', 'lava-studio')
    if ($Release) { $buildArgs += '--release' }
    $buildArgs += '--'
    if ($Smoke) { $buildArgs += '--smoke-test' }
    if ($LocalTest) { $buildArgs += '--local-test' }
    if ($Curves) { $buildArgs += '--curves' }
    if ($ProjectPath) { $buildArgs += ('"' + $ProjectPath + '"') }
    Invoke-Cargo $buildArgs
}
exit 0
