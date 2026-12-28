# GAMEVAULT – Entwicklerdoku

## Architektur

```
GAMEVAULT/
├─ src/                          Frontend (React + TypeScript strict + Tailwind 4)
│  ├─ types/api.ts               TypeScript-Spiegel der Rust-DTOs
│  ├─ lib/api.ts                 typisierte Wrapper für alle Tauri-Befehle (einziger invoke-Ort)
│  ├─ lib/actions.ts             alle schreibenden Aktionen (Demo-Sperre + Refresh)
│  ├─ lib/data.ts                Lesezugriff: echtes Backend oder Demo-Daten
│  ├─ lib/demo.ts, localQuery.ts Demo-Modus (erfundene Spiele, nur im Speicher)
│  ├─ lib/mockBackend.ts         nur Browser-Vorschau (npm run dev ohne Tauri), nie in der App aktiv
│  ├─ stores/                    Zustand-Stores (settings, nav, library, notifications, dialogs, toast)
│  ├─ i18n/                      de.ts / en.ts – gleiche Schlüssel per TypeScript erzwungen
│  ├─ components/ui|layout|games wiederverwendbare Bausteine
│  └─ pages/                     Home, Library, GameDetails, Settings, ComingSoon
└─ src-tauri/                    Desktop + Backend (Rust)
   ├─ src/commands.rs            dünne Tauri-Befehlsschicht
   ├─ src/background.rs          Hintergrunddienste (Prozessüberwachung, Steam-Aktualisierung)
   ├─ src/updater.rs             Auto-Updater (GitHub Releases, signiert)
   ├─ src/state.rs               AppState, DB-Zugriff im Hintergrund-Thread
   ├─ src/ipc_tests.rs           Vertragstests: echte Befehle über Tauris IPC
   └─ crates/gamevault-core/     Kernlogik ohne UI-Abhängigkeit
      ├─ migrations/*.sql        versionierte Schema-Migrationen
      └─ src/
         ├─ db/                  StorageService (SQLite, WAL, Foreign Keys) + Migrationen
         ├─ paths.rs             Pfad-Normalisierung und -Validierung
         ├─ launchers.rs         erlaubte Launcher-Links (steam://, uplay:// …)
         ├─ integrations/        Plattform-Adapter: steam.rs (Erkennung), vdf.rs (Valve-Format)
         ├─ tracking.rs          Prozess-Zuordnung, Sitzungen, Absturz-Wiederherstellung
         └─ services/            library, collections, artwork, launch, notifications, settings, steam (Import)
```

Regeln:
- Keine Anwendungslogik in React-Komponenten – Komponenten rufen `actions`/`data`/`api`.
- Windows-, Datei- und Prozess-Logik nur in Rust.
- Jeder Fehler hat einen stabilen `code` (+ optional `reason`/`field`). Das Frontend übersetzt ihn;
  technische Details landen nur im Log und im aufklappbaren Diagnosebereich.

## Datenbank

- Version steht in `PRAGMA user_version`. Jede Migration läuft in einer eigenen Transaktion.
- Gibt es ausstehende Migrationen für eine bestehende DB, wird vorher eine Kopie
  `gamevault.db.v<alt>-<zeit>.bak` angelegt.
- Eine DB von einer *neueren* GAMEVAULT-Version wird nicht angefasst (`schema_too_new`).
- Persönliche Daten (`game_personal`) sind von Metadaten (`games`) getrennt.
- Neue Migration: `crates/gamevault-core/migrations/000N_name.sql` anlegen und in
  `db/migrations.rs` → `MIGRATIONS` eintragen. Nie alte Migrationen ändern.

## Neuen Befehl hinzufügen

1. Funktion im passenden Service (`gamevault-core`) + Rust-Test
2. `#[tauri::command]` in `src-tauri/src/commands.rs`, in `lib.rs` registrieren
3. Wrapper in `src/lib/api.ts`, Typen in `src/types/api.ts`
4. Vertragstest in `src-tauri/src/ipc_tests.rs` (Argumentnamen genau wie im Frontend)

## Sicherheit

- Spiele werden ohne Shell gestartet (`Command::new(exe).args([...])`), Pfade werden beim Hinzufügen
  *und* beim Start geprüft. Nur `.exe`-Dateien.
- Eigene Bilder werden in den App-Ordner **kopiert** (Original bleibt), Typ per Datei-Header geprüft,
  max. 25 MB. Gelöscht werden nur Dateien innerhalb des Artwork-Ordners.
- Asset-Protokoll ist auf `$APPDATA/artwork/**` und `$APPDATA/thumbs/**` beschränkt, CSP ist gesetzt.
- Keine Telemetrie, kein Konto. Netzwerk nur für Bilder/Metadaten (abschaltbar), Steam-API (eigener Schlüssel im Windows-
  Anmeldeinformationsspeicher), Update-Prüfung, eigene Downloads und Remote.
