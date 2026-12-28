# Bekannte Einschränkungen (Stand 1.1.0)

## Neu in 1.1.0

- **Zwischenablage vom Handy zum PC** geht nur, solange die App am Handy offen ist: Android lässt Apps im Hintergrund die
  Zwischenablage nicht lesen. Vom PC zum Handy geht es, solange das Handy verbunden ist. Nur Text, bis 100.000 Zeichen.
- **Kopierte Passwörter** werden nur erkannt, wenn der Passwort-Manager sie als geheim markiert. Die bekannten tun das.
- **Kleines Fenster:** Über Spielen im exklusiven Vollbild zeigt Windows keine anderen Fenster. Im Modus „randlos“ geht es.
- **Aufnahmen** sind MP4, wenn die WebView2-Runtime das kann, sonst WebM. Dreht sich das Handy, bleibt das Format des
  Videos gleich und das Bild wird mit Rand eingepasst.
- **Fotos am PC** zeigt nur Bilder, keine Videos. Wählst du in Android nur einzelne Fotos aus, sieht der PC genau diese.
- **Zeitplan:** Umgeschaltet wird bis zu 15 Sekunden nach der eingestellten Zeit.
- **Tag und Nacht:** Auf- und Untergang sind für Deutschland gerechnet, nicht für deinen genauen Ort.
- **Tresorraum** braucht eine Grafikkarte mit WebGL 2. Ohne sie bleiben Karten, Liste und Regal.

## Neu in 1.0.0

- **Durchspielzeit** trägst du einmal von Hand ein (Knopf „Bei HowLongToBeat nachschlagen“). HowLongToBeat bietet
  Programmen keinen offiziellen Zugang, und GAMEVAULT liest die Seite nicht heimlich aus.
- **Discord-Status** braucht eine eigene Application ID (kostenlos, einmalig). Eine gemeinsame ID für alle gibt es bewusst
  nicht. Der Status läuft nur über die Discord-App auf demselben PC, nicht über Discord im Browser.
- **Mods zwischen Spieldateien** erkennt GAMEVAULT an Datum, Dateityp und der Windows-Markierung „aus dem Internet“.
  Wurde das ganze Spiel kopiert oder verschoben, fehlen diese Hinweise zum Teil – dann fragt es häufiger „Ist das eine
  Mod?“. Mods, die eine **Spieldatei überschrieben** haben, lassen sich nicht abschalten; zurück geht es nur über die
  Dateiprüfung des Launchers (Steam: Eigenschaften → Installierte Dateien → Überprüfen).
- **Jahresrückblick:** zählt nur Zeit, die GAMEVAULT selbst erfasst hat. Gesamtstunden aus Steam haben kein Datum.
- **Video als Hintergrund:** MP4 (H.264) und WebM. HEVC/H.265 und MKV spielt die Oberfläche meist nicht ab. Videos über
  100 MB kommen nicht mit in eine Design-Datei.
- **App-Symbol:** Fenster, Taskleiste, Infobereich und Verknüpfungen, die GAMEVAULT starten, wechseln die Farbe. Angeheftete
  Symbole zeigt Windows manchmal erst nach einem Neustart neu. Das Symbol der `.exe`-Datei selbst bleibt violett.
- **Handy-Widget:** Solange die App mit dem PC verbunden ist, ist der Stand aktuell. Ohne Hintergrundverbindung fragt es
  etwa jede halbe Stunde nach (im Ruhezustand seltener) und zeigt sonst, wann der PC zuletzt an war.

## Noch nicht gebaut

Mögliche spätere Erweiterungen: weitere Bildquellen (z. B. SteamGridDB) für Spiele, die es nicht auf Steam gibt, echte
Listen-Virtualisierung für sehr große Bibliotheken, Mod-Profile.

## Plattformen

- **Steam ohne API-Schlüssel:** übernommen werden installierte Spiele und Spiele, die mit diesem Steam-Konto auf
  diesem PC gespielt wurden. Die komplette Bibliothek (auch nie gestartete Spiele) gibt es nur mit API-Schlüssel.
  Dafür müssen im Steam-Profil die „Spieldetails“ öffentlich sein.
