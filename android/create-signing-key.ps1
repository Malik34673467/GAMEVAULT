# GAMEVAULT Remote - creates the ONE signing key for the Android app (run once).
#
# Why: Android installs an app update over the old app only when both are signed with
# the same key. Without a fixed key every GitHub build had a new one, so the old app
# had to be uninstalled - and that deleted the pairing with the PC.
#
# What this does:
#   1. creates  %USERPROFILE%\GAMEVAULT-Signierschluessel\gamevault-remote.jks  (+ password file)
#      - never overwrites an existing key (a new key would break updates again)
#   2. optionally stores the 4 GitHub secrets with the GitHub CLI (gh), otherwise shows them
#   3. lets Android Studio builds use the same key (~/.gradle/gradle.properties)
#
# Run in PowerShell:   powershell -ExecutionPolicy Bypass -File android\create-signing-key.ps1

$ErrorActionPreference = "Stop"
$repo = "Malik34673467/GAMEVAULT"
$dir = Join-Path $env:USERPROFILE "GAMEVAULT-Signierschluessel"
$jks = Join-Path $dir "gamevault-remote.jks"
$pwFile = Join-Path $dir "passwort.txt"
$alias = "gamevault"

function Find-Keytool {
    $candidates = @()
    if ($env:JAVA_HOME) { $candidates += (Join-Path $env:JAVA_HOME "bin\keytool.exe") }
    $candidates += "C:\Program Files\Android\Android Studio\jbr\bin\keytool.exe"
    $candidates += Get-ChildItem -Path (Join-Path $env:USERPROFILE ".jdks") -Filter keytool.exe -Recurse -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName }
    $candidates += Get-ChildItem -Path "C:\Program Files\JetBrains" -Filter keytool.exe -Recurse -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName }
    $candidates += Get-ChildItem -Path "C:\Program Files\Java", "C:\Program Files\Eclipse Adoptium", "C:\Program Files\Microsoft" -Filter keytool.exe -Recurse -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName }
    $cmd = Get-Command keytool -ErrorAction SilentlyContinue
    if ($cmd) { $candidates += $cmd.Source }
    foreach ($c in $candidates) { if ($c -and (Test-Path $c)) { return $c } }
    return $null
}

function New-Password {
    $chars = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789".ToCharArray()
    $bytes = New-Object byte[] 28
    [System.Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
    return -join ($bytes | ForEach-Object { $chars[$_ % $chars.Length] })
}

New-Item -ItemType Directory -Force -Path $dir | Out-Null

if (Test-Path $jks) {
    Write-Host "Es gibt schon einen Schluessel: $jks" -ForegroundColor Yellow
    Write-Host "Er wird NICHT ersetzt (ein neuer Schluessel wuerde Updates wieder kaputt machen)."
    if (-not (Test-Path $pwFile)) { throw "Die Datei passwort.txt fehlt neben dem Schluessel - ohne Passwort geht es nicht weiter." }
    $password = (Get-Content $pwFile | Where-Object { $_ -like "Passwort:*" } | Select-Object -First 1).Substring(9).Trim()
} else {
    $keytool = Find-Keytool
    if (-not $keytool) { throw "keytool nicht gefunden. Installiere Android Studio oder ein JDK (IntelliJ bringt eins mit) und starte das Skript erneut." }
    Write-Host "keytool: $keytool"
    $password = New-Password
    & $keytool -genkeypair -keystore $jks -storetype PKCS12 -alias $alias -keyalg RSA -keysize 4096 -validity 10000 `
        -storepass $password -keypass $password -dname "CN=GAMEVAULT Remote, O=Lauch Studio, C=DE" | Out-Null
    if (-not (Test-Path $jks)) { throw "keytool hat keinen Schluessel erstellt." }
    @(
        "GAMEVAULT Remote - Android-Signierschluessel",
        "Datei: $jks",
        "Alias: $alias",
        "Passwort: $password",
        "",
        "GUT AUFBEWAHREN (z. B. zusaetzlich auf einem USB-Stick). Nie ins Projekt oder auf GitHub hochladen.",
        "Ohne diese Datei + Passwort koennen keine Updates der Handy-App mehr signiert werden."
    ) | Set-Content -Path $pwFile -Encoding UTF8
    Write-Host "Schluessel erstellt: $jks" -ForegroundColor Green
}

$b64 = [Convert]::ToBase64String([IO.File]::ReadAllBytes($jks))

# --- GitHub secrets -------------------------------------------------------------
$gh = Get-Command gh -ErrorAction SilentlyContinue
$done = $false
if ($gh) {
    $answer = Read-Host "GitHub CLI gefunden. Die 4 Secrets jetzt in $repo speichern? (j/n)"
    if ($answer -match "^[jJyY]") {
        & gh secret set ANDROID_KEYSTORE_BASE64 --repo $repo --body $b64
        & gh secret set ANDROID_KEYSTORE_PASSWORD --repo $repo --body $password
        & gh secret set ANDROID_KEY_ALIAS --repo $repo --body $alias
        & gh secret set ANDROID_KEY_PASSWORD --repo $repo --body $password
        if ($LASTEXITCODE -ne 0) { throw "gh konnte die Secrets nicht speichern (angemeldet? 'gh auth login')." }
        Write-Host "Secrets gespeichert." -ForegroundColor Green
        $done = $true
    }
}
if (-not $done) {
    Write-Host ""
    Write-Host "Lege auf GitHub unter  Settings > Secrets and variables > Actions > New repository secret  an:" -ForegroundColor Cyan
    Write-Host "  ANDROID_KEYSTORE_BASE64   = (liegt jetzt in der Zwischenablage - einfach einfuegen)"
    Write-Host "  ANDROID_KEYSTORE_PASSWORD = $password"
    Write-Host "  ANDROID_KEY_ALIAS         = $alias"
    Write-Host "  ANDROID_KEY_PASSWORD      = $password"
    Set-Clipboard -Value $b64
    Write-Host "(Das Passwort steht auch in $pwFile)"
}

# --- Android Studio: same key for local builds ---------------------------------------
$gradleDir = Join-Path $env:USERPROFILE ".gradle"
New-Item -ItemType Directory -Force -Path $gradleDir | Out-Null
$props = Join-Path $gradleDir "gradle.properties"
$lines = @()
if (Test-Path $props) { $lines = Get-Content $props | Where-Object { $_ -notmatch "^gamevault(Keystore|KeystorePassword|KeyAlias|KeyPassword)=" } }
$lines += "gamevaultKeystore=" + ($jks -replace "\\", "/")
$lines += "gamevaultKeystorePassword=$password"
$lines += "gamevaultKeyAlias=$alias"
$lines += "gamevaultKeyPassword=$password"
# Gradle reads properties as ISO-8859-1: write without BOM (PowerShell 5.1 "UTF8" would add one).
[IO.File]::WriteAllLines($props, [string[]]$lines, [Text.Encoding]::GetEncoding(28591))
Write-Host "Android Studio nutzt jetzt denselben Schluessel ($props)." -ForegroundColor Green
Write-Host ""
Write-Host "Fertig. Wichtig: Beim ERSTEN Update auf eine Version mit diesem Schluessel musst du die App noch einmal"
Write-Host "deinstallieren und neu koppeln. Danach installieren sich alle Updates einfach darueber."
