# GAMEVAULT – Erweiterung (Phasen 10–13): Analyse & Integrationsplan

Stand: 0.6.0 · Grundlage: Prompt „GAMEVAULT – EXPANSION UPDATE“. Die vier neuen Phasen werden als **Phase 10–13**
geführt, damit sie nicht mit den abgeschlossenen Phasen 1–9 verwechselt werden.

## 1. Analyse des bestehenden Projekts

| Bereich | Bestand |
|---|---|
| Sprachen | TypeScript (Frontend), Rust (Backend/Windows), SQL (Migrationen) – keine weiteren |
| Desktop | Tauri 2, ein Fenster, eigener Titelbalken, Tray, Autostart, globales Kürzel, Windows-Benachrichtigungen |
| Frontend | React 19 + Vite, Tailwind 4, Zustand-Stores, Recharts, Lucide; Seiten lazy geladen |
| Backend | Workspace mit zwei Crates: `gamevault-core` (Logik, testbar ohne Tauri) und `src-tauri` (Befehle, Hintergrundjobs) |
| Datenbank | SQLite (rusqlite), versionierte Migrationen `0001`–`0007`, Einstellungen als validierte Schlüssel/Werte |
| Hintergrund | Tracking-Thread (Prozesse + sichtbares Fenster), Job-Flags (`enrich`, `achievements`, `media`, `backup`), Periodik-Thread |
| Sicherheit | Steam-Key im Windows-Anmeldeinformationsspeicher, Pfadprüfungen, Link-Allowlist, kein Shell-Aufruf mit Nutzereingaben |
| Navigation | Seitenleiste (Start, Bibliothek, Statistiken, Erfolge, Galerie, Mods, Backups, Einstellungen) |
| Release | GitHub Actions (`windows-latest`) baut, testet, signiert; Updater über `latest.json` |
| Tests | Rust-Unit-Tests (core), IPC-Vertragstests (Mock-Runtime), Vitest (Frontend) |

**Mögliche Konflikte**

- *Mehrere Hintergrund-Schleifen:* Neue Module hängen sich an den vorhandenen Periodik-Thread bzw. bekommen ein
  eigenes Job-Flag – keine zweite Ereignisschleife.
- *Globales Kürzel:* Das Plugin erlaubt mehrere Kürzel; Clipboard-Kürzel und GAMEVAULT-Kürzel werden gemeinsam verwaltet.
- *Benachrichtigungen:* Neue Kategorien laufen über `shell::notify` mit eigenen Einstellungen.
- *Navigation:* Neue Bereiche kommen als Gruppen „PC“ und „Werkzeuge“ in die bestehende Seitenleiste.

## 2. Technische Grenzen (ehrlich)

| Wunsch | Bewertung | Lösung |
|---|---|---|
| CPU-Temperatur | Windows hat keine offizielle Schnittstelle ohne Kernel-Treiber. Der übliche Treiber (WinRing0) gilt als unsicher und wird von Defender blockiert. | Wird als „nicht verfügbar“ angezeigt – nie geschätzt. |
| GPU-Werte | NVIDIA: offizielle NVML-Bibliothek (Teil des Treibers). AMD/Intel: Name und VRAM über DXGI, Auslastung später über Windows-Leistungsindikatoren. | NVML zuerst, fehlende Werte = „nicht verfügbar“. |
| FPS | Zuverlässig nur über Windows-ETW (wie PresentMon). Braucht Administratorrechte oder die Gruppe „Leistungsprotokollbenutzer“. Injection/Overlay ist ausgeschlossen (Anti-Cheat). | Phase 10b: FPS-Messung über ETW, nur nach ausdrücklicher Einrichtung durch den Nutzer. Bis dahin ehrlich als „nicht eingerichtet“. |
| NVMe-Erkennung | Laufwerkstyp SSD/HDD liefert Windows direkt; NVMe braucht eine zusätzliche Geräteabfrage. | SSD/HDD/USB sofort, NVMe als Folgeschritt. |
| Android-APK | Das Android SDK ist in meiner Bauumgebung nicht erreichbar. | Android-Projekt im Ordner `android/`, APK-Build über GitHub Actions (wie der Windows-Build). |

## 3. Integrationsplan

### Phase 10 – PC System Center (diese Version)
- **Core:** `services/hardware.rs` (CPU/RAM/Laufwerke über `sysinfo`, Verlauf in `hw_samples`),
  `integrations/gpu.rs` (NVML dynamisch geladen, DXGI-Fallback), `services/storage.rs` (Laufwerke, Scanner,
  Kategorien, Spiele-Größen, Bereinigung über den Papierkorb, Warnungen).
- **Desktop:** `pc_cmds.rs`; Live-Abtastung nur solange die Hardware-Seite offen ist oder der Verlauf aktiv ist;
  Scanner als abbrechbarer Job mit Fortschritts-Events; Speicher-Warnungen im Periodik-Thread.
- **UI:** Seiten „Hardware“ und „Speicher“ unter einer neuen Gruppe „PC“ in der Seitenleiste.
- **Einstellungen:** `hwWidgets`, `hwIntervalSec`, `hwHistory`, `hwRetentionDays`, `storageAlerts`, `storageMinFreeGb`, `storageMinFreePct`.

