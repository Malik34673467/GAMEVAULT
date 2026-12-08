# Bekannte Einschränkungen (Stand 0.3.0)

## Noch nicht gebaut (geplant)

| Bereich | Phase |
|---|---|
| Metadaten-Anbieter (SteamGridDB, IGDB) – Beschreibung, Genres, Bilder aus dem Internet | später (Assistent-Schritt „Metadaten“ fehlt deshalb noch) |
| Steam-Erfolge, Steam-eigene Spielzeit | 6 |
| Epic, Ubisoft, EA, GOG, Xbox, Battle.net | 4 |
| Statistik-Seite mit Diagrammen | 5 |
| Erfolge, Galerie, eigene Herausforderungen | 6 |
| Mods, Backups | 7 |
| Dashboard anpassen, Tray, globale Windows-Tastenkürzel, Windows-Benachrichtigungen | 8 |
| Thumbnails für Cover, virtuelle Listen, Benutzerhandbuch | 9 |

Diese Bereiche sind in der Seitenleiste mit „Bald“ markiert und zeigen eine ehrliche Platzhalterseite –
keine erfundenen Daten und keine Knöpfe ohne Funktion.

## Aktuelle Einschränkungen

- **Spielzeit** wird ab jetzt erfasst. Frühere Spielzeit (vor GAMEVAULT oder aus Steam) wird nicht übernommen.
- **Spiele mit Adminrechten:** Läuft ein Spiel mit erhöhten Rechten, kann Windows GAMEVAULT den Programmpfad
  verweigern. Dann hilft ein eigener Prozessname im Statistik-Tab (Abgleich über den Namen).
- **Anti-Cheat-Spiele** (z. B. mit BattlEye/EasyAntiCheat) werden nur über ihren Prozess beobachtet – GAMEVAULT
  greift nie in Spielprozesse ein.
- **Steam-Bilder** gibt es nur für Spiele, die Steam lokal schon einmal angezeigt hat (Steam-Bibliothek einmal öffnen hilft).
- **Auto-Updater** funktioniert erst nach der einmaligen Einrichtung (UPDATES.md). Installierte Versionen vor 0.3.0
  müssen einmal von Hand aktualisiert werden.
- **„Installiert“** bedeutet bei manuellen Spielen: Es ist eine `.exe` hinterlegt. Ob die Datei noch
  existiert, wird beim Start geprüft (verständliche Meldung, falls nicht) – eine Hintergrundprüfung folgt später.
- **Spiele mit Pflicht-Launcher** (z. B. Rockstar-, Ubisoft-, EA-, viele Epic-Spiele) beenden sich sofort, wenn man ihre
  Spiel-`.exe` direkt startet. GAMEVAULT erkennt das und warnt. Abhilfe: einen Launcher-Link hinterlegen (Steam wird automatisch
  erkannt). Die Spielzeit wird trotzdem erfasst, sobald der Spielprozess im Installationsordner läuft. Spiele, die Administratorrechte verlangen, werden bewusst nicht mit erhöhten Rechten gestartet.
- **Startbare Dateien:** `.exe` oder Launcher-Link. Verknüpfungen (`.lnk`) und `.bat` werden nicht unterstützt.
- **Mehrere Startprofile** pro Spiel sind in der Datenbank vorbereitet, in der Oberfläche gibt es vorerst eines.
- **Cover-Bilder** werden in Originalgröße geladen (lazy). Thumbnail-Erzeugung folgt in Phase 9.
- **Sehr große Bibliotheken:** Abfragen sind mit 2000 Spielen getestet (< 2 s im Debug-Build). Das Raster nutzt
  `content-visibility`; echte Listen-Virtualisierung folgt in Phase 9.
- **Strg + K** ist ein In-App-Kürzel (nur wenn GAMEVAULT im Vordergrund ist). Ein systemweites Kürzel folgt in Phase 8.
- **Sammlungen sortieren** geht über „Nach oben / Nach unten“ im Menü, nicht per Drag & Drop.
- **Demo-Beschreibungen** der Beispielspiele sind nur auf Deutsch.
- Die Steam-Registry-Abfrage und der Windows-Installer konnten in der Entwicklungsumgebung nicht ausgeführt werden;
  Steam-Erkennung, Import und Spielzeit sind mit nachgebauten Steam-Ordnern und echten Prozessen getestet.
- Entwickelt und getestet wurde in einer Linux-Umgebung (Rust-Tests, IPC-Tests, App-Start unter Linux).
  Die Windows-spezifischen Teile (`.exe`-Prüfung, Fensterverhalten, Installer) müssen auf Windows bestätigt werden.
