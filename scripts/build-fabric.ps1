param([switch]$RunServer, [string]$JavaHome)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '../fabric')
$installed = Get-ChildItem "$env:USERPROFILE/development/java/jdk-21*",'C:/Program Files/Eclipse Adoptium/jdk-21*' -Directory -ErrorAction SilentlyContinue
$candidates = @($JavaHome, $env:JAVA_HOME) + @($installed | ForEach-Object FullName)
$jdk = $candidates | Where-Object { $_ -and (Test-Path "$_/release") -and (Select-String -Path "$_/release" -Pattern '^JAVA_VERSION="21\.' -Quiet) } | Select-Object -First 1
if (-not $jdk) { throw 'Instala JDK 21 y define JAVA_HOME o usa -JavaHome <directorio>.' }
$env:JAVA_HOME = $jdk
$env:Path = "$env:JAVA_HOME/bin;$env:Path"
$java = Join-Path $env:JAVA_HOME 'bin/java.exe'
$wrapper = Join-Path $PWD 'gradle/wrapper/gradle-wrapper.jar'
$task = if ($RunServer) { 'runServer' } else { 'build' }
$arguments = @('-classpath', ('"' + $wrapper + '"'), 'org.gradle.wrapper.GradleWrapperMain', $task, '--console=plain')
$process = Start-Process -FilePath $java -ArgumentList $arguments -NoNewWindow -Wait -PassThru
if ($process.ExitCode -ne 0) { exit $process.ExitCode }
exit 0
