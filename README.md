# GAMEVAULT

**YOUR GAMES. ONE PLACE.**

GAMEVAULT ist ein Gaming-Launcher für Windows 10/11: alle Spiele, alle Plattformen, alle Infos an einem Ort.
Gebaut mit Tauri 2, React + TypeScript, Rust und SQLite. Alle Daten bleiben lokal auf deinem PC.

> Stand: **Version 0.4.0 – Phase 1 bis 6 fertig** (Fundament, Kern-Bibliothek, Steam + Spielzeit, alle Launcher,
> Statistiken, Erfolge & Galerie) plus Datensicherung, die eine Deinstallation übersteht.
> Was noch fehlt, steht in [`PHASES.md`](PHASES.md) und [`KNOWN_LIMITATIONS.md`](KNOWN_LIMITATIONS.md).

## Was schon funktioniert

- Echte Windows-Desktop-App mit eigenem, rahmenlosem Fenster (Minimieren, Maximieren, Schließen, Verschieben)
- Dunkles und helles Design, frei wählbare Akzentfarbe, „Reduzierte Bewegung“
- Deutsch und Englisch (beim ersten Start automatisch nach Windows-Sprache)
- Einklappbare Seitenleiste; Navigation, Ansicht, Sortierung und Einstellungen bleiben nach Neustart erhalten
- **Bibliothek:** Spiele manuell über ihre `.exe` hinzufügen, bearbeiten, aus der Bibliothek entfernen (Spieldateien bleiben unangetastet)
- Raster- und Listenansicht, 3 Kartengrößen, Sortierung nach Titel/Spielzeit/zuletzt gespielt/…
- Suche, kombinierbare Filter (Plattform, Genre, Tags, Spielzeit), Ansichten (Favoriten, installiert, …)
- Favoriten, Sammlungen (erstellen, umbenennen, sortieren, löschen, Spiele hinzufügen/entfernen, Cover wählen)
- Spieldetails mit Startknopf, Infos, eigenen Covern/Hintergründen, Bewertung, Status, Tags und Notizen
- Spiele direkt starten (ohne Shell, mit Startargumenten und Arbeitsverzeichnis, Doppelstart-Schutz)
- Duplikat-Schutz: gleiche `.exe` wird abgelehnt, gleicher Titel muss bestätigt werden
- Globale Suche (Strg + K) mit Tastatursteuerung und Suchverlauf
- Benachrichtigungen (gelesen/ungelesen, löschen), Startseite mit „Im Fokus“, Statistik-Kacheln, Carousels
- **Import aus allen Launchern:** Steam (auch nicht installierte Spiele, Steam-Spielzeit, Bilder und Infos),
  Epic, Ubisoft Connect, EA App, GOG, Xbox/Microsoft Store und Battle.net – Rescan ohne Datenverlust
- **Statistiken:** Zeiträume, Diagramme (Tag/Woche/Monat, Tageszeit, Plattform, Genre), Aktivitätskalender, Sitzungsverlauf
- **Erfolge:** Steam-Erfolge (mit eigenem API-Schlüssel) und eigene Herausforderungen
- **Galerie:** Screenshots und Videos (Steam + eigene Ordner), Vollbild, Filter, Tags – Originale bleiben unangetastet
- **Datensicherung:** tägliche Sicherung nach `Dokumente\GAMEVAULT\Backups`, Wiederherstellung nach Neuinstallation
- **Spielzeit-Erfassung:** erkennt laufende Spiele automatisch, Sitzungsverlauf, Statistik pro Spiel, Absturz-sicher
- **Einrichtungsassistent** beim ersten Start
- **Auto-Updater** über GitHub Releases (Einrichtung: [`UPDATES.md`](UPDATES.md))
- Klar markierter **Demo-Modus** mit erfundenen Beispielspielen – die echte Bibliothek bleibt leer, bis du Spiele hinzufügst

## Starten (Entwicklung)

Voraussetzungen: Node.js, Rust, Microsoft C++ Build Tools („Desktopentwicklung mit C++“) und WebView2 (bei Windows 11 schon dabei).

```powershell
cd D:\Projekte\GAMEVAULT
npm install
npm run tauri dev
```

Der erste Start dauert ein paar Minuten (Rust kompiliert alle Abhängigkeiten). Danach geht es schnell.

## Updates

Sobald [`UPDATES.md`](UPDATES.md) einmal erledigt ist, aktualisiert sich die installierte App selbst.

## Installer bauen

```powershell
npm run tauri build
```

Der Installer liegt danach in `src-tauri\target\release\bundle\nsis\`.

## Tests

```powershell
npm test                         # Frontend (Vitest)
npm run typecheck                # TypeScript strict
cd src-tauri; cargo test --workspace   # Backend + IPC-Vertragstests
```

## Wo liegen meine Daten?

`%APPDATA%\com.gamevault.desktop\` – Datenbank (`gamevault.db`), eigene Bilder (`artwork\`).
Protokolle: `%LOCALAPPDATA%\com.gamevault.desktop\logs\`. Beide Ordner lassen sich in den Einstellungen öffnen.

Mehr Technik: [`DEVELOPMENT.md`](DEVELOPMENT.md) · Änderungen: [`CHANGELOG.md`](CHANGELOG.md)
