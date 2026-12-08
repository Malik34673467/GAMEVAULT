# Changelog

## 0.3.0 – Phase 3: Steam, Spielzeit, Auto-Updater (2026-12-08)

### Steam-Integration
- Erkennung über Windows-Registry (`SteamPath`/`InstallPath`) mit Standardordnern als Rückfall
- Alle Bibliotheken aus `libraryfolders.vdf` (alte und neue Formate) plus eigene Zusatzordner
- Installierte Spiele aus `appmanifest_*.acf` (nur vollständig installierte, ohne Redistributables/Proton/Tools)
- Import mit Auswahl, Fortschritt pro Bibliothek und Abbrechen; Start über `steam://rungameid/<AppID>`
- Cover, Hintergrund und Logo aus Steams lokalem Bild-Cache (`appcache/librarycache`, beide Layouts) – ohne Internet
- Rescan erhält Titel, Notizen, Favoriten und Spielzeit; deinstallierte Spiele werden als „nicht installiert“ markiert,
  nie gelöscht; beim Start werden bekannte Steam-Spiele im Hintergrund aktualisiert
- Ähnliche manuelle Einträge werden erkannt und nur auf Wunsch verknüpft (persönliche Daten bleiben)
- Plattform-Adapter-Schnittstelle mit Fähigkeiten (UI zeigt nur Unterstütztes)

### Spielzeit & Prozessüberwachung
- Hintergrunddienst prüft alle 3 Sekunden die laufenden Prozesse (Ordner, Startdatei, eigene Prozessnamen)
- Ein Spiel zählt einmal, egal wie viele Prozesse; Launcher, Updater, Crash-Reporter, Installer werden ignoriert
- Sitzungen enden beim letzten echten Lebenszeichen; Herzschlag alle 15 s; Wiederherstellung nach Absturz/Neustart
- Sitzungen unter 10 Sekunden werden verworfen
- Pro Spiel abschaltbar, eigene Prozessnamen, globale Ausschlussliste
- Statistik-Tab: Gesamt, Sitzungen, Durchschnitt, längste Sitzung, Verlauf mit Korrigieren/Löschen
- „Läuft“-Anzeige auf Karten, Startseite und Detailseite; Meldung, wenn ein über Steam gestartetes Spiel läuft

### Auto-Updater
- Updates über GitHub Releases (signiert, Prüfung vor Installation), Banner + Fortschritt, Neustart nach Installation
- Automatische Prüfung beim Start (abschaltbar); GitHub-Actions-Workflow baut den Installer bei jedem Versions-Tag
- Einrichtung: siehe `UPDATES.md`

### Sonstiges
- Einrichtungsassistent beim ersten Start (Quellen, Steam-Bibliotheken, Aussehen, Import) – überspringbar
- Neues Logo (Tresortür)
- Datenbank-Schema v2 (Migration mit automatischer Sicherung)

## 0.2.3 – Richtige Startmeldung bei Steam-Spielen (2026-12-08)
- Beendet sich die `.exe` eines Steam-Spiels sofort (Übergabe an Steam, z. B. Rainbow Six Siege mit Code 42),
  zeigt GAMEVAULT „an Steam übergeben“ statt einer Warnung. Allgemeine Warnung vorsichtiger formuliert.

## 0.2.2 – Launcher-Links (2026-12-08)
- Spiele können über einen Launcher-Link gestartet werden (`steam://`, `uplay://`, `com.epicgames.launcher://`,
  `origin://`, `link2ea://`, `goggalaxy://`, `battlenet://`). Nur diese dokumentierten Schemata sind erlaubt.
- Steam-Erkennung beim Auswählen einer `.exe` aus `steamapps\common\…`: GAMEVAULT liest die passende
  `appmanifest_*.acf` (nur lesend), übernimmt den Spielnamen und schlägt `steam://rungameid/<AppID>` vor.
  Bei bestehenden Spielen erscheint der Vorschlag im Bearbeiten-Dialog.
- Gleicher Launcher-Link für zwei Spiele wird als Duplikat abgelehnt.

## 0.2.1 – Start-Diagnose (2026-12-08)
- Nach dem Start wird der Spielprozess 5 Sekunden beobachtet. Beendet er sich sofort, zeigt GAMEVAULT eine
  Warnung mit Exit-Code statt „gestartet“ (typisch für Spiele, die nur über ihren Launcher starten).
- Verständliche Meldungen für „braucht Administratorrechte“ (Windows-Fehler 740) und ungültige Programme (193).
- Ausführlicheres Start-Protokoll (Pfad, Arbeitsordner, Prozess-ID, Exit-Code).

## 0.2.0 – Phase 1 + 2 (2026-12-08)

### Phase 1 – Fundament
- Tauri-2-Projekt mit React 19, TypeScript (strict), Vite, Tailwind 4, Zustand, Lucide
- Rust-Backend als eigenes Core-Crate (`gamevault-core`), dünne Befehlsschicht in `src-tauri`
- SQLite mit WAL, Foreign Keys und versionierten Migrationen (Transaktion je Migration, Backup vor Migration,
  Schutz vor neueren Schemata)
- Strukturiertes Logging (Datei + Konsole, Rotation), Frontend-Fehler landen im selben Log
- Designsystem (dunkel/hell, Akzentfarbe, semantische Farben, reduzierte Bewegung)
- Rahmenloses Fenster mit eigener Titelleiste, Seitenleiste (einklappbar), Topbar mit Brotkrumen, Suche,
  Benachrichtigungen, Profil, Fensterknöpfen
- Deutsch/Englisch mit automatischer Erkennung, alle Einstellungen dauerhaft gespeichert
- Startfehler-Bildschirm statt Absturz, wenn die Datenbank nicht geöffnet werden kann
- App-Icon und Logo

### Phase 2 – Kern-Bibliothek
- Spiele manuell hinzufügen (Startdatei, Argumente, Arbeitsverzeichnis, Metadaten, Cover), bearbeiten, entfernen
- Duplikat-Erkennung (gleiche `.exe` blockiert, gleicher Titel mit Rückfrage)
- Raster/Liste, Kartengrößen, Sortierung, Suche, kombinierbare Filter, Ansichten
- Favoriten, Sammlungen inkl. Reihenfolge und Sammlungs-Cover
- Spieldetails mit Start, Ordner öffnen, eigene Cover/Hintergründe, persönliche Bewertung, Status, Tags, Notizen
- Direktstart von Spielen (ohne Shell, Doppelstart-Schutz, Prüfung beim Start)
- Globale Suche mit Tastatursteuerung und Verlauf; Benachrichtigungscenter
- Startseite mit „Im Fokus“, Überblick-Kacheln, Weiterspielen, Kürzlich hinzugefügt, Favoriten, Aktivität
- Demo-Modus mit erfundenen Spielen (nur im Speicher, schreibende Aktionen gesperrt)
- Tests: 33 Rust-Core-Tests, 3 IPC-Vertragstests, 14 Frontend-Tests
