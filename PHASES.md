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

## ✅ Phase 7 – Mods & Backups
- [x] Spielstand-Ordner pro Spiel mit Vorschlägen, ZIP-Sicherungen (manuell + automatisch nach dem Spielen), Wiederherstellen
- [x] Mod-Ordner pro Spiel, Mods an/aus, hinzufügen (Dateien, Ordner, ZIP), Notizen, wiederherstellbares Entfernen
- [x] GAMEVAULT-Datensicherung (seit 0.4.0) auf der Backups-Seite
- [ ] Auf Windows bestätigt: Spielstand gesichert und wiederhergestellt, Mod an/aus im echten Spiel *(Test durch Malik)*

## ✅ Phase 8 – Anpassung
- [x] Startseite anpassbar (Bereiche, Reihenfolge), Theme, Akzentfarbe, Dichte
- [x] Infobereich/Hintergrundbetrieb, Start mit Windows, globales Tastenkürzel, Windows-Benachrichtigungen
- [ ] Auf Windows bestätigt: X → läuft im Infobereich weiter, Tastenkürzel, Benachrichtigungen *(Test durch Malik)*

## ✅ Phase 9 – Feinschliff & Release
- [x] Updater: regelmäßige Prüfung, Benachrichtigung, optional automatische Installation
- [x] App-Symbol für alle Größen, Diagnose kopieren, Dokumentation
- [ ] Release 0.5.0 veröffentlicht und per Auto-Update von 0.4.0 installiert *(Test durch Malik)*

## ✅ Zusätzlich in 0.5.0
- [x] Roblox (automatisch aus den Protokollen + per Link), Roblox-Spielzeit
- [x] Bilder-Korrektur (lokaler Steam-Cache, neue CDN-Pfade, Titelsuche für andere Launcher)
- [x] Erfolge aller Steam-Spiele, Steam-Level & Abzeichen

## ✅ Phase 10 – Hardware-Center & Speicher-Manager (Erweiterung Phase 1, 0.6.0)
- [x] Hardware: CPU/RAM live, NVIDIA-GPU über NVML, andere GPUs Name + VRAM, Temperaturen nur wenn gemeldet
- [x] Anpassbare Karten, optionaler Verlauf mit Aufbewahrung, Hardware pro Spielsitzung
- [x] Speicher: Laufwerke, Ordner-Analyse (Hintergrund, abbrechbar), Spielgrößen, Aufräumen in den Papierkorb, Warnungen
- [ ] Auf Windows mit echter Hardware bestätigt *(Test durch Malik)*
- [ ] Phase 10b: FPS über Windows-Ereignisaufzeichnung (ETW), ohne Injection

## ✅ Phase 11 – Guardian & Automatisierung (Erweiterung Phase 2, 0.7.0)
- [x] Guardian: Inventar mit SHA-256, Schnell-/Gründlich-/Vollprüfung, Update vs. auffällig, Übernehmen, Snapshots, Wiederherstellung, Launcher-Reparatur
- [x] Automatisierung: Regeln WENN → UND → DANN, Editor, Vorlagen, Test, Verlauf, Sicherheitsregeln
- [x] Einstellungen neu gestaltet (Kategorien, Suche, neue Optionen)
- [ ] Auf Windows bestätigt *(Test durch Malik)*

## ✅ Phase 12/13 – GAMEVAULT Remote & Download-Manager (Erweiterung Phase 3, 0.8.0)
- [x] Download-Manager: Warteschlange, Pause/Fortsetzen (HTTP-Range), Tempolimit, parallel, Wiederholungen, nie ausführen
- [x] Remote-Server (aus per Standard): TLS + Zertifikat-Pinning, QR-Kopplung mit Bestätigung, Rechte pro Gerät
- [x] Android-App: Übersicht, Steuerung, Downloads, Zwischenablage, Benachrichtigungen, Bildschirm teilen (H.264)
- [x] Bildschirm-Seite am PC (WebCodecs), Gesundheitswarnungen (Temperatur, Absturz), Download-Automatisierung
- [ ] APK im Release gebaut *(GitHub Actions beim nächsten Tag)*
- [ ] Auf Windows + Android bestätigt *(Test durch Malik)*
- [ ] Später: Verbindung außerhalb des WLANs (Architektur vorbereitet: Geräte, Token und Protokoll sind netzunabhängig)