- **Steam-Spielzeit** hat keinen Tagesverlauf. Diagramme zeigen daher nur Sitzungen, die GAMEVAULT selbst erfasst hat.
- **Epic, Ubisoft, EA, GOG, Xbox, Battle.net:** nur installierte Spiele werden erkannt. Bibliothekslisten, Spielzeit,
  Erfolge und Bilder dieser Launcher sind nicht frei zugänglich und werden nicht übernommen (eigene Bilder gehen immer).
- **EA App** wird über `origin2://` gestartet, **Battle.net** über `battlenet://<Produktcode>`; für unbekannte
  Battle.net-Produkte öffnet sich nur Battle.net. Beides ist auf Windows noch nicht mit echten Launchern bestätigt.
- **Xbox/Store-Spiele** werden nur in `XboxGames`-Ordnern gefunden (Standard für PC Game Pass seit 2021). Ältere
  Store-Spiele unter `WindowsApps` sind geschützt und werden nicht erkannt.
- **Erfolge** gibt es nur für Steam. Steam-Level und Abzeichen brauchen ein öffentliches Steam-Profil.
- **Bilder für Nicht-Steam-Spiele** kommen aus dem Steam-Store, wenn es dort ein Spiel mit exakt gleichem Namen gibt.
  Spiele, die es nicht auf Steam gibt (z. B. Fortnite), bleiben ohne Bild – eigene Bilder gehen immer.
- **Roblox:** Erkannt werden Spiele, die in den Roblox-Protokollen stehen. Roblox löscht alte Protokolle nach einigen
  Tagen; GAMEVAULT merkt sich jede gelesene Sitzung, aber Spielzeit von vor der ersten Installation von GAMEVAULT 0.5.0
  ist nur so weit vorhanden, wie die Protokolle zurückreichen. Roblox-Studio-Protokolle werden ignoriert.

## Galerie

- Vorschaubilder werden für PNG, JPG und WEBP erzeugt; BMP/GIF werden direkt angezeigt.
- Videos werden im Programm abgespielt, wenn Windows das Format kann (MP4/WEBM); MKV ggf. nur über „Öffnen“.
- Zuordnung zu Spielen: Steam-Screenshots über die App-ID, andere Dateien über Datei- oder Ordnernamen
  (z. B. „Cyberpunk 2077 2026-12-01 …png“ von der Xbox Game Bar). Falsche Zuordnungen lassen sich ändern und bleiben dann.

## Datensicherung

- Gesichert wird die GAMEVAULT-Datenbank und eigene Bilder. Steam-Bilder werden nach einer Wiederherstellung neu geladen.
- Der Steam-API-Schlüssel liegt in Windows (nicht in der Sicherung) und muss nach einer Windows-Neuinstallation neu eingetragen werden.

## Aktuelle Einschränkungen

- **Spiele mit Adminrechten:** Läuft ein Spiel mit erhöhten Rechten, kann Windows GAMEVAULT den Programmpfad
  verweigern. Dann hilft ein eigener Prozessname im Statistik-Tab (Abgleich über den Namen).
- **Anti-Cheat-Spiele** (z. B. mit BattlEye/EasyAntiCheat) werden nur über ihren Prozess beobachtet – GAMEVAULT
  greift nie in Spielprozesse ein.
- **Auto-Updater:** In 0.3.0 war das Update-Plugin nicht aktiv. 0.4.0 musste daher einmal von Hand installiert werden;
  ab 0.4.0 kommen Updates über die App. Windows zeigt beim Installieren kurz das Setup-Fenster (passiver Modus).
- **Mods:** GAMEVAULT verwaltet Dateien/Ordner in einem Mod-Ordner (an/aus durch Verschieben) und einzelne Mod-Dateien
  neben den Spieldateien. Das Ladeverhalten bestimmt das Spiel bzw. sein Mod-Loader.
