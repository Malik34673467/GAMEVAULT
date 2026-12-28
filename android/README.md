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
- **Seit 0.9.0:**
  - Spiele schließen (erst höflich, Erzwingen nur nach Rückfrage), PC sperren, ganze Bibliothek mit Installationsstatus
  - **Dateien** (Mehr → Dateien): an den PC senden und aus dem PC-Ordner „Freigaben“ laden – fortsetzbar, mit Prüfsumme
  - **PC-Module** (Mehr → PC-Module): Statistik, Erfolge, Spielstände sichern, Automatisierungen ausführen,
    Guardian-Prüfung, ausgewählte GAMEVAULT-Einstellungen
  - **PC-Bildschirm ansehen** (Bildschirm → PC-Bildschirm öffnen), Qualität Mobil/Mittel/Hoch, Pause, Monitorwechsel
  - **Handy mit der PC-Maus steuern**, während das Handy seinen Bildschirm teilt (siehe unten)
  - **Unterwegs über mobile Daten** mit Tailscale (siehe unten)
- **Seit 1.0.0:** Widget für den Startbildschirm (PC-Status, laufendes Spiel, Temperaturen), Tresor-Animation beim
  Öffnen und Update-Bildschirm mit Fortschritt
- **Seit 1.1.0** (Mehr → „Mit dem PC teilen“, beides abschaltbar):
  - **Neueste Fotos am PC zeigen:** Der PC bekommt kleine Vorschauen, das Original erst nach einem Klick dort. Aus, bis du
    es einschaltest und Android das Recht „Fotos“ gibst. „Nur ausgewählte Fotos“ genügt.
  - **Zwischenablage abgleichen**, wenn es auch am PC eingeschaltet ist
  - Hinweis, wenn der PC den geteilten Bildschirm aufnimmt oder Remote nach Zeitplan Pause macht

## Installieren

1. Lade `GAMEVAULT-Remote-<version>.apk` aus dem GitHub-Release aufs Handy.
2. Öffne die Datei. Android fragt, ob dein Browser bzw. Dateimanager Apps installieren darf → erlauben.
3. Am PC: GAMEVAULT → **Remote** → „Remote aktivieren“ → „Handy koppeln“.
4. In der App „QR-Code scannen“ und am PC auf **Erlauben** klicken.

Beim ersten Einschalten von Remote fragt die Windows-Firewall nach. Erlaube dort **private Netzwerke**.

## Widget

In der App **Mehr → Widget** antippen, oder den Startbildschirm gedrückt halten → Widgets → GAMEVAULT Remote. Das Widget
übernimmt die Farben der App. Ein Tipp darauf öffnet sie, der runde Pfeil fragt den PC sofort. Ohne Verbindung steht
dort, wann der PC zuletzt an war.

## Sicherheit

- Die Verbindung läuft über TLS. Das Handy vertraut nur dem Zertifikat, dessen SHA-256 im QR-Code steht (Pinning).
- Der Kopplungscode gilt 2 Minuten und nur für ein Gerät. Jede Kopplung musst du am PC bestätigen.
- Neue Geräte dürfen erst nur **ansehen**. Weitere Rechte gibst du am PC pro Gerät frei.
- Das Handy speichert sein Geheimnis mit einem Schlüssel aus dem Android-Keystore. Der PC speichert nur einen Hash davon.
- Der PC antwortet nur Geräten aus dem Heimnetz, per Kabel oder über Tailscale. Nach 8 falschen Anmeldungen ist eine
  Adresse mindestens 5 Minuten gesperrt; „Handy koppeln“ am PC hebt die Sperre auf.

## Handy vom PC aus steuern (einmal einrichten)

1. Android-Einstellungen → **Bedienungshilfen** → *Installierte Apps / Heruntergeladene Apps* → **GAMEVAULT-Steuerung** einschalten.
   - Android 13 und neuer: Ist der Schalter ausgegraut, zuerst Einstellungen → Apps → GAMEVAULT Remote → ⋮ (oben rechts)
     → **Eingeschränkte Einstellungen zulassen**, dann noch einmal.
2. Bildschirm teilen starten, am PC auf **Handy steuern** klicken und am Handy **Erlauben** tippen.

Jede Sitzung musst du am Handy neu erlauben. Solange sie läuft, sind ein lila Rahmen und ein **Beenden**-Knopf zu sehen.
Sie endet auch, wenn das Teilen endet oder die Verbindung abbricht. Die Bedienungshilfe liest keine Inhalte anderer Apps
und sendet nichts – sie führt nur Tippen, Wischen und Text vom PC aus.

## Unterwegs (mobile Daten)