### Phase 11 – Guardian & Automation
- **Guardian:** Tabellen `guardian_apps`, `guardian_files` (relativer Pfad, Größe, Änderungszeit, SHA-256),
  `guardian_snapshots`. Hashes werden nur neu berechnet, wenn sich Größe oder Änderungszeit geändert haben.
  Quick/Deep/Full-Scan als abbrechbare Jobs. „Normales Update“ = viele Änderungen + neue Version/EXE-Zeitstempel;
  auffällig = einzelne fehlende oder veränderte Kerndateien.
  Reparatur nur über vorhandene Sicherungen oder den offiziellen Launcher (`steam://validate/…`, Epic „Überprüfen“).
- **Automation:** Regeln `TRIGGER → CONDITION → ACTION` als JSON in `automation_rules`, Verlauf in
  `automation_runs`. Aktionen sind feste Typen; „Eigener Befehl“ nur lokal angelegt, sichtbar und bei jeder Ausführung
  protokolliert, mit Bestätigung bei kritischen Aktionen. Niemals aus dem Netz oder vom Handy.

> **Stand 0.8.0:** Phase 12 und 13 sind gebaut (Erweiterung Phase 3). Entscheidungen beim Bau: Die Zwischenablage
> wurde als Austausch Handy ↔ PC in die App eingebaut (statt eines Verlaufsfensters am PC). Die Android-App nutzt
> klassische Android-Views statt Jetpack Compose (keine Fremdbibliotheken außer dem QR-Scanner) und eine dauerhafte
> TLS-WebSocket-Verbindung statt WorkManager-Abfragen – so kommen Meldungen sofort.

### Phase 12 – Clipboard & Download Manager
- **Clipboard:** Windows-Clipboard-Listener in Rust; respektiert die offiziellen Markierungen
  `ExcludeClipboardContentFromMonitorProcessing` / `CanIncludeInClipboardHistory = 0` (Passwortmanager setzen diese).
  Kleines Schnellfenster über eigenes globales Kürzel, Einträge in SQLite (Bilder als Dateien), Ausschlussliste,
  Speicherdauer, „Pausieren“.
- **Downloads:** Rust-Downloader mit HTTP-Range (Fortsetzen), Warteschlange, Prioritäten, Limits,
  SHA-256-Prüfung, `.part`-Dateien, nie automatisches Ausführen.

### Phase 13 – GAMEVAULT Remote (Android)
- **Desktop:** Remote-Server standardmäßig **aus**; nur im lokalen Netz; TLS mit selbst erzeugtem Zertifikat, dessen
  Fingerabdruck im QR-Code steht (Pinning). Pairing-Token einmalig, 2 Minuten gültig, Bestätigung am PC, Rate-Limit;
  Geräte-Token nur gehasht gespeichert und jederzeit widerrufbar. API `/api/v1/…` mit festen Befehlen.
- **Android:** Kotlin + Jetpack Compose, Keystore für Token, WorkManager für ressourcenschonende Statusabfragen,
  lokale Benachrichtigungen; Build über GitHub Actions → installierbare APK.

## 4. Ablauf
Jede Phase endet mit Tests, Fehlerbehebung, Prüfung der bestehenden Funktionen und einem Bericht im `CHANGELOG.md`.
Erst danach beginnt die nächste Phase.

## Erweiterung 0.9.0 – Mods, Minecraft, Handy als Erweiterung (Architektur)

| Bereich | Neu | Wo |
|---|---|---|
| Archive | ZIP/7z/RAR lesen & entpacken, `safe_rel` gegen Zip-Slip, Größen-/Eintragslimits | `core/services/archive.rs` (`sevenz-rust2`, `unrar-ng`) |
| Mod-Import | Erkennung (Struktur, Manifeste, Dateiname) mit Konfidenz, Platzierung nach Spielstruktur, Rollback, Eingang „Nicht zugeordnet“ (Kopie in `Dokumente\GAMEVAULT\Mod-Eingang`), Konflikte | `core/services/mod_import.rs`, Migration `0012` |
| Minecraft | Launcher-/Profil-Erkennung (nur lesend), Mods pro Profil über `.jar.disabled`, Start per Launcher-Argumenten | `core/integrations/minecraft.rs`, `src/minecraft_cmds.rs`, Migration `0013` |
| Abzeichen | Abzeichen pro Spiel aus dem Steam-Web-API-Abgleich | `core/services/achievements.rs::game_badges` |
| Dateiübertragung | Upload/Download in Stücken, Stand in der DB (fortsetzbar), SHA-256, gerätegebunden, Freigabe-Ordner | `core/services/transfer.rs`, Migration `0014`, `src/remote/extra.rs` |
| Handy-Module | Spiele schließen, sperren, Statistik, Erfolge, Spielstände, Regeln (ohne `RunCommand`), Guardian, Einstellungs-Allowlist | `src/remote/extra.rs` |
| Handy steuern | Eingaben vom PC (Allowlist, Werte begrenzt) → Accessibility-Gesten am Handy, Erlaubnis pro Sitzung | `remote_control*`, Android `control/` |
| PC-Bildschirm | GDI-Aufnahme, Skalierung, Änderungserkennung, JPEG, Flusskontrolle über Bestätigungen (max. 3 offen) | `core/services/screen.rs`, `src/remote/screen.rs` |
| Unterwegs | Tailscale-Adressen (100.64/10) in Adressliste und `welcome.hosts`; Handy speichert neue Adressen | `src/remote/tls.rs`, Android `Store.addHosts` |

Neue Rechte: `close`, `files`, `settings`, `screen`. Alle bestehenden Geräte behalten ihre Rechte; neue sind aus.