- **Spielstände:** Die Ordner-Vorschläge beruhen auf dem Spielnamen und sollten kurz geprüft werden. Wiederherstellen
  überschreibt nur Dateien aus der Sicherung, andere Dateien bleiben – vorher wird automatisch gesichert.
- **Infobereich & Benachrichtigungen:** Wenn Windows Benachrichtigungen unterdrückt (Fokus-Assistent/„Nicht stören“),
  erscheinen sie nicht. Das globale Tastenkürzel funktioniert nicht, wenn ein anderes Programm es schon belegt
  (GAMEVAULT meldet das in den Einstellungen).
- **„Installiert“** bedeutet bei manuellen Spielen: Es ist eine `.exe` hinterlegt. Ob die Datei noch
  existiert, wird beim Start geprüft (verständliche Meldung, falls nicht) – eine Hintergrundprüfung folgt später.
- **Spiele mit Pflicht-Launcher** (z. B. Rockstar-, Ubisoft-, EA-, viele Epic-Spiele) beenden sich sofort, wenn man ihre
  Spiel-`.exe` direkt startet. GAMEVAULT erkennt das und warnt. Abhilfe: einen Launcher-Link hinterlegen (Steam wird automatisch
  erkannt). Die Spielzeit wird trotzdem erfasst, sobald der Spielprozess im Installationsordner läuft. Spiele, die Administratorrechte verlangen, werden bewusst nicht mit erhöhten Rechten gestartet.
- **Startbare Dateien:** `.exe` oder Launcher-Link. Verknüpfungen (`.lnk`) und `.bat` werden nicht unterstützt.
- **Mehrere Startprofile** pro Spiel sind in der Datenbank vorbereitet, in der Oberfläche gibt es vorerst eines.
- **Cover-Bilder** werden in Originalgröße geladen (lazy); Vorschaubilder gibt es bisher nur in der Galerie.
- **Sehr große Bibliotheken:** Abfragen sind mit 2000 Spielen getestet (< 2 s im Debug-Build). Das Raster nutzt
  `content-visibility`; echte Listen-Virtualisierung ist eine mögliche spätere Erweiterung.
- **Strg + K** ist ein In-App-Kürzel (nur wenn GAMEVAULT im Vordergrund ist); systemweit gibt es das globale Tastenkürzel.
- **Sammlungen sortieren** geht über „Nach oben / Nach unten“ im Menü, nicht per Drag & Drop.
- **Demo-Beschreibungen** der Beispielspiele sind nur auf Deutsch.
- Die Steam-Registry-Abfrage und der Windows-Installer konnten in der Entwicklungsumgebung nicht ausgeführt werden;
  Steam-Erkennung, Import und Spielzeit sind mit nachgebauten Steam-Ordnern und echten Prozessen getestet.
- Entwickelt und getestet wurde in einer Linux-Umgebung (Rust-Tests, IPC-Tests, App-Start unter Linux).
  Die Windows-spezifischen Teile (`.exe`-Prüfung, Fensterverhalten, Installer) müssen auf Windows bestätigt werden.

## Hardware & Speicher (0.6.0)

- **CPU-Temperatur:** Windows bietet ohne Kernel-Treiber keinen verlässlichen Weg. GAMEVAULT installiert keine Treiber
  (z. B. WinRing0 gilt als unsicher) – die Anzeige lautet deshalb meist „nicht verfügbar“.
- **Grafikkarte:** Live-Werte (Auslastung, Temperatur, Takt, Lüfter, Leistung) nur für NVIDIA über die Treiber-Bibliothek
  NVML. AMD- und Intel-Karten zeigen Name und Grafikspeicher aus dem Treiber.
- **FPS:** noch nicht eingebaut. Geplant über die Windows-Ereignisaufzeichnung (ETW/PresentMon); dafür braucht es
  einmalig Administratorrechte oder die Gruppe „Leistungsprotokollbenutzer“. Keine Injection, kein Anti-Cheat-Risiko.