- Remote: TLS mit Zertifikat-Pinning, nur eigene Netze, Login-Bremse und Verbindungslimit (`src/remote/guard.rs`).
- GitHub Actions sind auf Commits festgesetzt; `security.yml` prüft wöchentlich mit `npm audit` und `cargo audit`.

## Tests

| Bereich | Befehl | Inhalt |
|---|---|---|
| Rust Core | `cargo test -p gamevault-core` | Migrationen (inkl. Rollback), Settings, Bibliothek, Filter, Duplikate, Sammlungen, Artwork, Start, 2000-Spiele-Last |
| IPC-Vertrag | `cargo test -p gamevault --lib` | echte Befehle über Tauri-IPC mit den Argumenten aus `api.ts` |
| Frontend | `npm test` | i18n-Vollständigkeit/Platzhalter, Filterlogik, Formatierung |
| Typen | `npm run typecheck` | TypeScript strict |

Start-Tests benutzen nur ein vom Test selbst erzeugtes Skript – nie Programme des Nutzers.

## Browser-Vorschau

`npm run dev` und dann `http://localhost:1420` im Browser öffnen: Die Oberfläche läuft mit einem
Speicher-Backend (`mockBackend.ts`), oben steht „Browser-Vorschau“. Nur für UI-Arbeit gedacht.

## Spielzeit-Erfassung

`background.rs` liest alle 3 s die Prozessliste (`sysinfo`) und übergibt sie an `tracking::Tracker::tick`.
Die Zuordnung (`match_process`) ist eine reine Funktion und vollständig getestet:
manueller Prozessname > Ausschlussliste > exakte Startdatei > längster Installationsordner.
Ordner müssen mindestens drei Ebenen tief sein (nie ein Laufwerk oder `D:\Games` als Ganzes).

## Bausteine aus 1.0.0

| Thema | Oberfläche | Rust |
|---|---|---|
| Mods sofort erkennen, „Gemoddet“ | `pages/ModsPage.tsx` | `services/mod_watch.rs`, `src/mods_background.rs` |
| Tresortür (Start, Update, Willkommen) | `components/vault/*`, `lib/vault.ts` | `updater.rs` |
| Spielstart, Abspann, Meilensteine | `stores/moments.ts`, `components/moments/*` | `services/moments.rs`, `src/extras_cmds.rs` |
| Jahreszeiten | `lib/seasons.ts`, `lib/seasonScenes.ts` | – |
| Jahresrückblick | `components/year/*`, `lib/yearPicture.ts` | `services/year.rs` |
| Durchspielzeit, Reihen, Regal, Zufallswahl | `components/games/{BeatTimeCard,SeriesView,GameShelf,PickGame}.tsx` | `services/library.rs`, `services/series.rs` |
| Hintergrund, Designs | `components/settings/{LookParts,Designs}.tsx` | `services/designs.rs` |
| App-Symbol | `lib/logo.ts` | `src/app_icon.rs` (Bilder: `scripts/app-icons.py`) |
| Discord | `components/settings/Discord.tsx` | `services/discord.rs`, `src/discord.rs` |
| Tour und Extras | `stores/{tour,secrets}.ts`, `components/{tour,secrets}/*` | – |

## Bausteine aus 1.1.0

| Thema | Oberfläche | Rust |
|---|---|---|
| Himmel, Staub, Auspacken | `lib/{sky,dust}.ts`, `components/layout/DaySky.tsx`, `stores/unpack.ts` | – |
| Tresorraum | `lib/{roomLayout,vaultRoom}.ts`, `components/games/RoomView.tsx` (three.js) | – |
| Remote-Seite | `components/remote/*`, `lib/remoteLinks.ts` | `src/remote/{clip,photos}.rs`, `services/remote_log.rs` |
| Aufnahme, kleines Fenster | `lib/mirrorRecorder.ts`, `components/mirror/MiniMirror.tsx` | `src/remote/{capture,mini}.rs` |

Browser-Vorschau mit Beispieldaten: `http://localhost:1420/?seed`, dazu z. B. `&update`, `&welcome`, `&intro`,
`&season=halloween`, `&party=perfect`, `&hour=21.5`, `&dust`, `&pack=3`, `&mirror`, `&mini`. Ohne `?seed` verhält sie sich wie eine neue Installation.

## Releases

`.github/workflows/release.yml` baut bei jedem Tag `v*` den signierten Installer und veröffentlicht `latest.json`.
`src-tauri/tauri.release.conf.json` schaltet die Updater-Artefakte nur im CI-Build ein, damit lokale
`npm run tauri build` ohne Signierschlüssel weiter funktionieren. Einrichtung: `UPDATES.md`.
