# Builds Rust Anchor Kit (kit/) and puts it where the launcher embeds it: src-tauri/resources/mods/anchorkit.jar,
# with its version in anchorkit.version. build.ps1 runs it before every build; Gradle skips the work when kit/ has
# not changed. -Selftest first runs the kit's self-test in a hidden, silent game (capped at ten minutes).
param([switch]$Selftest)
$ErrorActionPreference = "Stop"

$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$gradleArgs = @("--console=plain")

# Minecraft 26.x and its mods need Java 25: keep a JAVA_HOME that is one, else use the usual install
function Test-Jdk25([string]$jdk) {
    if (-not $jdk) { return $false }
    $release = Join-Path $jdk "release"
    return (Test-Path $release) -and ((Get-Content $release -Raw) -match 'JAVA_VERSION="(2[5-9]|[3-9]\d)')
}
if (-not (Test-Jdk25 $env:JAVA_HOME)) {
    $usual = "C:\Program Files\Java\jdk-25"
    if (-not (Test-Jdk25 $usual)) { throw "Rust Anchor Kit needs a Java 25 JDK: set JAVA_HOME to one" }
    $env:JAVA_HOME = $usual
}

# The Java launcher cannot read a path with non-ASCII letters in it, so such a checkout is mapped to a drive letter;
# a synced (OneDrive) one keeps Gradle's caches and output under the Gradle user home, out of the sync's way.
$work = $root
if ($root -match '[^\x00-\x7F]') {
    $drive = $null
    foreach ($line in (subst)) {
        # subst prints the letters its console cannot show as "?", so each "?" stands for any one letter here
        if ($line -match '^([A-Z]:)\\: => (.+)$') {
            $letter = $Matches[1]
            $pattern = [Management.Automation.WildcardPattern]::Escape($Matches[2].TrimEnd('\')).Replace('`?', '?')
            if ($root.TrimEnd('\') -like $pattern -and (Test-Path "$letter\scripts\build-kit.ps1")) { $drive = $letter }
        }
    }
    if (-not $drive) {
        $drive = @("K:", "L:", "Q:", "W:") | Where-Object { -not (Test-Path "$_\") } | Select-Object -First 1
        if (-not $drive) { throw "no free drive letter to map $root to" }
        subst $drive $root
    }
    $work = "$drive\"
}
# the Gradle user home the build itself uses: GRADLE_USER_HOME when it is set, else ~/.gradle
$gradleHome = if ($env:GRADLE_USER_HOME) { $env:GRADLE_USER_HOME } else { Join-Path $HOME ".gradle" }
if ($root -match 'OneDrive') {
    $gradleArgs += @("--project-cache-dir", (Join-Path $gradleHome "anchorkit-project-cache"), "-PexternalBuild")
}
$kit = Join-Path $work "kit"
$build = if ($root -match 'OneDrive') { Join-Path $gradleHome "anchorkit-build" } else { Join-Path $kit "build" }

$version = ((Get-Content (Join-Path $kit "gradle.properties")) | Where-Object { $_ -match '^version\s*=' }) -replace '^version\s*=\s*', ''
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw "kit/gradle.properties has no x.y.z version" }

$wrapper = if ($IsWindows -or $env:OS -eq "Windows_NT") { Join-Path $kit "gradlew.bat" } else { Join-Path $kit "gradlew" }
Push-Location $kit
try {
    if ($Selftest) {
        $process = Start-Process -FilePath $wrapper -ArgumentList ($gradleArgs + @("runSelftest")) -NoNewWindow -PassThru
        # holding the handle from the start keeps the exit code readable once the process is gone
        $null = $process.Handle
        if (-not $process.WaitForExit(10 * 60 * 1000)) {
            if ($env:OS -eq "Windows_NT") { taskkill /T /F /PID $process.Id | Out-Null } else { $process.Kill($true) }
            throw "the kit's self-test ran past ten minutes and was stopped"
        }
        if ($process.ExitCode -ne 0) { throw "the kit's self-test failed (exit $($process.ExitCode))" }
    }
    & $wrapper @gradleArgs build
    if ($LASTEXITCODE -ne 0) { throw "the kit did not build (exit $LASTEXITCODE)" }
} finally {
    Pop-Location
}

$jar = Join-Path $build "libs/anchorkit-$version.jar"
if (-not (Test-Path $jar)) { throw "the build left no $jar" }
$mods = Join-Path $root "src-tauri/resources/mods"
New-Item -ItemType Directory -Force $mods | Out-Null
$target = Join-Path $mods "anchorkit.jar"
$versionFile = Join-Path $mods "anchorkit.version"
# written only when they change: the launcher's build script recompiles it whenever either file is touched
$same = (Test-Path $target) -and ((Get-FileHash $jar).Hash -eq (Get-FileHash $target).Hash)
if (-not $same) {
    Copy-Item $jar "$target.part" -Force
    Move-Item -Force "$target.part" $target
}
if (-not (Test-Path $versionFile) -or ((Get-Content $versionFile -Raw).Trim() -ne $version)) {
    [System.IO.File]::WriteAllText($versionFile, $version)
}
Write-Output "embedded kit: anchorkit $version$(if ($same) { ' (unchanged)' })"