- **Ordner-Analyse:** Ordner ohne Zugriffsrecht werden übersprungen und gezählt. Verknüpfungen/Junctions werden nicht
  verfolgt (nichts wird doppelt gezählt). Eine Analyse von ganz `C:\` kann einige Minuten dauern.
- **Aufräumen** betrifft nur den eigenen Temp-Ordner (Einträge älter als 24 Std.) und GAMEVAULTs Vorschaubilder.
  Windows-Temp, Browser-Caches oder Update-Reste fasst GAMEVAULT bewusst nicht an.
- **SSD/HDD** kommt von Windows; NVMe wird nicht eigens angezeigt.

## Guardian & Automatisierung (0.7.0)

- **Guardian** speichert standardmäßig nur Metadaten. Wiederherstellen geht nur für Einstellungsdateien, die in
  einem Snapshot mitgesichert wurden; Programmdateien repariert der offizielle Launcher (Steam „Dateien überprüfen“,
  Epic „Überprüfen“ – bei Epic von Hand im Launcher, weil es dafür keinen öffentlichen Link gibt).
- Die **Bestandsaufnahme** großer Spiele (100 GB+) dauert einige Minuten, weil jede Datei einmal gelesen wird. Danach
  sind Schnellprüfungen schnell.
- **Automatisierung:** Programme werden nur als `.exe` gestartet; Skripte (.bat/.ps1) bewusst nicht. „Programm schließen“ bittet das Programm, sich zu
  beenden – Programme, die das ignorieren, laufen weiter. Energiepläne gibt es nur unter Windows.
- **Pausen-Erinnerung** und **Nicht stören** richten sich nach der Spielzeit-Erfassung – Spiele, die GAMEVAULT nicht
  erkennt, zählen nicht.

## Remote & Downloads (0.8.0)

- **Unterwegs (mobile Daten) nur über Tailscale** (seit 0.9.0): Ohne Tailscale auf PC und Handy gibt es außerhalb des
  WLANs keine Verbindung. Einen eigenen Relay-Server betreibt GAMEVAULT bewusst nicht. Klappt es mit Tailscale nicht,
  unter Remote → Unterwegs auf „Firewall freigeben“ klicken (öffnet nur das Tailscale-Netz, nicht das Internet).
- **Benachrichtigungen aufs Handy** kommen nur, solange die App verbunden ist (Hintergrundverbindung an). Ausnahme: Den
  Hinweis auf ein neues Update holt sich das Handy selbst. Es gibt bewusst keinen Cloud-Push-Dienst. Manche Handys (Akku-Optimierung, z. B. Xiaomi/Huawei) beenden Hintergrund-Apps
  trotzdem – dann in den Akku-Einstellungen für GAMEVAULT Remote „Nicht optimieren“ wählen.
- **CPU-Temperatur** liefert Windows ohne Zusatztreiber nicht, also „nicht verfügbar“. GPU-Temperatur nur bei NVIDIA (NVML).
- **Steam-, Epic- und andere Launcher-Downloads** lassen sich nicht steuern; der Download-Manager verwaltet nur seine
  eigenen Downloads (Links, die du hinzufügst).
- **Fortsetzen** klappt nur, wenn der Server HTTP-Range unterstützt – sonst startet der Download neu. Links, die eine
  Anmeldung im Browser brauchen, funktionieren nicht.
- **Bildschirm teilen:** Ton erst ab Android 10 und nur von Apps, die das erlauben (Spiele und Videos meist ja;
  Anrufe, manche Streaming- und Banking-Apps nein). Mikrofon wird nie aufgenommen. Manche Apps sperren auch das Bild –
  dort bleibt es schwarz. Ton und Bild sind auf geringe Verzögerung ausgelegt, nicht auf perfekte Lippensynchronität. Die Anzeige braucht die WebView2-Runtime
  mit H.264 (bei Windows 10/11 normal vorhanden). Es kann immer nur ein Handy gleichzeitig teilen.
- **Absturz-Erkennung** stützt sich auf die Windows-Fehlerberichterstattung (WerFault). Spiele mit eigenem
  Absturz-Melder oder die sich einfach ohne Fehler schließen, werden nicht als Absturz erkannt.
- **APK-Signatur:** Die APK wird nur mit festem Signierschlüssel gebaut (GitHub-Secrets, Anleitung in `android/README.md`).
  Fehlen die Secrets, bricht der Android-Build ab. Beim ersten Wechsel auf den festen Schlüssel muss die alte App
  einmal deinstalliert werden.
- **QR-Scanner:** Klappt die Kamera nicht, geht „Ohne Kamera verbinden“ immer.
- Die Android-App wurde hier typgeprüft und ihre Netzwerkschicht gegen den echten Server getestet; ein Build zur APK
  und der Test auf einem echten Handy passieren erst über GitHub Actions bzw. bei dir.

## Mods, Minecraft, Handy-Erweiterung (0.9.0)

- **Mod-Erkennung** stützt sich auf bekannte Strukturen und Manifeste (Cyberpunk, RDR2, GTA V, Bethesda-Spiele,
  Stardew/SMAPI, Thunderstore/BepInEx, Factorio, RimWorld, tModLoader, Baldur's Gate 3, Elden Ring, The Witcher 3,
  Minecraft) und auf Dateinamen. Alles andere landet in „Nicht zugeordnet“. **FOMOD-Installer** werden nicht
  ausgeführt: GAMEVAULT kopiert alle Dateien, Optionen wählen geht nicht.
- **Konflikte** erkennt GAMEVAULT nur über gleiche Dateipfade in Mod-Ordnern und doppelte Mod-IDs – nicht, ob zwei
  Mods sich inhaltlich widersprechen (z. B. Lade-Reihenfolge bei Bethesda-Plugins).
- **Archive:** ZIP, 7z und RAR (nur entpacken). Passwortgeschützte und mehrteilige RAR-Archive gehen nicht.
- **Minecraft-Profile direkt starten** geht mit Prism, PolyMC, MultiMC, ATLauncher, NoRisk (ab 0.6.22) und Modrinth (ab
  0.15). LabyMod, Lunar, Badlion und CurseForge bieten keinen Start eines bestimmten Profils von außen: Dort öffnet
  GAMEVAULT den Launcher, und du wählst das Profil. Profile, die sich einen Mods-Ordner teilen (z. B. mehrere
  Profile des offiziellen Launchers in `.minecraft`), lassen sich nicht getrennt verwalten – GAMEVAULT warnt davor.
  LabyMod, NoRisk, Lunar, Feather und TLauncher haben kein dokumentiertes Profilformat: GAMEVAULT findet deren
  Mods-Ordner über die Ordnerstruktur. Liegt ein Launcher anders, „Ordner hinzufügen“.
- **Steam-Abzeichen** gibt es nur über die Steam Web API (Steam speichert sie nicht lokal). Bilder liefert die API
  nicht, und ob ein Spiel überhaupt Sammelkarten hat, verrät sie nicht.
- **Handy mit der PC-Maus steuern** braucht die eingeschaltete Bedienungshilfe „GAMEVAULT-Steuerung“ und geht nur,
  während das Handy seinen Bildschirm teilt. Gesten werden beim Loslassen der Maus ausgeführt (Ziehen sieht man erst
  danach). Text geht nur in normale Eingabefelder – Tastendrücke in Spielen nicht. Mehrfinger-Gesten nur als Zoom
  (Strg+Mausrad). Android 13+ verlangt für selbst installierte Apps vorher „Eingeschränkte Einstellungen zulassen“.
- **PC-Bildschirm aufs Handy** nimmt den Bildschirm mit der klassischen Windows-Methode (GDI) auf: Spiele im
  exklusiven Vollbild und DRM-geschützte Videos können schwarz erscheinen – Fenster-/randloser Vollbildmodus geht.
  Kein Ton. Bilder werden als JPEG gesendet (geringe Verzögerung, aber mehr Daten als ein Video-Codec); über mobile
  Daten „Mobil“-Qualität wählen.
- **Dateiübertragung** läuft mit 512-KB-Stücken über die bestehende Verbindung (geprüft mit SHA-256, fortsetzbar).
  Sehr große Dateien (mehrere GB) dauern entsprechend; maximal 32 GB pro Datei.
