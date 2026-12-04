$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo) { $cargo = "$env:USERPROFILE/.cargo/bin/cargo.exe" } else { $cargo = $cargo.Source }
$process = Start-Process -FilePath $cargo -ArgumentList @('build', '--release', '-p', 'lava-studio', '--bins') -NoNewWindow -Wait -PassThru
if ($process.ExitCode -ne 0) { exit $process.ExitCode }
& (Join-Path $PSScriptRoot 'build-fabric.ps1')
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Set-Location (Join-Path $PSScriptRoot '..')
$destination = 'dist/LavaScript-Studio-0.2.0'
New-Item -ItemType Directory -Force "$destination/examples", "$destination/mods", "$destination/docs" | Out-Null
Copy-Item target/release/lava-studio.exe,target/release/lava-probe.exe,target/release/lava-bench.exe,README.md $destination
Copy-Item examples/*.lava "$destination/examples"
Copy-Item docs/*.md "$destination/docs"
Copy-Item fabric/build/libs/lavascript-fabric-0.2.0.jar "$destination/mods"
@'
LavaScript Studio 0.2.0 - Windows x64

Open lava-studio.exe. Use File/Open to load examples/animated-v2.lava.
Space plays the local preview. Fabric execution is a separate explicit action.

The mods folder contains the server-only mod for Minecraft Java 1.21.1.
It requires Fabric Loader >=0.16.14, Fabric API 0.116.7+1.21.1 and Java 21.
See README.md and docs/ for setup, controls and current limitations.
'@ | Set-Content "$destination/START.txt" -Encoding UTF8
Compress-Archive -Path "$destination/*" -DestinationPath "$destination-windows-x64.zip" -Force
Write-Output "Paquete: $destination-windows-x64.zip"