Installiere [Tailscale](https://tailscale.com) auf PC und Handy und melde beide mit demselben Konto an. GAMEVAULT erkennt
die Tailscale-Adresse des PCs selbst (Remote-Seite am PC: „Unterwegs erreichbar über Tailscale“) und das Handy nutzt sie,
wenn das WLAN fehlt. Die Verbindung bleibt zusätzlich mit dem gekoppelten Zertifikat verschlüsselt.

## Signierschlüssel (einmalig, Pflicht für den APK-Build)

Android installiert ein Update nur über die alte App, wenn beide mit **demselben Schlüssel**
signiert sind. Ohne festen Schlüssel musste man die App für jedes Update deinstallieren – und
dabei ging die Kopplung verloren. Deshalb baut GitHub die APK seit 0.8.2 **nur noch mit festem
Schlüssel** (ohne bricht der Build mit einer Erklärung ab).

Einmal in PowerShell im Projektordner ausführen:

```powershell
powershell -ExecutionPolicy Bypass -File android\create-signing-key.ps1
```

Das Skript

- sucht `keytool` (JDK von Android Studio/IntelliJ),
- legt den Schlüssel **außerhalb des Projekts** an: `%USERPROFILE%\GAMEVAULT-Signierschluessel\`
  (`gamevault-remote.jks` + `passwort.txt`) – ein vorhandener Schlüssel wird nie überschrieben,
- trägt die vier GitHub-Secrets ein, wenn die GitHub-CLI (`gh`) angemeldet ist – sonst zeigt es
  sie an, und du legst sie unter Repository → Settings → Secrets and variables → Actions an:

| Secret | Inhalt |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | Base64 der `.jks`-Datei (liegt in der Zwischenablage) |
| `ANDROID_KEYSTORE_PASSWORD` | Passwort aus `passwort.txt` |
| `ANDROID_KEY_ALIAS` | `gamevault` |
| `ANDROID_KEY_PASSWORD` | Passwort aus `passwort.txt` |

- schreibt den Schlüssel in `%USERPROFILE%\.gradle\gradle.properties`, damit auch Android Studio
  mit ihm signiert (APKs aus Android Studio und von GitHub installieren dann übereinander).

**Sichere den Ordner `GAMEVAULT-Signierschluessel`** (z. B. auf einem USB-Stick). Ohne ihn lassen sich
keine Updates mehr signieren. Er gehört nie ins Repository und an niemanden.

Beim Wechsel auf den festen Schlüssel muss die alte App **ein letztes Mal** deinstalliert werden.
Danach bleiben Updates und Kopplung erhalten.

## Handy wird wiedererkannt

Das Handy schickt beim Koppeln eine feste Kennung (SHA-256 der Android-ID dieser App – die
Android-ID selbst verlässt das Handy nie). Koppelst du dasselbe Handy erneut (z. B. nach einer
Neuinstallation), übernimmt der PC den alten Eintrag mit Name, Rechten und Einstellungen und zeigt
das im Bestätigungsfenster an, statt ein zweites Gerät anzulegen.

## QR-Scanner

Eigener Kamera-Bildschirm (Camera2 + ZXing-Kern) statt der alten Scanner-Bibliothek, die auf
neueren Samsung-Handys nur ein schwarzes Bild zeigte. Mit Taschenlampe, klarer Fehlermeldung,
„Kamera erlauben“ / „App-Einstellungen öffnen“ nach einer Ablehnung und „Ohne Kamera verbinden“
(Code von Hand eingeben).

## Selbst bauen

Öffne den Ordner `android/` in Android Studio (oder nutze `gradle -p android assembleRelease`).
Benötigt werden JDK 17 und das Android SDK 35.

## Test der Netzwerkschicht

`jvm-test/run.sh` startet einen Test-Server mit Testdaten (`src-tauri/examples/remote_test_server.rs`).
Danach läuft der Netzwerk-Code der App auf einer normalen JVM dagegen: Kopplung, falsches
Zertifikat, falscher Code, Anmeldung, Anfragen, Ereignisse, Rechte, Videoframes und UDP-Suche.
Das Skript braucht `kotlinc`.

`jvm-test/gestures.sh` prüft, wie Maus- und Tastatureingaben vom PC zu Fingergesten werden.

`jvm-test/scan.sh` prüft den QR-Erkenner mit erzeugten Kamerabildern (normal, Zeilen-Padding,
gedreht, invertiert, verrauscht, klein, leer) und misst die Zeit pro Bild.

## Auf dem eigenen Handy testen (Android Studio)

Das Skript nutzt die Werkzeuge von Android Studio (adb, Gradle, Java) – Android Studio muss nicht geöffnet sein.

1. Am Handy **USB-Debugging** einschalten (Einstellungen → Telefoninfo → 7× auf „Buildnummer“ → Entwickleroptionen).
2. Handy per Kabel anschließen, „USB-Debugging zulassen“ bestätigen.
3. In PowerShell:
   ```powershell
   cd D:\Projekte\GAMEVAULT\android
   powershell -ExecutionPolicy Bypass -File .\test-on-phone.ps1
   ```
4. App benutzen, danach Enter drücken. Die Protokolle liegen in `android\logs` (wird nicht eingecheckt).

## Per Kabel verbinden

Mit eingeschaltetem USB-Debugging richtet GAMEVAULT die Verbindung über das Kabel selbst ein (Remote-Seite am PC
zeigt „Verbunden per Kabel“). Ohne Entwickleroptionen: am Handy **USB-Tethering** einschalten.
