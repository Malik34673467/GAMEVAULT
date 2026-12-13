# GAMEVAULT Remote (Android)

Die Handy-App zu GAMEVAULT. Sie verbindet sich verschlüsselt mit der Desktop-App im
eigenen WLAN. Es gibt keinen Cloud-Dienst und kein Konto.

- **Übersicht:** CPU, GPU, RAM, VRAM, GPU-Temperatur, Laufwerke, Laufzeit, laufende Spiele und Programme
- **Steuerung:** Spiele starten, freigegebene Programme starten, Herunterfahren/Neustart (mit 30 s zum Abbrechen)
- **Downloads:** Downloads des GAMEVAULT-Download-Managers ansehen, hinzufügen, pausieren, fortsetzen und abbrechen
- **Bildschirm:** den Handybildschirm live an den PC senden (H.264, 480p–1080p, 30/60 fps) – mit Ton ab Android 10;
  die Qualität passt sich automatisch ans WLAN an
- **Mehr:** Zwischenablage Handy ↔ PC, Benachrichtigungen pro Art ein/aus, Hintergrundverbindung, Entkoppeln
- **Vom PC aus:** Handy klingeln lassen, Text/Link aufs Handy schicken, trennen; der PC sieht Akku und Versionen

## Installieren

1. Lade `GAMEVAULT-Remote-<version>.apk` aus dem GitHub-Release aufs Handy.
2. Öffne die Datei. Android fragt, ob dein Browser bzw. Dateimanager Apps installieren darf → erlauben.
3. Am PC: GAMEVAULT → **Remote** → „Remote aktivieren“ → „Handy koppeln“.
4. In der App „QR-Code scannen“ und am PC auf **Erlauben** klicken.

Beim ersten Einschalten von Remote fragt die Windows-Firewall nach. Erlaube dort **private Netzwerke**.

## Sicherheit

- Die Verbindung läuft über TLS. Das Handy vertraut nur dem Zertifikat, dessen SHA-256 im QR-Code steht (Pinning).
- Der Kopplungscode gilt 2 Minuten und nur für ein Gerät. Jede Kopplung musst du am PC bestätigen.
- Neue Geräte dürfen erst nur **ansehen**. Weitere Rechte gibst du am PC pro Gerät frei.
- Das Handy speichert sein Geheimnis mit einem Schlüssel aus dem Android-Keystore. Der PC speichert nur einen Hash davon.

## Signierschlüssel (einmalig, für Updates ohne Neuinstallation)

Fehlt ein eigener Schlüssel, signiert GitHub die APK bei jedem Build mit einem neuen
Debug-Schlüssel. Die App funktioniert dann trotzdem, aber für jedes Update musst du sie
erst deinstallieren und danach neu koppeln. So legst du einen festen Schlüssel an:

```powershell
# In einem Ordner AUSSERHALB des Projekts (der Schlüssel gehört nicht ins Repository!)
keytool -genkeypair -v -keystore gamevault-remote.jks -alias gamevault -keyalg RSA -keysize 4096 -validity 10000
[Convert]::ToBase64String([IO.File]::ReadAllBytes("gamevault-remote.jks")) | Set-Clipboard
```

`keytool` ist im JDK enthalten, das IntelliJ mitbringt (z. B. `C:\Program Files\JetBrains\...\jbr\bin\keytool.exe`).

Danach auf GitHub unter Repository → Settings → Secrets and variables → Actions diese vier Secrets anlegen:

| Secret | Inhalt |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | der kopierte Base64-Text |
| `ANDROID_KEYSTORE_PASSWORD` | Passwort des Keystores |
| `ANDROID_KEY_ALIAS` | `gamevault` |
| `ANDROID_KEY_PASSWORD` | Passwort des Schlüssels |

Bewahre die `.jks`-Datei und die Passwörter gut auf. Ohne sie lassen sich keine Updates mehr signieren.

## Selbst bauen

Öffne den Ordner `android/` in Android Studio (oder nutze `gradle -p android assembleRelease`).
Benötigt werden JDK 17 und das Android SDK 35.

## Test der Netzwerkschicht

`jvm-test/run.sh` startet einen Test-Server mit Testdaten (`src-tauri/examples/remote_test_server.rs`).
Danach läuft der Netzwerk-Code der App auf einer normalen JVM dagegen: Kopplung, falsches
Zertifikat, falscher Code, Anmeldung, Anfragen, Ereignisse, Rechte, Videoframes und UDP-Suche.
Das Skript braucht `kotlinc`.
