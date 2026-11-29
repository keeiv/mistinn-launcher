# Opens the built launcher's real window with --selftest-window and waits for its page to say how it started (see
# main.rs). Used by CI on every pull request and by the release before anything is published.
#   ./scripts/selftest-window.ps1 [path to mistinn-launcher.exe]
param([string]$Exe = "src-tauri/target/release/mistinn-launcher.exe", [int]$Seconds = 180)
$ErrorActionPreference = "Stop"
if (-not (Test-Path $Exe)) {
    Write-Output "::error::$Exe is not there. The launcher has to be built before it can be opened."
    exit 1
}
$out = New-TemporaryFile
$err = New-TemporaryFile
$process = Start-Process -FilePath $Exe -ArgumentList "--selftest-window" -PassThru -RedirectStandardOutput $out -RedirectStandardError $err
# read the handle now, or the exit code is lost once the process is gone
$null = $process.Handle
$finished = $process.WaitForExit($Seconds * 1000)
if (-not $finished) {
    Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
}
Get-Content $out, $err
if (-not $finished) {
    Write-Output "::error::The launcher's window neither reported in nor closed within $Seconds s. It is either very slow or not there at all."
    exit 1
}
if ($process.ExitCode -ne 0) {
    Write-Output "::error::The launcher's window failed to start (exit $($process.ExitCode)). Its own words are above."
    exit 1
}
Write-Output "window: ok"
