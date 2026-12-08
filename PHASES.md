# Phasen-Checkliste

## ✅ Phase 1 – Fundament
- [x] Tauri-Projekt, React-App, Rust-Backend
- [x] SQLite + versionierte Migrationen
- [x] Designsystem, Fensterlayout, Seitenleiste, Topbar, Navigation
- [x] Startseite (erste Version), Bibliothek (erste Version), Einstellungen
- [x] Einstellungen + Navigation bleiben nach Neustart erhalten
- [ ] Auf Windows bestätigt: App startet als echtes Fenster, keine Fehler in der Konsole *(Test durch Malik)*

## ✅ Phase 2 – Kern-Bibliothek
- [x] Datenmodell Spiele
- [x] Manuell hinzufügen, bearbeiten, aus Bibliothek entfernen (Dateien bleiben)
- [x] Raster, Liste, Suche, Filter, Favoriten, Sammlungen
- [x] Eigene Cover/Hintergründe
- [x] Spieldetails
- [x] Keine versehentlichen Duplikate
- [ ] Auf Windows bestätigt: echtes Spiel hinzufügen, starten, nach Neustart noch da *(Test durch Malik)*

## ✅ Phase 3 – Steam-Integration
- [x] Steam-Erkennung (Registry + `libraryfolders.vdf` + `appmanifest_*.acf`)
- [x] Import installierter Steam-Spiele, App-IDs, Start über `steam://rungameid/`
- [x] Prozessüberwachung + Spielzeit-Sitzungen (inkl. Absturz-Wiederherstellung)
- [x] Ersteinrichtungs-Assistent, Scan-Oberfläche mit Abbrechen
- [x] Rescan erhält bestehende Einträge
- [x] Vorgezogen: Auto-Updater (GitHub Releases) + Release-Workflow
- [ ] Auf Windows bestätigt: Steam-Spiele importiert, gestartet, Spielzeit erfasst *(Test durch Malik)*
- [ ] GitHub-Repo + Signierschlüssel eingerichtet, erstes Release installiert *(siehe UPDATES.md)*

## ✅ Phase 4 – Weitere Plattformen
- [x] Epic · [x] Ubisoft · [x] EA · [x] GOG · [x] Xbox · [x] Battle.net (je eigener Adapter mit eigenen Tests)
- [x] Gemeinsamer Import für alle Launcher, Status pro Plattform, abschaltbar
- [ ] Auf Windows bestätigt: Spiele der installierten Launcher erkannt und gestartet *(Test durch Malik)*

## ✅ Phase 5 – Statistiken
- [x] Globales Dashboard, Zeitfilter inkl. eigenem Zeitraum
- [x] Diagramme (Tag/Woche/Monat, Tageszeit, Plattform, Genre, Top-Spiele), Aktivitätskalender
- [x] Sitzungsverlauf, Statistik pro Spiel mit Verlauf

## ✅ Phase 6 – Erfolge & Medien
- [x] Steam-Erfolge (Web API mit eigenem Schlüssel), ehrliche Anzeige für andere Plattformen
- [x] Eigene Herausforderungen
- [x] Galerie mit Screenshot-Erkennung (Steam + eigene Ordner), Videos, Vollbild, Filter, Tags

## ✅ Zusätzlich in 0.4.0
- [x] Steam: nicht installierte Spiele, Steam-Spielzeit, Bilder und Infos aus dem Internet
- [x] Datensicherung außerhalb des App-Ordners, Wiederherstellung nach Neuinstallation

## Phase 7 – Mods & Backups
## Phase 8 – Anpassung (Dashboard, Themes, Tray, globale Kürzel, Windows-Benachrichtigungen)
## Phase 9 – Feinschliff & Release (Auto-Updater bereits in Phase 3 erledigt)
