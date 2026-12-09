# Auto-Updates einrichten (einmalig, ca. 15 Minuten)

Der Auto-Updater ist fertig eingebaut. Damit er funktioniert, braucht er zwei Dinge, die nur du anlegen kannst:
ein **GitHub-Repo** (dort liegen die Installer) und einen **Signierschlüssel** (damit GAMEVAULT nur echte Updates von dir
installiert und keine manipulierten).

So läuft es danach:
neue Version → Code auf GitHub + Versions-Tag → GitHub baut den Installer automatisch → deine installierte App
meldet „Version X ist verfügbar“ → ein Klick → aktualisiert und neu gestartet. Deine Daten bleiben erhalten.

---

## 1. Repo auf GitHub anlegen

1. Öffne <https://github.com/new>
2. Name: `GAMEVAULT`
3. Sichtbarkeit: **Public**
   (Die App lädt Updates ohne Login herunter – bei einem privaten Repo ginge das nicht. Dein Code ist dann öffentlich sichtbar.)
4. **Keine** README, .gitignore oder Lizenz hinzufügen → „Create repository“

## 2. Signierschlüssel erzeugen

In PowerShell:

```powershell
cd D:\Projekte\GAMEVAULT
npx tauri signer generate -w "$env:USERPROFILE\.tauri\gamevault.key"
```

Vergib ein Passwort und merk es dir. Es entstehen zwei Dateien in `C:\Users\<du>\.tauri\`:

| Datei | Bedeutung |
|---|---|
| `gamevault.key` | **Geheim!** Niemandem zeigen, nie ins Repo legen. Mach eine Sicherungskopie (z. B. USB-Stick). Geht sie verloren, kann die installierte App keine Updates mehr annehmen. |
| `gamevault.key.pub` | Öffentlich – kommt in die App. |

## 3. Schlüssel und Repo in GAMEVAULT eintragen

Schick mir einfach den **Inhalt von `gamevault.key.pub`** und deinen **GitHub-Benutzernamen** – ich trage beides ein.

Oder selbst in `src-tauri\tauri.conf.json`:

```json
"plugins": {
  "updater": {
    "pubkey": "HIER DER INHALT VON gamevault.key.pub",
    "endpoints": ["https://github.com/DEIN-NAME/GAMEVAULT/releases/latest/download/latest.json"],
```

## 4. Geheimnisse bei GitHub hinterlegen

Im Repo: **Settings → Secrets and variables → Actions → New repository secret**

| Name | Wert |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | kompletter Inhalt von `gamevault.key` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | dein Passwort aus Schritt 2 |

## 5. Code hochladen

[Git für Windows](https://git-scm.com/download/win) installieren (falls noch nicht da), dann:

```powershell
cd D:\Projekte\GAMEVAULT
git init
git add .
git commit -m "GAMEVAULT 0.3.0"
git branch -M main
git remote add origin https://github.com/DEIN-NAME/GAMEVAULT.git
git push -u origin main
```

## 6. Erste Version veröffentlichen

```powershell
git tag v0.3.0
git push origin v0.3.0
```

Unter **Actions** im Repo siehst du den Build (ca. 10–20 Minuten). Danach gibt es unter **Releases**
`GAMEVAULT v0.3.0` mit dem Installer und der Datei `latest.json`.

**Diesen Installer einmal von Hand installieren.** Ab dann aktualisiert sich GAMEVAULT selbst.

---

## Später: neue Version herausbringen

1. Versionsnummer erhöhen (macht normalerweise Claude): `package.json`, `src-tauri\tauri.conf.json`, `src-tauri\Cargo.toml`
2. ```powershell
   git add .
   git commit -m "GAMEVAULT 0.5.0"
   git push
   git tag v0.5.0
   git push origin v0.5.0
   ```
3. Nach dem Build meldet deine App: „GAMEVAULT 0.5.0 ist verfügbar“.

> Tipp: Wenn du GitHub unter claude.ai → Einstellungen → Connectors verbindest, kann Claude Schritt 5 und
> neue Versionen direkt für dich hochladen.

## Datenschutz

Beim Prüfen auf Updates fragt GAMEVAULT nur die Datei `latest.json` deines GitHub-Repos ab. Es werden keine
Bibliotheks- oder Nutzungsdaten gesendet. Die automatische Prüfung beim Start lässt sich in den Einstellungen abschalten.


## Neue Version veröffentlichen

1. Claude erhöht die Versionsnummer (z. B. 0.5.0 → 0.5.1) und überträgt die Dateien.
2. Im Projektordner:
   ```powershell
   git add -A
   git commit -m "GAMEVAULT 0.4.1"
   git push
   git tag v0.4.1
   git push origin v0.4.1
   ```
3. Unter **Actions** warten, bis der Build grün ist. Das Release erscheint unter **Releases**.
4. Installierte GAMEVAULT-Versionen zeigen beim nächsten Start das Update an.

> **Hinweis zu 0.3.0 → 0.4.0:** In 0.3.0 war das Update-Plugin nicht aktiv. 0.4.0 muss deshalb **einmal von Hand**
> installiert werden (Setup aus dem Release herunterladen). Ab 0.4.0 laufen Updates automatisch.

> **Ab 0.5.0** sucht GAMEVAULT alle 6 Stunden nach Updates – auch im Hintergrund – und meldet neue Versionen per
> Windows-Benachrichtigung. Unter Einstellungen → Updates kannst du „Updates automatisch installieren“ einschalten.
