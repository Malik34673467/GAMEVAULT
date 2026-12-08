# Bekannte Einschränkungen (Stand 0.4.0)

## Noch nicht gebaut (geplant)

| Bereich | Phase |
|---|---|
| Mods, Savegame-Backups | 7 |
| Dashboard anpassen, Tray, globale Windows-Tastenkürzel, Windows-Benachrichtigungen | 8 |
| Weitere Metadaten-Anbieter (SteamGridDB, IGDB) für Nicht-Steam-Spiele, virtuelle Listen, Benutzerhandbuch | 9 |

Diese Bereiche sind in der Seitenleiste mit „Bald“ markiert und zeigen eine ehrliche Platzhalterseite.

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
- **Erfolge** gibt es nur für Steam.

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
- **Auto-Updater:** In 0.3.0 war das Update-Plugin nicht aktiv. 0.4.0 muss daher einmal von Hand installiert werden;
  ab dann kommen Updates automatisch.
- **„Installiert“** bedeutet bei manuellen Spielen: Es ist eine `.exe` hinterlegt. Ob die Datei noch
  existiert, wird beim Start geprüft (verständliche Meldung, falls nicht) – eine Hintergrundprüfung folgt später.
- **Spiele mit Pflicht-Launcher** (z. B. Rockstar-, Ubisoft-, EA-, viele Epic-Spiele) beenden sich sofort, wenn man ihre
  Spiel-`.exe` direkt startet. GAMEVAULT erkennt das und warnt. Abhilfe: einen Launcher-Link hinterlegen (Steam wird automatisch
  erkannt). Die Spielzeit wird trotzdem erfasst, sobald der Spielprozess im Installationsordner läuft. Spiele, die Administratorrechte verlangen, werden bewusst nicht mit erhöhten Rechten gestartet.
- **Startbare Dateien:** `.exe` oder Launcher-Link. Verknüpfungen (`.lnk`) und `.bat` werden nicht unterstützt.
- **Mehrere Startprofile** pro Spiel sind in der Datenbank vorbereitet, in der Oberfläche gibt es vorerst eines.
- **Cover-Bilder** werden in Originalgröße geladen (lazy); Vorschaubilder gibt es bisher nur in der Galerie.
- **Sehr große Bibliotheken:** Abfragen sind mit 2000 Spielen getestet (< 2 s im Debug-Build). Das Raster nutzt
  `content-visibility`; echte Listen-Virtualisierung folgt in Phase 9.
- **Strg + K** ist ein In-App-Kürzel (nur wenn GAMEVAULT im Vordergrund ist). Ein systemweites Kürzel folgt in Phase 8.
- **Sammlungen sortieren** geht über „Nach oben / Nach unten“ im Menü, nicht per Drag & Drop.
- **Demo-Beschreibungen** der Beispielspiele sind nur auf Deutsch.
- Die Steam-Registry-Abfrage und der Windows-Installer konnten in der Entwicklungsumgebung nicht ausgeführt werden;
  Steam-Erkennung, Import und Spielzeit sind mit nachgebauten Steam-Ordnern und echten Prozessen getestet.
- Entwickelt und getestet wurde in einer Linux-Umgebung (Rust-Tests, IPC-Tests, App-Start unter Linux).
  Die Windows-spezifischen Teile (`.exe`-Prüfung, Fensterverhalten, Installer) müssen auf Windows bestätigt werden.
