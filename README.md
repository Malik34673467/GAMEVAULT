# GAMEVAULT

**YOUR GAMES. ONE PLACE.**

GAMEVAULT ist ein Gaming-Launcher für Windows 10/11: alle Spiele, alle Plattformen, alle Infos an einem Ort – dazu die
Handy-App **GAMEVAULT Remote** für Android. Gebaut mit Tauri 2, React + TypeScript, Rust und SQLite.
Alle Daten bleiben auf deinem PC, es gibt kein Konto und keine Telemetrie.

> Stand: **Version 1.1.0**. Was sich geändert hat, steht in [`CHANGELOG.md`](CHANGELOG.md), was nicht geht, in
> [`KNOWN_LIMITATIONS.md`](KNOWN_LIMITATIONS.md).

## Was GAMEVAULT kann

**Bibliothek**

- Import aus Steam, Epic, Ubisoft Connect, EA App, GOG, Xbox/Microsoft Store, Battle.net und Roblox; eigene Spiele per `.exe`
- Karten, Liste, 3D-Regal und begehbarer Tresorraum, Suche (Strg + K), Filter, Favoriten, Sammlungen, Spielreihen, sechs Spiel-Status
- „Was soll ich spielen?“, Durchspielzeit, DLCs, eigene Cover und Notizen

**Spielen**

- Spielzeit-Erfassung im Hintergrund, Sitzungsverlauf, Abspann nach dem Spielen, Meilensteine
- Minecraft: Profile vieler Launcher ansehen und direkt starten
- Mods: automatisch erkennen, an- und ausschalten, per Ziehen installieren, Schild „Gemoddet“
- Spielstand-Backups, Automatisierungen, Discord-Status

**Rückblick**

- Statistiken, Aktivitätskalender, Jahresrückblick mit Bild zum Teilen
- Steam-Erfolge und eigene Herausforderungen, Galerie für Screenshots und Videos

**PC**

- Hardware-Werte, Speicher-Analyse, Guardian (merkt veränderte Programmdateien), Download-Manager
- Datensicherung nach `Dokumente\GAMEVAULT\Backups`, Auto-Updater über GitHub Releases

**Handy** (Anleitung: [`android/README.md`](android/README.md))

- PC-Werte, Spiele starten, PC-Bildschirm ansehen, Handy-Bildschirm teilen und aufnehmen, Dateien, Fotos, Widget
- Verbindung über WLAN, Kabel oder unterwegs mit Tailscale, immer verschlüsselt

**Aussehen**

- Dunkel/hell, Akzent- und Einzelfarben, 8 Schriftarten, App-Symbol in 10 Farben, eigene Bilder und Video-Hintergrund
- Tag-und-Nacht-Himmel, Jahreszeiten, Tresortür-Animation, Designs als Datei teilen. Alle Animationen sind abschaltbar.
- Deutsch und Englisch

## Starten (Entwicklung)

Voraussetzungen: Node.js, Rust, Microsoft C++ Build Tools („Desktopentwicklung mit C++“) und WebView2 (bei Windows 11
schon dabei).

```powershell
cd D:\Projekte\GAMEVAULT
npm install
npm run tauri dev
```

Der erste Start dauert ein paar Minuten (Rust kompiliert alle Abhängigkeiten). Danach geht es schnell.

## Neue Version veröffentlichen

Ein Tag wie `v1.1.0` startet den Build auf GitHub; installierte Apps aktualisieren sich danach selbst.
Einrichtung und Ablauf: [`UPDATES.md`](UPDATES.md).

## Installer selbst bauen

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

- `%APPDATA%\com.gamevault.desktop\` – Datenbank (`gamevault.db`) und eigene Bilder (`artwork\`)
- `%LOCALAPPDATA%\com.gamevault.desktop\logs\` – Protokolle
- `Dokumente\GAMEVAULT\` – Sicherungen, gespeicherte Designs, Dateien und Aufnahmen vom Handy

Die Ordner lassen sich in den Einstellungen öffnen. Mehr Technik: [`DEVELOPMENT.md`](DEVELOPMENT.md)
