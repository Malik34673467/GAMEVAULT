# GAMEVAULT Remote: build the app, install it on the phone over the USB cable and
# record what the app logs - with the tools of Android Studio (adb, Gradle, its Java).
#
#   cd D:\Projekte\GAMEVAULT\android
#   powershell -ExecutionPolicy Bypass -File .\test-on-phone.ps1
#
# Options:
#   -Seconds 120     how long to record (default: until you press Enter)
#   -NoBuild         only record logs (app already installed)
#
# The logs land in android\logs\ (phone log + copy of the PC log), where Claude can read them.
# Before: on the phone turn on "USB-Debugging" (developer options) and connect the cable.

param(
    [int]$Seconds = 0,
    [switch]$NoBuild
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$logs = Join-Path $here "logs"
New-Item -ItemType Directory -Force -Path $logs | Out-Null

function Say($text, $color = "Gray") { Write-Host $text -ForegroundColor $color }

# ----- Find the tools of Android Studio -------------------------------------------------
$sdk = $env:ANDROID_HOME
if (-not $sdk) { $sdk = $env:ANDROID_SDK_ROOT }
if (-not $sdk) { $sdk = Join-Path $env:LOCALAPPDATA "Android\Sdk" }
$adb = Join-Path $sdk "platform-tools\adb.exe"
if (-not (Test-Path $adb)) {
    $cmd = Get-Command adb.exe -ErrorAction SilentlyContinue
    if ($cmd) { $adb = $cmd.Source }
}
if (-not (Test-Path $adb)) {
    # Installed with "winget install Google.PlatformTools" (PATH not refreshed yet).
    $wl = Join-Path $env:LOCALAPPDATA "Microsoft\WinGet\Links\adb.exe"
    if (Test-Path $wl) { $adb = $wl }
    else {
        $found = Get-ChildItem (Join-Path $env:LOCALAPPDATA "Microsoft\WinGet\Packages") -Recurse -Filter adb.exe -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($found) { $adb = $found.FullName }
    }
}
if (-not (Test-Path $adb)) {
    Say "adb nicht gefunden. In Android Studio: Tools > SDK Manager > SDK Tools > 'Android SDK Platform-Tools' installieren." Red
    exit 1
}
Say "adb: $adb"

if (-not $env:JAVA_HOME) {
    foreach ($j in @("$env:ProgramFiles\Android\Android Studio\jbr", "$env:ProgramFiles\Android\Android Studio\jre", "$env:LOCALAPPDATA\Programs\Android Studio\jbr")) {
        if (Test-Path (Join-Path $j "bin\java.exe")) { $env:JAVA_HOME = $j; break }
    }
}
if ($env:JAVA_HOME) { Say "Java: $env:JAVA_HOME" }
if (-not (Test-Path (Join-Path $here "local.properties"))) {
    # Gradle needs to know where the Android SDK is.
    "sdk.dir=" + $sdk.Replace("\", "\\") | Set-Content -Encoding ASCII (Join-Path $here "local.properties")
}

# ----- Phone on the cable? -----------------------------------------------------------
$list = & $adb devices
$phones = @($list | Select-String "`tdevice$")
if ($phones.Count -eq 0) {
    if ($list | Select-String "unauthorized") {
        Say "Auf dem Handy 'USB-Debugging zulassen' bestaetigen und das Skript neu starten." Yellow
    } else {
        Say "Kein Handy gefunden. USB-Debugging einschalten (Einstellungen > Entwickleroptionen) und Kabel anstecken." Yellow
    }
    exit 1
}
Say ("Handy: " + (& $adb shell getprop ro.product.model).Trim() + ", Android " + (& $adb shell getprop ro.build.version.release).Trim()) Green

# ----- Build and install ------------------------------------------------------------------
if (-not $NoBuild) {
    Say "Baue die App (beim ersten Mal laedt Gradle einige Minuten) ..." Cyan
    Push-Location $here
    try {
        & .\gradlew.bat assembleDebug --console=plain
        if ($LASTEXITCODE -ne 0) { Say "Bauen fehlgeschlagen - die Meldungen oben an Claude schicken." Red; exit 1 }
    } finally { Pop-Location }
    $apk = Get-ChildItem (Join-Path $here "app\build\outputs\apk\debug") -Filter *.apk | Select-Object -First 1
    Say "Installiere $($apk.Name) ..." Cyan
    $out = & $adb install -r -d $apk.FullName 2>&1
    Say ($out | Out-String)
    if ($out -match "INSTALL_FAILED_UPDATE_INCOMPATIBLE") {
        Say "Die installierte App hat eine andere Signatur. Einmal deinstallieren:  & '$adb' uninstall com.gamevault.remote  - dann das Skript neu starten (danach neu koppeln)." Yellow
        exit 1
    }
}

# USB connection to GAMEVAULT (works also without Wi-Fi).
& $adb reverse tcp:47820 tcp:47820 | Out-Null

# ----- Record --------------------------------------------------------------------------
$stamp = Get-Date -Format "yyyy-MM-dd_HH-mm-ss"
$phoneLog = Join-Path $logs "phone-$stamp.txt"
& $adb logcat -c
& $adb shell am start -n com.gamevault.remote/.MainActivity | Out-Null
Start-Sleep -Seconds 2
$appPid = (& $adb shell pidof com.gamevault.remote).Trim()
Say "Nehme auf: $phoneLog" Green
$lcArgs = @("logcat", "-v", "time")
if ($appPid) { $lcArgs += @("--pid=$appPid") }
$proc = Start-Process -FilePath $adb -ArgumentList $lcArgs -RedirectStandardOutput $phoneLog -NoNewWindow -PassThru

# Taps every tab once and keeps a screenshot plus the view tree of the app
# (every view with visibility, position and size).
Start-Sleep -Seconds 6
$size = (& $adb shell wm size) -join " "
$sm = [regex]::Match($size, "(\d+)x(\d+)\s*$")
$w = 1440; $h = 3120
if ($sm.Success) { $w = [int]$sm.Groups[1].Value; $h = [int]$sm.Groups[2].Value }
$tabs = @("Start", "Spiele", "Downloads", "Bildschirm", "Mehr")
function Capture($name) {
    & $adb shell dumpsys activity top | Out-File -Encoding utf8 (Join-Path $logs "views-$stamp-$name.txt")
    & $adb shell screencap -p /sdcard/gv-shot.png
    & $adb pull /sdcard/gv-shot.png (Join-Path $logs "screen-$stamp-$name.png") | Out-Null
}
Capture "0-open"
for ($k = 0; $k -lt $tabs.Count; $k++) {
    # Navigation bar: 5 equal parts, about 89 % down the screen.
    $x = [int]($w * (0.035 + 0.93 * ($k + 0.5) / 5))
    $y = [int]($h * 0.893)
    & $adb shell input tap $x $y
    Start-Sleep -Seconds 3
    Capture ("" + ($k + 1) + "-" + $tabs[$k])
    Say ("Tab " + $tabs[$k] + " aufgenommen")
}
& $adb shell input tap ([int]($w * 0.128)) ([int]($h * 0.893))

if ($Seconds -gt 0) {
    Say "Benutze jetzt die App. Aufnahme laeuft $Seconds Sekunden ..."
    Start-Sleep -Seconds $Seconds
} else {
    Read-Host "Benutze jetzt die App. Enter druecken, wenn du fertig bist"
}
Stop-Process -Id $proc.Id -ErrorAction SilentlyContinue

# Crashes of any app process (also when the app restarted with another pid).
& $adb logcat -d -b crash -v time | Out-File -Encoding utf8 (Join-Path $logs "phone-$stamp-crash.txt")

# Copy of the PC log (GAMEVAULT desktop app).
$pcLog = Join-Path $env:LOCALAPPDATA "com.gamevault.desktop\logs\GAMEVAULT.log"
if (Test-Path $pcLog) { Copy-Item $pcLog (Join-Path $logs "pc-$stamp.log") }

Say ""
Say "Fertig. Logs liegen in $logs" Green
Say "Sag Claude einfach: 'Logs sind da' - Claude liest sie direkt aus dem Projektordner." Green
