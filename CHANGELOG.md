# Changelog

## 1.1.0 – Tresorraum und mehr Remote (2026-12-28)

### Das Wichtigste

- **Tresorraum:** Neue Ansicht der Bibliothek: Du läufst in 3D durch einen Tresor, jedes Spiel ist ein Schließfach. WASD
  oder Pfeile zum Laufen, Ziehen zum Umsehen, ein Klick öffnet das Fach. Abgeschlossene Spiele haben einen goldenen Rahmen.
- **Tag und Nacht:** Hinter der App ist ein Himmel mit Sonnenaufgang, Tag, Sonnenuntergang, Sternen und der echten
  Mondphase. Ein eigener Hintergrund hat Vorrang.
- **Staubige Cover:** Spiele, die du über 60 Tage nicht gespielt hast, setzen Staub an. Mit der Maus wischst du ihn weg.
- **Neue Spiele auspacken:** Neue Spiele aus deinen Launchern kommen als Packung, die du aufreißt und Karte für Karte
  umdrehst.
- **Fünf neue geheime Extras:** Damit sind es zehn.

Alles lässt sich einzeln abschalten: Einstellungen → **Animationen & Tipps**.

### Remote am PC

- **Handy-Bildschirm aufnehmen:** Bild oder Video mit einem Klick, während das Handy seinen Bildschirm teilt. Beides liegt
  in `Dokumente\GAMEVAULT\Handy-Aufnahmen` und in der Galerie. Das Handy zeigt an, wenn der PC aufnimmt.
- **Kleines Fenster:** Der Handy-Bildschirm bleibt klein über allen anderen Fenstern.
- **Dateien hinziehen:** Zieh Dateien aus Windows auf ein Handy, um sie dorthin zu schicken.
- **Neueste Fotos vom Handy:** als Vorschau auf der Remote-Seite, ein Klick holt das Original. Das schaltest du am Handy
  ein (Mehr → „Neueste Fotos am PC zeigen“); Android fragt dann nach dem Recht.
- **Gemeinsame Zwischenablage:** Am PC kopiert, am Handy einfügen. Vom Handy zum PC geht es, solange die App dort offen
  ist. Aus, bis du es einschaltest. Als Passwort markierte Texte werden nicht übertragen.
- **Verbindungsanzeige:** WLAN, Kabel oder Tailscale, dazu Verzögerung und Tempo pro Handy.
- **Protokoll:** Welches Handy hat wann was gemacht? Ohne Inhalte, nur auf diesem PC, jederzeit löschbar.
- **Rechte mit einem Klick:** „Nur ansehen“, „Gast“ (ansehen und Spiele starten, endet nach einer Stunde von selbst) und
  „Alles“.
- **Zeitplan:** Remote läuft auf Wunsch nur zu bestimmten Zeiten.

Für Fotos, Zwischenablage und Zeitplan braucht auch das Handy die Version 1.1.0 (Mehr → Updates).

### Behoben

- Nach einem Fehler beim Entschlüsseln blieb der Handy-Bildschirm schwarz, bis man die Seite neu öffnete. Jetzt erholt er
  sich von selbst. PCs ohne passende Grafikkarte zeigen ihn über den Prozessor an.
- Im hellen Design waren gelbe, grüne und rote Texte schlecht lesbar.
- Die Datenbank wird auf Version 17 gebracht. Vorher legt GAMEVAULT wie immer eine Kopie an.

## 1.0.0 – Der Tresor geht auf (2026-12-28)

### Das Wichtigste

- **Mods sofort erkannt:** GAMEVAULT sieht neue Mods, sobald sie im Spielordner liegen: live auf der Mods-Seite, nach
  jedem Spielen und alle paar Minuten im Hintergrund. Neue Mod-Ordner werden von selbst übernommen. Auch Mods **zwischen
  den Spieldateien** werden gefunden, zum Beispiel die PSARC-Dateien von Ghost of Tsushima, DLL- und ASI-Mods neben der
  Spiel-`.exe`, Bethesda-Plugins und Unreal-Paks. Ist sich GAMEVAULT nicht sicher, fragt es einmal „Ist das eine Mod?“.
  Spiele mit aktiven Mods tragen das Schild **„Gemoddet“** (Karten, Liste, Spielseite), neue Mods zusätzlich „Neu“.
- **Tresortür-Animation:** Beim Start dreht sich das Rad und die Tür geht auf (ein Klick überspringt sie). Updates laufen
  in einem eigenen Vollbild mit Fortschritt und einer Liste, was neu ist – und danach begrüßt dich die neue Version.
- **Jahresrückblick:** Dein Spielejahr als Geschichte: Stunden, Spiel des Jahres, Rekorde, Lieblingszeit, Erfolge. Am Ende
  gibt es ein Bild zum Speichern oder direkt Einfügen in Discord und WhatsApp. Zu finden unter Statistiken und vom
  20. Dezember bis 10. Januar auch auf der Startseite.
- **Neues in der Bibliothek:** „Was soll ich spielen?“ lost ein Spiel aus, die **Durchspielzeit** zeigt, wie viel noch
  fehlt, **Spielreihen** sammeln alle Teile mit deinem Fortschritt, und das **Spieleregal** zeigt deine Spiele als Hüllen
  in 3D. Außerdem merkt sich die Bibliothek, wie weit du gescrollt hast.
- **Besondere Momente:** Beim Start eines Spiels erscheint groß sein Cover, bis es läuft. Danach gibt es einen Abspann mit
  Spielzeit, neuen Erfolgen und Bildern der Runde. 100 Stunden, ein abgeschlossenes Spiel und alle Erfolge werden gefeiert.
- **Mehr eigenes Aussehen:** Videos als Hintergrund, 8 Schriftarten, das App-Symbol in 10 Farben, Schnee, Feuerwerk und
  Fledermäuse passend zur Jahreszeit – und dein ganzes Design als Datei zum Verschicken.

Alle Animationen lassen sich einzeln abschalten: Einstellungen → **Animationen & Tipps**.

### Weitere Neuerungen

- **Minecraft – zwei Knöpfe:** „Profil starten“ startet genau dieses Profil, „Nur Launcher öffnen“ öffnet nur den Launcher.
- **Discord-Status:** Zeigt in Discord Spiel, Cover und Spielzeit. Dafür brauchst du einmalig eine eigene, kostenlose
  Application ID; die Anleitung steht unter Einstellungen → Spielen → Discord. Ohne sie bleibt die Funktion aus.
- **Einführungstour** für neue Installationen, jederzeit überspringbar. Wer GAMEVAULT schon hat, bekommt sie nicht
  ungefragt; unter Einstellungen → Animationen & Tipps lässt sie sich starten.
- **Lade-Tipps:** kurze Tipps bei den Animationen – auch eigene.
- **Geheime Extras:** Es sind fünf. Mehr wird nicht verraten.

### Handy (GAMEVAULT Remote)

- **Widget für den Startbildschirm:** zeigt, ob dein PC an ist, was gerade läuft und wie warm er ist. Antippen öffnet die
  App. Hinzufügen geht unter Mehr → Widget oder über den Startbildschirm.
- **Tresor-Animation** beim Öffnen der App und ein neuer Update-Bildschirm mit Fortschritt und „Das ist neu“.

### Sicherheit

- **Remote gegen Raten geschützt:** Nach 8 falschen Anmeldungen ist eine Adresse erst 5 Minuten, dann immer länger
  gesperrt. Die Zahl offener Verbindungen ist begrenzt. Öffnest du am PC „Handy koppeln“, beginnt jedes Gerät neu.
- **Nur eigene Netze:** Der Remote-Dienst antwortet nur noch Geräten aus dem Heimnetz, per Kabel oder über Tailscale –
  auch dann, wenn jemand am Router einen Port öffnet.
- **Bausteine aktualisiert und festgesetzt:** neue ZIP-Bibliothek; GitHub baut nur noch mit fest vorgegebenen Versionen
  fremder Bausteine und sucht jede Woche nach bekannten Sicherheitslücken.
- **Designs von anderen** können nur Aussehen ändern: Es zählen ausschließlich bekannte Einstellungen, Bilder werden am
  Inhalt geprüft und in der Größe begrenzt.

### Behoben

- Menüs, Tooltips und Scroll-Stellen saßen falsch, wenn die Oberfläche nicht auf 100 % stand.
- Ein ungültiges Hintergrundbild löschte das bisherige.
- Das Status-Schild auf den Karten war oft abgeschnitten.
- Die Datenbank wird auf Version 16 gebracht. Vorher legt GAMEVAULT wie immer eine Kopie an.

## 0.9.8 – Mehr Spiel-Status, Galerie beim Spiel, Minecraft-Profile direkt starten (2026-12-20)

- **Neue Spiel-Status:** „Noch nicht abgeschlossen“ und „Abschließen nicht möglich“ (z. B. Multiplayer- oder
  Endlosspiele). Die bisherigen heißen jetzt „Will ich noch spielen“, „Noch am Spielen“, „Abgeschlossen“ und
  „Abgebrochen“. Bestehende Status bleiben erhalten (Datenbank-Migration 15).
- **Status in der Bibliothek:** Jedes Spiel zeigt seinen Status als farbiges Abzeichen auf dem Cover. Ein Klick darauf
  ändert ihn direkt; Spiele ohne Status zeigen das Abzeichen beim Darüberfahren. Neuer Filter „Status“ und eine
  Einstellung „Status auf Karten anzeigen“.
- **Galerie beim Spiel:** Screenshots und Videos aus der Galerie erscheinen beim jeweiligen Spiel – als Vorschau in der
  Übersicht und im neuen Reiter „Galerie“ (mit Vollbild-Ansicht).
- **Minecraft – Profile direkt starten:** „Profil starten“ startet genau dieses Profil bei **NoRisk** (Launcher ab
  0.6.22, über seinen Startbefehl), **Modrinth** (App ab 0.15, über den Instanz-Link, den auch ihre Desktop-Verknüpfungen
  nutzen) sowie wie bisher Prism, MultiMC und ATLauncher. Modrinth wird jetzt auch im neuen Datenformat der App
  (seit Mitte 2026) richtig gelesen. LabyMod, Lunar, Badlion und CurseForge bieten keinen Start eines bestimmten
  Profils von außen – dort öffnet GAMEVAULT den Launcher; beim offiziellen Launcher ist das Profil schon ausgewählt.
- **Tailscale-Anleitung ausführlicher:** sieben Schritte mit Erklärungen (erledigte werden abgehakt) und ein Bereich
  „Wenn es nicht klappt“.

## 0.9.7 – Unterwegs verbinden, flüssigere Bildübertragung, Update-Hinweis ohne PC (2026-12-15)

- **PC-Bildschirm auf dem Handy deutlich flüssiger und schärfer:** Aufnahme und Kodieren laufen jetzt parallel,
  Skalieren mit SIMD und echtem Filter (Schrift bleibt lesbar, kein Flimmern), ein etwa 2,5× schnellerer
  JPEG-Encoder mit ~35 % kleineren Bildern, ohne das bremsende CAPTUREBLT (Mauszeiger flackert nicht mehr). Das Handy
  dekodiert in einem eigenen Thread, zeigt immer das neueste Bild und in voller Farbtiefe (vorher RGB 565 →
  Farbstufen). Bei schwacher Verbindung wird erst leicht die Qualität, dann die Größe reduziert statt alles matschig.
  Ab Qualität 85 volle Farbauflösung (scharfe farbige Schrift). Neue Stufen: Mobil, Mittel, Scharf, 60 fps, 120 fps.
- **Übertragung bleibt an:** PC-Bildschirm ansehen und Handy-Bildschirm teilen enden nicht mehr bei einem
  Verbindungsabbruch (WLAN-Wechsel, mobile Daten). Beide warten bis zu 10 Minuten und laufen von selbst weiter –
  bis du sie beendest oder ein Gerät ausgeht.
- **Unterwegs über mobile Daten (Tailscale):** neue Karte „Unterwegs“ unter Remote mit Anleitung, Download-Knopf und
  „Firewall freigeben“ (nur für das Tailscale-Netz 100.64.0.0/10 und den Remote-Port). Das Handy wählt über mobile
  Daten automatisch eine eigene, sparsame Bildqualität und zeigt unter „Verbindung prüfen“, ob Tailscale fehlt.
- **Herunterfahren/Neustart vom Handy:** 5 Sekunden vor dem Ausschalten bittet GAMEVAULT alle offenen Programme
  (und Launcher im Tray wie Steam, Epic, Discord), sich normal zu schließen – so können sie noch speichern. Danach
  beendet Windows den Rest. Wurde das Ausschalten inzwischen abgebrochen, bleibt alles offen.
- **Update-Hinweis ohne PC:** Das Handy prüft etwa zweimal am Tag im Hintergrund bei GitHub und schickt eine
  Benachrichtigung, wenn eine neue Version da ist – auch wenn die App zu ist und kein PC verbunden ist.

## 0.9.5 – Handy: Updates direkt in der App (2026-12-15)

- **Neu: Updates direkt in der Handy-App** (Mehr → Updates). Die App fragt beim Start höchstens alle 6 Stunden
  bei GitHub nach einer neuen Version, lädt die APK und installiert sie über Android – ohne Deinstallieren, die
  Kopplung bleibt. Vorher prüft sie Schlüssel und Version und nennt statt „App nicht installiert“ den echten Grund
  (anderer Schlüssel, ältere Version, Play Protect/Auto Blocker, zu wenig Speicher).

## 0.9.4 – Handy: Ursache für leere Seiten und Verbindungsabbrüche behoben (2026-12-14)

- **Behoben (seit 0.9.0):** Antworten des PCs wurden im Netzwerk-Hintergrund statt im Bildschirm-Teil der App
  verarbeitet. Dadurch blieben Tabs, Laufwerke, Programme und Spielelisten leer, und die Verbindung brach etwa jede
  Minute ab. Gefunden über das Protokoll und den Bildschirmaufbau direkt vom Handy; ein neuer Test prüft das.
- Verbindung über eine einfache TLS-Verbindung (Senden wird nicht mehr durch gleichzeitiges Empfangen aufgehalten).
- Ein geändertes PC-Zertifikat löst die Kopplung nicht mehr automatisch auf – „Erneut“ im Hinweis führt zum
  Neu-Koppeln.
- Die PC-App findet adb jetzt auch, wenn es mit `winget install Google.PlatformTools` installiert wurde.
- `android\Handy-testen.bat`: per Doppelklick testen (installiert adb, tippt alle Tabs an, speichert Screenshots,
  Bildschirmaufbau und Protokolle).

## 0.9.3 – Handy: Tabs wieder sichtbar (2026-12-14)

- **Behoben:** Beim Wechsel auf „Spiele“, „Downloads“, „Bildschirm“ oder „Mehr“ blieb die Seite leer – nur der Tab,
  der beim Öffnen gezeigt wurde, war sichtbar. Tabs werden jetzt einmal aufgebaut und nur noch ein- und ausgeblendet
  (schneller, behalten ihre Scroll-Position); eine Seite kann nie mehr unsichtbar hängen bleiben.
- Fehlgeschlagene Anfragen an den PC stehen jetzt auch unter „Verbindung prüfen“.

## 0.9.2 – Fehlerbehebung Handy-Navigation (2026-12-14)

- **Behoben:** Die neue Navigationsleiste der Handy-App zog sich über den ganzen Bildschirm und verdeckte alle
  Seiten (sie wirkten leer, „Mehr“ war nicht erreichbar).
- Der PC schreibt jetzt auch erfolgreiche Handy-Verbindungen und Kopplungsanfragen ins Protokoll.
- **Handy-App im Look der Desktop-App:** ruhigere Flächen, deutlich weniger runde Ecken, Symbole in eckigen
  Kacheln, Abschnittstitel wie am PC, schwebende Leiste unten.
- **Desktop: viel mehr Farben** (Einstellungen → Darstellung → Farben): Hintergrund, Felder, Seitenleiste, Karten,
  Menüs, Rahmen, Text, Nebentext, dezenter Text, heller Akzent und die Statusfarben – jede einzeln, mit Zurücksetzen.
- **Desktop: eigene Bilder für einzelne Bereiche:** Seitenleiste, obere Leiste, Banner auf der Startseite
  (mit Begrüßung) sowie Fenster und Dialoge – abgedunkelt, damit Text lesbar bleibt.
- **Minecraft: Profil direkt starten** auch beim **offiziellen Launcher**: er öffnet sich mit dem gewählten Profil
  schon ausgewählt, du klickst nur noch „Spielen“. Prism, PolyMC, MultiMC und ATLauncher starten das Profil weiterhin
  ganz direkt. NoRisk, LabyMod, CurseForge, Modrinth, Badlion und Lunar bieten von außen keinen Profil-Start an –
  dort öffnet sich der Launcher.

## 0.9.1 – Verbindung repariert, Kabel, 120 fps, neues Design (2026-12-14)

### Handy-Verbindung

- **Behoben: Handy blieb auf „nicht verbunden“** und die Tabs luden nicht, wenn der PC das Handy nicht mehr kannte
  (am PC entfernt). Jetzt geht die App sofort zum Koppeln und sagt, warum.
- **Behoben: Koppeln scheiterte dauerhaft**, wenn am PC nicht rechtzeitig „Erlauben“ geklickt wurde – der Code war
  danach verbraucht. Jetzt bleibt er gültig, das Handy zeigt „Nochmal versuchen“. Der PC blinkt in der Taskleiste und
  zeigt eine Windows-Meldung, sobald ein Handy koppeln will.
- **Schnellere, stabilere Verbindung:** alle Adressen des PCs werden gleichzeitig probiert, die schnellste gewinnt.
  Solange die App offen ist, wird alle paar Sekunden neu verbunden (statt bis zu 30 s zu warten).
- **„Verbindung prüfen“** (Mehr → App): Zustand, Verbindungsweg (WLAN, Kabel, Tailscale), bekannte Adressen und die
  letzten Versuche mit Grund (z. B. „keine Antwort – Firewall?“). Protokoll kopierbar.
- Tabs zeigen ohne Verbindung eine klare Karte mit „Jetzt verbinden“ statt leer zu bleiben.

### Per USB-Kabel

- Mit **USB-Debugging** am Handy richtet GAMEVAULT die Verbindung über das Kabel selbst ein (`adb reverse`, adb aus
  Android Studio oder den Platform-Tools). Am schnellsten und stabilsten – ohne WLAN. Anzeige auf der Remote-Seite.
- Ohne Entwickleroptionen funktioniert auch **USB-Tethering** am Handy.

### 120 fps

- **Handy-Bildschirm am PC:** 30, 60, 90 oder **120 fps** (wenn das Handy so viel liefert).
- **PC-Bildschirm auf dem Handy:** neue Stufen **60 fps** und **120 fps**. Bei hohen Bildraten sind mehr Bilder
  gleichzeitig unterwegs. Wie viele wirklich ankommen, hängt von PC, Handy und Verbindung ab – am besten per Kabel.

### Neues Design

- **Handy-App neu gestaltet:** gleitende Navigation, Übergänge, Knöpfe geben beim Tippen nach, neue Leere- und
  Offline-Zustände, Spiele als **Kacheln oder Liste**.
- **Design-Seite in der Handy-App** (Mehr → Design): Hell / Dunkel / **AMOLED** / wie das System, 9 Farbthemen und
  „Wie Android“ (Material You), eigene Akzentfarbe, Abstände, Schriftgröße, Ecken, **eigenes Hintergrundbild**
  (abdunkeln, weichzeichnen), Glas-Effekt, Animationen an/aus.
- **Desktop-App:** neues Theme **AMOLED**, Ecken (kantig/rund/sehr rund), **farbige Flächen**, **Glas-Effekt** und
  **eigenes Hintergrundbild** (abdunkeln, weichzeichnen) unter Einstellungen → Darstellung.

### Minecraft

- **Profile nach Launcher gruppiert** (aufklappbar), innerhalb eines Launchers nach Bereichen (z. B. NoRisk: eigene,
  Server, Modpacks).
- **NoRisk Client (V3)** wird jetzt richtig gelesen: alle Profile mit Version, Loader und Spielzeit, Mods aus dem
  NoRisk-Launcher (nur anzeigen – an/aus im Launcher) und eigene Mods aus `custom_mods`.
- **LabyMod 4:** Modpacks und LabyMod-Versionen. **Badlion** (installierte Versionen) und **Lunar** (Profile).

### Testen auf dem eigenen Handy

- `android\test-on-phone.ps1` baut die App mit den Werkzeugen von Android Studio, installiert sie per Kabel und
  schreibt Handy- und PC-Protokoll nach `android\logs`. Gradle-Wrapper liegt jetzt bei.

## 0.9.0 – Mod-Manager 2.0, Minecraft, Handy als echte Erweiterung (2026-12-13)

### Mods

- **Mods per Drag & Drop** aus dem Explorer auf die Mods-Seite ziehen – Dateien, Ordner, ZIP, **7z** und **RAR**,
  auch mehrere auf einmal. Oder „Mods importieren“.
- **Automatische Spielerkennung** über Ordnerstruktur, Manifeste und Dateinamen, mit Trefferwahrscheinlichkeit:
  - sicher erkannt → direkt zugeordnet, unsicher → du bestätigst, nicht erkannt → Bereich **„Nicht zugeordnet“**
  - erkannt werden u. a. Cyberpunk 2077 (ArchiveXL/REDmod, redscript, RED4ext, CET), RDR2 (LML, Script Hook), GTA V,
    Skyrim/Fallout/Starfield/Oblivion (Script Extender, Plugins), Stardew Valley (SMAPI), Thunderstore-/BepInEx-Pakete,
    Factorio, RimWorld, tModLoader, Baldur's Gate 3, Elden Ring, The Witcher 3 und Minecraft
- **Richtig platziert:** Bringt ein Archiv die Spielstruktur mit (z. B. `archive/pc/mod` + `r6/scripts`), landet jeder
  Teil im passenden Mod-Ordner. Einzelne Dateien kommen direkt, alles andere in einen eigenen Ordner.
- **Nichts wird überschrieben:** Gibt es eine Datei schon, wird die Mod nicht installiert. Bei Fehlern wird alles
  Geschriebene zurückgenommen. Schutz vor Pfad-Tricks (Zip-Slip) und Archiv-Bomben.
- **Versionen, Loader und Abhängigkeiten** jeder Mod; fehlende Abhängigkeiten (SMAPI, Fabric) werden markiert.
- **Konflikte:** zwei aktive Mods mit derselben Datei oder dieselbe Mod doppelt.
- **Steam-Abzeichen** jetzt auch in der Spielansicht (Stufe x/5, Folie, Datum).

### Minecraft (neue Seite)

- Erkennt **offiziellen Launcher (auch Store), Prism, PolyMC, MultiMC, CurseForge, Modrinth App, ATLauncher,
  GDLauncher, LabyMod, NoRisk, Lunar, Feather, TLauncher** – plus eigene Ordner.
- Profile mit Minecraft-Version, Loader (Fabric, Forge, NeoForge, Quilt) und Mod-Liste (aus den Mod-Dateien gelesen).
- **Profil starten** (Prism, PolyMC, MultiMC, ATLauncher direkt; sonst öffnet sich der Launcher).
- **Mods pro Profil** einzeln oder mehrere auf einmal an/aus (wie Prism/Modrinth: `.jar.disabled`), hinzufügen
  (Jar, ZIP/7z/RAR), entfernen (wiederherstellbar). Warnung bei Mods für einen anderen Loader und bei Profilen,
  die sich einen Mods-Ordner teilen. Fremde Launcher-Daten werden nur gelesen.

### Handy (GAMEVAULT Remote)

- **Spiele schließen** (erst höflich, Erzwingen nur nach Rückfrage), **PC sperren**, ganze Bibliothek mit Installationsstatus.
- **Dateien** zwischen Handy und PC: senden, aus „Freigaben“ laden, vom PC aus ans Handy schicken – fortsetzbar nach
  Abbrüchen (auch nach Neustart), mit SHA-256-Prüfung.
- **PC-Module:** Statistik, Erfolge, Spielstände sichern, Automatisierungen ausführen (ohne „Befehl ausführen“),
  Guardian-Prüfung, ausgewählte Einstellungen.
- **PC-Bildschirm aufs Handy:** live, Qualität Mobil/Mittel/Hoch, Pause, Monitorwechsel, mit Mauszeiger. Die
  Bildrate passt sich der Verbindung an. Am PC zeigt ein Banner mit „Beenden“, wer gerade zusieht.
- **Handy mit der PC-Maus steuern**, während es seinen Bildschirm teilt: Klicken, Halten, Wischen, Scrollen, Zoomen,
  Zurück/Home/Übersicht/Benachrichtigungen und Text. Jede Sitzung erlaubt der Handy-Besitzer, Rahmen und
  „Beenden“-Knopf bleiben sichtbar.
- **Unterwegs über mobile Daten** mit Tailscale: GAMEVAULT erkennt die Adresse selbst, das Handy merkt sie sich.
- **PC neu eingerichtet?** Statt endlos zu versuchen sagt die App jetzt, dass neu gekoppelt werden muss
  (Name und Rechte bleiben dank 0.8.2 erhalten).
- **Neue Rechte** pro Gerät: Spiele schließen, Dateien, Module & Einstellungen, PC-Bildschirm.

## 0.8.2 – Samsung-Fixes: QR-Scanner und Handy bleibt gekoppelt (2026-12-13)

### QR-Kopplung (Kamera)

- **Neuer QR-Scanner** mit eigenem Kamera-Bildschirm (Camera2) statt der alten Scanner-Bibliothek, die auf neueren
  Samsung-Handys nur ein schwarzes Bild zeigte
  - erkennt auch kleine, gedrehte, verrauschte und invertierte QR-Codes
  - Taschenlampe, Autofokus
  - klare Meldung, wenn die Kamera belegt, gesperrt oder gestört ist, mit „Neu versuchen“
- **Kamera-Berechtigung richtig behandelt:** nach „Ablehnen“ gibt es „Kamera erlauben“ bzw. „App-Einstellungen öffnen“
  statt eines stummen Abbruchs
- „Ohne Kamera verbinden“ direkt im Scanner

### Handy wird nach Updates nicht mehr vergessen

- **Fester Signierschlüssel** für die APK: Updates installieren sich über die alte App, die Kopplung bleibt.
  Neues Skript `android\create-signing-key.ps1` legt den Schlüssel an und trägt die GitHub-Secrets ein.
  Ohne Schlüssel baut GitHub keine APK mehr (statt einer, die beim Update die Kopplung löscht)
- **Der PC erkennt dasselbe Handy wieder** (feste, gehashte Geräte-Kennung): Neu koppeln übernimmt Name, Rechte
  und Einstellungen, statt ein doppeltes Gerät anzulegen. Das Bestätigungsfenster sagt „bereits gekoppelt als …“
- Die gespeicherte Kopplung wird sofort geschrieben, im Speicher gehalten und bei einem Lesefehler nicht mehr
  stillschweigend verworfen – die App sagt, was los ist

## 0.8.1 – Ton beim Bildschirm teilen, neue Handy-App-Oberfläche, mehr Handy-Einstellungen (2026-12-13)

### Handy-App (GAMEVAULT Remote)

- **Neues Design** im GAMEVAULT-Gaming-Look statt Kontrollpanel:
  - schwebende Navigation mit Icons
  - Startseite mit großer PC-Karte und Live-Ringen für CPU, GPU und RAM
  - Schnellaktionen: Bildschirm, Zwischenablage, Downloads, Ein/Aus
  - „Läuft gerade“ mit Spiel-Cover
  - **Spiele als Cover-Raster** mit Suche und Filtern (Alle, Favoriten, Zuletzt gespielt), Detailansicht mit „Auf dem PC spielen“
  - neue Bildschirm-Seite mit großem Start-Knopf
  - neue Koppel-Seite
- **Ton beim Bildschirm teilen** (Android 10+): Ton von Spielen und Videos wird mitgeschickt (Opus, sonst AAC). Abschaltbar in der App und am PC pro Gerät
- **Flüssigere Übertragung**:
  - Die Datenrate passt sich laufend an das WLAN an, statt zu ruckeln. Bilder werden nur noch bei echtem Stau übersprungen
  - Höchste Encoder-Priorität, feste Bildrate
  - Der PC zeigt immer nur das neueste Bild pro Bildschirm-Aktualisierung
- **Neu vom PC aus:** Handy klingeln lassen („Handy finden“), Text oder Link aufs Handy schicken (landet in der Zwischenablage; Links öffnen sich per Tipp), Verbindung trennen
- Die App meldet Akkustand, Ladezustand, Android- und App-Version an den PC

### Am PC

- **Geräte-Einstellungen pro Handy** (Remote → Gerät → Einstellungen):
  - PC-Benachrichtigungen an/aus
  - Ton beim Bildschirm teilen an/aus
  - maximale Bildqualität (1080p/720p/480p) und maximale Bilder pro Sekunde (der PC senkt die Werte des Handys)
  - Akku, Android- und App-Version, Zeitpunkt der Kopplung
  - Knöpfe: Klingeln lassen, Text/Link senden, Trennen, Umbenennen, Entfernen
- **Bildschirm-Seite:** Ton mit Lautstärkeregler und Stummschalten (wird gemerkt)
- Neue Einstellung: **Bildschirm-Seite automatisch öffnen** (abschaltbar)

### Fehler behoben

- **Kopplung:** Der QR-Code wurde bei jeder Änderung auf der Remote-Seite neu erzeugt (z. B. wenn sich ein Handy verband). Der alte Code war dann ungültig, und das Koppeln schlug mit „falscher Code“ fehl
- **Downloads unter Windows:** Neue Downloads scheiterten mit „Zugriff verweigert“, weil die Teildatei im Anhänge-Modus geleert wurde
- **Android-Build:** Den GitHub-Ablauf repariert (veralteter Baustein für das Android-SDK); die APK hängt jetzt nach jedem Release automatisch am Release
- **Remote:** Ein Gerät, das am PC entfernt wird, erfährt das jetzt sofort. Umbenennen eines unbekannten Geräts meldet einen Fehler. „Ansehen“ bleibt immer erhalten
- **Handy-App:**
  - Spiel-Cover wurden bei Updates der Liste nicht mehr angezeigt
  - Beenden des Bildschirm-Teilens blockierte kurz die Oberfläche
  - die App versuchte nach einem Trennen durch den PC endlos, sich neu zu verbinden

### Bericht

- **Datenbank (Version 10):** `remote_devices.settings`, `remote_devices.info`
- **Neue Dateien:** `migrations/0010_remote_device_settings.sql`, Android: `Ringer.kt`, `ui/Icons.kt`, `ui/Sheets.kt`
- **Geändert:**
  - PC: `remote.rs` (core), `remote/{mod,server,mirror}.rs`, `settings.rs`, `ipc_tests.rs`, `RemotePage.tsx`, `MirrorPage.tsx`, `mirrorDecoder.ts`, `RemoteHost.tsx`, `SettingsPage.tsx`, i18n
  - Android: alle Bildschirme, `App.kt`, `MirrorService.kt`, `Notifier.kt`, `Store.kt`, Manifest (Ton aufnehmen, Vibration)
- **Tests:**
  - Rust 151 + 13, darunter neu: Geräte-Einstellungen und -Infos, Datum ohne Zusatz-Crate, Größenbegrenzung fürs Bildschirm-Teilen, IPC
  - Oberfläche 26
  - Netzwerktest der App gegen den echten Server: 19/19
  - Kotlin-Code gegen Android 35 typgeprüft
  - alle Seiten der Desktop-App ohne Fehler im Browser durchgeklickt

## 0.8.0 – GAMEVAULT Remote, Download-Manager und Handy-App (Erweiterung Phase 3) (2026-12-13)

### Neu: Handy-App „GAMEVAULT Remote“ (Android)

- Eigene Android-App (Kotlin, ab Android 8). Sie liegt dem GitHub-Release als APK bei, Anleitung in `android/README.md`
- **Koppeln per QR-Code:** Am PC unter **Remote** einschalten → „Handy koppeln“ → in der App scannen → am PC
  **Erlauben**. Ohne Kamera: PC im WLAN suchen oder Adresse eintippen, Code eingeben und Zertifikat vergleichen.
  Der QR-Code öffnet die App auch aus der normalen Kamera-App
- **Übersicht:** CPU, GPU, RAM, VRAM, GPU-Temperatur (live alle 2 s), Laufwerke, Betriebszeit, laufende Spiele und
  Programme
- **Steuerung:** Spiele aus der Bibliothek starten (mit Cover), freigegebene Programme starten, PC herunterfahren
  bzw. neu starten (Bestätigung auf dem Handy, danach 30 s Countdown mit „Abbrechen“ am PC und auf dem Handy)
- **Downloads:** Downloads des PCs ansehen (live), Link hinzufügen, pausieren, fortsetzen, abbrechen, alle pausieren
- **Bildschirm teilen:** Handybildschirm live in GAMEVAULT am PC (Hardware-H.264, 480p/720p/1080p, 30/60 fps,
  3 Datenraten). Android fragt jedes Mal um Erlaubnis, eine Benachrichtigung zeigt die Übertragung immer an, Stopp
  jederzeit am Handy, in der Benachrichtigung oder am PC. Bei schwachem WLAN werden Bilder übersprungen statt
  Verzögerung aufzubauen
- **Zwischenablage:** Text vom Handy an den PC schicken und die Zwischenablage des PCs aufs Handy holen
- **Benachrichtigungen aufs Handy:** Download fertig/fehlgeschlagen, PC fährt herunter/startet neu, Spiel abgestürzt,
  kritische Temperatur, Verbindung verloren und weitere wichtige Meldungen – jede Art einzeln abschaltbar.
  Hintergrundverbindung (abschaltbar) hält die Verbindung, wenn die App geschlossen ist
- **Automatisch neu verbinden** mit wachsender Wartezeit. Neue IP-Adresse des PCs wird per Suche im WLAN gefunden.
  Wird das Handy am PC entfernt, zeigt die App „Nicht mehr gekoppelt“ und versucht es nicht endlos weiter
- Dunkles GAMEVAULT-Design, Deutsch und Englisch je nach Handysprache

### Neu am PC

- **Remote-Seite** (Seitenleiste → PC): Ein/Aus (Standard: aus), QR-Kopplung mit 2-Minuten-Code, Bestätigungsfenster
  für neue Geräte, Geräteliste mit Status (verbunden/zuletzt gesehen), **Rechte pro Gerät** (Ansehen · Spiele &
  Programme starten · Downloads · Herunterfahren/Neustart · Zwischenablage · Bildschirm teilen), Umbenennen,
  Entfernen, Liste der Programme, die das Handy starten darf, Test-Benachrichtigung
- **Bildschirm-Seite:** zeigt das geteilte Handybild (Hardware-Dekodierung im WebView), Auflösung, Bilder/s,
  Datenrate, Dauer, Vollbild und Beenden. Öffnet sich von selbst, wenn ein Handy zu teilen beginnt
- **Download-Manager** (Seitenleiste → PC → Downloads): Warteschlange, bis zu 5 gleichzeitig, Pause/Fortsetzen über
  HTTP-Range (sonst Neustart), Tempolimit, 2 automatische Wiederholungen bei Netzfehlern, Zielordner wählbar
  (Standard: `Downloads\GAMEVAULT`), unfertige Dateien als `.gvpart`. Dateien werden nie ausgeführt
- **Gesundheit:** Warnung bei kritischer GPU-Temperatur (Grenze einstellbar, höchstens alle 30 Min.) und bei
  Spielabstürzen (Windows-Fehlerberichterstattung während ein Spiel lief)
- **Automatisierung:** neue Auslöser „Download fertig/fehlgeschlagen“, Bedingungen „(kein) Download läuft“,
  Aktionen „Alle Downloads pausieren/fortsetzen“
- **Einstellungen:** Downloads (Ordner, gleichzeitig, Tempolimit), Remote (Ein/Aus, Port), Temperatur-Warnung,
  neue Benachrichtigungsarten

### Sicherheit

- Verbindung nur im lokalen Netz über **TLS 1.2/1.3** mit eigenem Zertifikat des PCs. Das Handy vertraut nur genau
  diesem Zertifikat (SHA-256 aus dem QR-Code). Ein falsches Zertifikat → keine Verbindung
- Kopplungscode zufällig, 2 Minuten gültig, nur für ein Gerät, höchstens 5 Versuche; jede Kopplung muss am PC
  bestätigt werden. Neue Geräte dürfen zuerst nur **ansehen**
- Der PC speichert vom Geräte-Geheimnis nur den SHA-256-Hash. Das Handy verschlüsselt es mit einem Schlüssel aus
  dem Android-Keystore
- Jede Anfrage prüft das Recht des Geräts. Programme nur aus der am PC gepflegten Liste. Rechte-Änderungen und
  Entfernen wirken sofort, auch auf laufende Verbindungen. Nicht angemeldete Verbindungen werden nach 20 s getrennt

### Bericht Erweiterung Phase 3

- **Neue Dateien (PC):** `services/downloads.rs`, `services/remote.rs`, `migrations/0009_downloads_remote.sql`,
  `src-tauri/src/downloads_cmds.rs`, `src-tauri/src/remote/{mod,server,tls,mirror}.rs`,
  `src-tauri/examples/remote_test_server.rs` (nur für Tests), `DownloadsPage.tsx`, `RemotePage.tsx`, `MirrorPage.tsx`,
  `components/layout/RemoteHost.tsx`, `lib/mirrorDecoder.ts`, `__tests__/mirror.test.ts`
- **Neue Dateien (Android, `android/`):** Gradle-Projekt, `App.kt`, `MainActivity.kt`, `Store.kt`, `Notifier.kt`,
  `RemoteService.kt`, `MirrorService.kt`, `Strings.kt`, `net/{Json,WebSocket,RemoteClient}.kt`,
  `ui/{Ui,Screen,PairScreen,DashboardScreen,ControlScreen,DownloadsScreen,MirrorScreen,MoreScreen}.kt`,
  `jvm-test/` (Netzwerktest), `README.md`
- **Geändert:** `automation.rs` + `automation_engine.rs` (Download-Auslöser/-Aktionen), `settings.rs`,
  `hardware.rs`, `pc_cmds.rs` (Temperatur/Absturz), `background.rs`, `shell.rs` (Meldungen auch ans Handy), `lib.rs`,
  `ipc_tests.rs`, `AutomationPage.tsx`, `SettingsPage.tsx`, `Sidebar.tsx`, `App.tsx`, `api.ts`, `types/api.ts`,
  `stores/settings.ts`, `mockBackend.ts`, `i18n/de.ts`, `i18n/en.ts`, `.github/workflows/android.yml` (neu: baut die APK nach jedem Release)
- **Abhängigkeiten (PC):** tokio, tokio-rustls/rustls (ring), tokio-tungstenite, futures-util, rcgen, sha2, base64,
  if-addrs, qrcode, arboard; im Kern getrandom und base64. **Android:** nur zxing-android-embedded (QR-Scanner),
  sonst nur Android selbst (eigener schlanker WebSocket-Client mit Zertifikat-Pinning)
- **Datenbank (Version 9):** `downloads`, `remote_devices`, `remote_programs`
- **Tests:** Rust 150 + 12 (neu u. a.: Download mit echtem lokalen HTTP-Server inkl. Fortsetzen, Dateinamen,
  Wiederherstellen nach Absturz; Geräte-Token nur als Hash, Rechte, Kopplungscode; **Server-Integrationstest mit
  simuliertem Handy**: falsches Zertifikat, falscher Code, Kopplung mit Bestätigung, Anmeldung, Rechteprüfung,
  Abos, Videoframes, Rechte-Push, Trennen beim Entfernen; IPC-Vertragstest Remote/Downloads); Oberfläche 26
  (neu: H.264-Codec-Erkennung). **Android:** gesamter Kotlin-Code gegen die Android-35-API typgeprüft;
  Netzwerkschicht der App lief auf der JVM gegen den echten Remote-Server – 19 Prüfungen bestanden (Kopplung,
  Pinning, Suche im WLAN, Anfragen, Ereignisse, 20 Videoframes à 300 KB, „nicht mehr gekoppelt“)
- **Einschränkungen:** siehe `KNOWN_LIMITATIONS.md` (Remote & Downloads)
- **Offen:** APK-Build über GitHub Actions beim nächsten Release; Test auf Windows + Handy *(Malik)*

## 0.7.0 – Guardian, Automatisierung und neue Einstellungen (Erweiterung Phase 2) (2026-12-09)

### Neu: Bereich „Werkzeuge“ in der Seitenleiste

- **Guardian:** Spiele und Programme (z. B. Discord, OBS) schützen. Guardian speichert pro Datei nur Pfad, Größe,
  Datum und SHA-256 – keine Kopien. Erkennt neue, fehlende und veränderte Dateien und unterscheidet:
  *In Ordnung* · *Update erkannt* (viele Änderungen inkl. Programmdateien) · *Geändert* (nur Daten/Einstellungen) ·
  *Auffällig* (einzelne .exe/.dll fehlen oder sind verändert) · *Ordner fehlt*. Logs, Caches und Absturzberichte
  werden ignoriert
  - **Schnellprüfung** (alle, nur Größe/Datum; Prüfsummen nur für geänderte Dateien), **Gründliche Prüfung**
    (eine Anwendung, jede Datei neu), **Vollprüfung** (alle, jede Datei neu) – im Hintergrund, abbrechbar, mit Fortschritt
  - Änderungen ansehen und **als normal übernehmen**; Version aus der Programmdatei
  - **Snapshots** mit Vergleich („was hat sich seitdem geändert?“), optional mit Sicherung der Einstellungsdateien
    (bis 5 MB je Datei, 200 MB je Snapshot) – einzelne Dateien wiederherstellbar, die aktuelle Datei kommt in den Papierkorb
  - **Reparatur nur über offizielle Wege:** Steam „Dateien überprüfen“ (`steam://validate`), Epic Launcher öffnen.
    Keine Downloads aus dem Internet. Jede Reparatur/Wiederherstellung erst nach Bestätigung
  - Automatische Schnellprüfung täglich/wöchentlich (Standard: wöchentlich, nie während ein Spiel läuft),
    Windows-Benachrichtigung bei Auffälligkeiten
- **Automatisierung:** Regeln WENN → UND → DANN mit visuellem Editor, 6 Vorlagen, Testen (Bedingungen prüfen,
  Aktionen nur nach Bestätigung), Duplizieren, Ein/Aus, Löschen und vollständigem Verlauf (auch übersprungene Läufe)
  - Auslöser: Spiel startet/endet, GAMEVAULT startet, Windows startet, Programm startet/schließt, Speicher knapp, Uhrzeit (mit Wochentagen)
  - Bedingungen: CPU/GPU über/unter, freier Speicher, Programm läuft/läuft nicht, (kein) Spiel läuft, Uhrzeit zwischen
  - Aktionen: Benachrichtigung, Programm starten, Spiel starten, Programm schließen, Energieplan wechseln
    (= Hardwareprofil), Guardian-Prüfung, Ordner öffnen, eigener Befehl
  - **Sicherheit:** nur `.exe`-Programme, direkt gestartet (keine Shell, keine Skripte). „Programm schließen“ fragt
    das Programm höflich (wie X), statt es abzuschießen. Kritische Aktionen (schließen, eigener Befehl) brauchen eine
    ausdrückliche Bestätigung beim Speichern und melden sich bei jeder Ausführung per Windows-Benachrichtigung.
    Hauptschalter zum Pausieren aller Regeln. 10 Sekunden Sperre pro Regel gegen Schleifen

### Einstellungen neu gestaltet

- Kategorien links (Allgemein, Darstellung, Bibliothek, Spielen, Plattformen & Konten, Benachrichtigungen,
  Datensicherung, PC & Werkzeuge, Updates, Daten & Datenschutz) und eine **Suche über alle Einstellungen**
- Neu: **Beim Öffnen anzeigen** (Startseite/Bibliothek/zuletzt), **Größe der Oberfläche** (80–150 %),
  **GAMEVAULT beim Spielstart minimieren**, **Nicht stören während des Spielens**, **Pausen-Erinnerung**
  (nach 1–4 Std. am Stück), Spielstand-Sicherung nach dem Spielen, Guardian-Automatik, Hauptschalter für
  Automatisierungen, **Alle Einstellungen zurücksetzen** (Bibliothek, Spielzeit, Regeln und Steam-Schlüssel bleiben)

### Korrekturen

- **Epic-Bilder:** Die Zuordnung lief über eine Annahme, die beim echten Epic-Katalog nicht stimmt (Hauptspiele
  verweisen dort auf sich selbst und galten als Add-on → 0 von 7 zugeordnet). Jetzt wird zuerst über die
  Katalog-ID aus der Installation zugeordnet, dann über den App-Namen und den Titel. „Epic-Bilder prüfen“ zeigt
  zusätzlich ähnliche Katalogeinträge
- **Erfolge:** Neuer „Abgleich mit Steam“ auf der Erfolge-Seite: zeigt, welche Steam-Spiele mit Erfolgen nicht in
  der Bibliothek sind, und fügt sie mit einem Klick hinzu (danach werden ihre Erfolge geladen). Steam-Spiele
  werden jetzt auch abgefragt, wenn Steam sie als „ungeprüft“ führt
- Eingabefelder mit fester Breite werden nicht mehr auf volle Breite gezogen

### Bericht Erweiterung Phase 2

- **Neue Dateien:** `services/guardian.rs`, `services/automation.rs`, `migrations/0008_guardian_automation.sql`,
  `src-tauri/src/guardian_cmds.rs`, `src-tauri/src/automation_engine.rs`, `GuardianPage.tsx`, `AutomationPage.tsx`
- **Geändert:** `settings.rs`, `steam.rs`/`steam_web.rs`/`achievements.rs` (Abgleich), `epic_catalog.rs`/`dlc.rs`
  (Zuordnung), `background.rs` (Spielstart/-ende an die Automatisierung), `pc_cmds.rs` (Speicher-Auslöser,
  Pausen-Erinnerung, Guardian-Automatik), `shell.rs` (Nicht stören, neue Benachrichtigungen), `state.rs`, `lib.rs`,
  `SettingsPage.tsx` (neu aufgebaut), `AchievementsPage.tsx`, `Sidebar.tsx`, `App.tsx`, `gameActions.ts`, `Form.tsx`,
  `api.ts`, `types/api.ts`, `stores/settings.ts`, `mockBackend.ts`, `i18n/de.ts`, `i18n/en.ts`
- **Abhängigkeiten:** keine neuen Crates; `windows-sys` zusätzlich mit `Win32_Storage_FileSystem` (Dateiversion)
- **Datenbank (Version 8):** `guardian_apps`, `guardian_files`, `guardian_pending`, `guardian_events`,
  `guardian_snapshots`, `guardian_snapshot_files`, `automation_rules`, `automation_runs`
- **Tests:** Rust 142 + IPC 10 (neu u. a.: Bestandsaufnahme ignoriert Logs, Schnellprüfung ohne unnötige
  Prüfsummen, fehlende/veränderte Programmdateien → auffällig, Update-Erkennung, Übernehmen, Snapshots mit
  Vergleich und Wiederherstellung, Pfad-Tricks abgewiesen; Regeln parsen/validieren, kritische Aktionen nur mit
  Bestätigung, Auslöser/Bedingungen inkl. Mitternacht, Verlauf; Energiepläne deutsch/englisch; Steam-Abgleich;
  Epic-Zuordnung über Katalog-ID); Oberfläche 23 Tests. Zusätzlich in der echten App geprüft: Migration 8,
  automatische Guardian-Prüfung erkennt eine veränderte .exe und eine gelöschte .ini als „Auffällig“, Regel
  „GAMEVAULT startet“ läuft, Zeit-Regel wird bei nicht erfüllter Bedingung als „übersprungen“ protokolliert
- **Einschränkungen:** Auslöser/Aktionen für Downloads kommen mit Phase 3 (Download-Manager). Epic hat keinen
  öffentlichen Link für „Überprüfen“ – GAMEVAULT öffnet den Launcher und sagt, wo der Knopf ist. „Windows startet“
  funktioniert nur, wenn GAMEVAULT mit Windows startet
- **Offen:** Test auf Windows *(Malik)*; Phase 3 (Zwischenablage + Download-Manager)

## 0.6.0 – Hardware-Center und Speicher-Manager (Erweiterung Phase 1) (2026-12-09)

### Neu: Bereich „PC“ in der Seitenleiste

- **Hardware:** Live-Werte für Prozessor (Auslastung, Takt, Kerne/Threads, Auslastung pro Kern), Arbeitsspeicher und
  Grafikkarte (NVIDIA: Auslastung, Grafikspeicher, Takt, Lüfter, Leistung, Temperatur über den Treiber; andere
  Karten: Name und Grafikspeicher). Systemkarte mit Windows-Version, PC-Name, Laufzeit. Karten ein-/ausblendbar,
  Aktualisierung 1–10 s. Gemessen wird nur, solange die Seite offen ist
- **Verlauf (optional, standardmäßig aus):** speichert die Werte alle 10–120 s, Aufbewahrung 3–90 Tage, Ansicht
  30 Min. / 1 Std. / 24 Std. / 7 Tage als Diagramm oder Tabelle, dazu **Hardware pro Spielsitzung** (CPU/GPU
  Durchschnitt und Maximum, RAM, GPU-Temperatur)
- **Speicher:** alle Laufwerke mit belegt/frei, SSD/HDD und Wechseldatenträger. **Ordner-Analyse** im Hintergrund,
  jederzeit abbrechbar, mit Fortschritt: Aufteilung nach Art (Spiele, Programme, Videos, Bilder, Dokumente,
  Downloads, temporäre Dateien, Sonstiges), größte Unterordner, Ordner und Dateien – jeweils im Explorer öffnen
- **Spiele-Speicher:** Größe jedes installierten Spiels pro Laufwerk, „Alle messen“ oder einzeln
- **Aufräumen:** temporäre Dateien (älter als 24 Std.) und GAMEVAULTs eigene Vorschaubilder. Vorher siehst du jede
  Datei und den Platz, den du gewinnst; nur was du bestätigst, wandert **in den Papierkorb** (nichts wird endgültig
  gelöscht). Andere Ordner kann die Funktion gar nicht anfassen
- **Speicher-Warnungen:** Windows-Benachrichtigung, wenn ein Laufwerk unter deine Grenze fällt (GB oder %) oder an
  einem Tag mehr als 20 GB bzw. 10 % verliert – höchstens einmal pro Tag und Laufwerk

### Korrekturen

- **Roblox** zeigt kein Bild eines Erlebnisses mehr (ein übernommenes Bild wird beim Update entfernt)
- **„Weiterspielen“** lässt sich jetzt mit Pfeil-Schaltflächen scrollen (auch die anderen Reihen der Startseite)
- **Epic-Bilder:** Der Katalog-Cache wird zusätzlich unter `%LOCALAPPDATA%` gesucht. Neu unter Einstellungen →
  „Epic-Bilder prüfen“: zeigt, ob der Cache gefunden wurde und welche Epic-Spiele darin fehlen

### Bericht Erweiterung Phase 1

- **Geänderte/neue Dateien:** `services/hardware.rs`, `services/storage.rs` (neu), `src-tauri/src/pc_cmds.rs` (neu),
  `migrations/0007_hardware_storage.sql` (neu), `settings.rs`, `state.rs`, `shell.rs`, `lib.rs`, `ipc_tests.rs`;
  Oberfläche: `HardwarePage.tsx`, `StoragePage.tsx` (neu), `Sidebar.tsx`, `App.tsx`, `api.ts`, `mockBackend.ts`,
  `types/api.ts`, `stores/settings.ts`, `i18n/de.ts`, `i18n/en.ts`, `__tests__/pc.test.ts` (neu)
- **Neue Abhängigkeiten:** `nvml-wrapper` 0.11 (NVIDIA-Werte, lädt `nvml.dll` des Treibers nur wenn vorhanden),
  `trash` 5 (Papierkorb); bei `sysinfo` zusätzlich die Teile „disk“ und „component“
- **Datenbank (Version 7):** Tabellen `hw_samples` (Verlauf), `drive_history` (freier Platz pro Tag, 90 Tage),
  `game_sizes` (gemessene Spielgrößen)
- **Neue Einstellungen:** `hwWidgets`, `hwIntervalSec`, `hwHistory`, `hwHistoryIntervalSec`, `hwRetentionDays`,
  `storageAlerts`, `storageMinFreeGb`, `storageMinFreePct` – alle geprüft
- **Tests:** Rust 132 + 8 IPC-Vertragstests (neu u. a.: echte Messwerte ohne erfundene Werte, Sensorwahl,
  Verlauf/Sitzungen, Ordner-Analyse mit Größen/Arten/Abbruch, Aufräumen nur in erlaubten Ordnern inkl.
  `..`-Tricks, Warnungen), Oberfläche 23 Tests; zusätzlich die echte App unter Linux gestartet (Werte, Verlauf und
  Laufwerks-Tagesstand werden geschrieben)
- **Einschränkungen:** CPU-Temperatur unter Windows meist „nicht verfügbar“ (kein offizieller Weg ohne
  Kernel-Treiber); Live-Werte der Grafikkarte nur für NVIDIA; FPS noch nicht eingebaut (folgt als Phase 10b über
  die Windows-Ereignisaufzeichnung); SSD/HDD-Erkennung ohne NVMe-Unterscheidung
- **Offen:** Test auf Windows mit echter Hardware *(Malik)*; FPS (10b); danach Phase 11 (Guardian + Automatisierung)

## 0.5.2 – DLCs, Mods übersichtlicher, Roblox auf der Startseite, echte Spielzeit (2026-12-09)

- **Nur echtes Spielen zählt:** Ein Spiel gilt nur als „läuft“, solange es ein sichtbares Fenster hat. Programme, die
  im Hintergrund weiterlaufen (z. B. Roblox nach dem Schließen), beenden die Sitzung nach 2 Minuten – die Spielzeit
  endet beim letzten sichtbaren Moment
- **Battle.net** (und andere Launcher wie EA app, Ubisoft Connect) werden nicht mehr als Spiel erkannt; der bereits
  importierte Eintrag wird beim Update entfernt
- **Epic-Bilder:** Epic-Spiele bekommen ihre offiziellen Bilder (Hochformat-Cover, breites Titelbild, Logo) aus dem
  Katalog-Cache des Epic Launchers, dazu Beschreibung und Entwickler
- **Roblox:** Der Roblox-Eintrag wird automatisch angelegt, sobald es Erlebnisse gibt, und zeigt die Bilder des
  meistgespielten Erlebnisses. Startseite: eigener Bereich „Roblox“ mit Roblox und den 5 zuletzt gespielten
  Erlebnissen – die übrigen liegen unter Roblox. In der Bibliothek und den anderen Startseiten-Reihen erscheinen
  Erlebnisse nicht einzeln. Bilder für Erlebnisse, die über Unterorte erkannt wurden, werden jetzt gefunden
- **DLCs:** Neuer Tab „DLCs“ bei Steam- und Epic-Spielen – welche es gibt und welche du hast (Steam: installiert,
  Epic: gekauft), mit Link in den Steam-Store
- **Erfolge:** „Alle synchronisieren“ lädt jetzt wirklich alle Spiele neu (auch heute schon geprüfte); nach jeder
  Steam-Sitzung werden die Erfolge dieses Spiels sofort aktualisiert
- **Mods übersichtlicher:** Spieleliste links, Spiel mit Titelbild rechts, Filter An/Aus, Ordner und Fundorte
  eingeklappt. **Teile einer Mod werden zusammengefasst** (z. B. ArchiveXL in `red4ext\plugins`, `r6\scripts` und
  `archive\pc\mod`) – ein Schalter schaltet alle Teile; einzelne Teile bleiben aufklappbar
- **Mod-Erkennung erweitert:** Cyberpunk `bin\x64\plugins`, Loader-DLLs in `bin\x64`, Input Loader, UE4SS-Varianten,
  Menyoo, ReShade-Presets und Konfigurationsdateien/-ordner von ASI-Mods. Bereits eingetragene Hauptordner
  übernehmen neu erkannte Mod-Dateien automatisch
- **Backups neu gestaltet:** Status auf einen Blick, Spiele als Karten mit „Jetzt sichern“ und Verlauf im Dialog,
  GAMEVAULT-Sicherungen als Zeitleiste

## 0.5.1 – Mod-Erkennung, Roblox gruppiert, Start-Korrektur (2026-12-09)

- **Start über Launcher-Links repariert:** Epic- und Roblox-Spiele öffneten nur den Explorer. GAMEVAULT gibt Links jetzt
  direkt an Windows weiter (wie ein Doppelklick auf den Link), statt sie über `explorer.exe` zu öffnen
- **Mod-Erkennung:** „Mods erkennen“ durchsucht die Ordner aller installierten Spiele nach bekannten Mod-Loadern und
  Mod-Ordnern – u. a. Lenny's Mod Loader (`lml`), Script Hook V/RDR2, ASI-Plugins, OpenIV, ReShade, ENB, BepInEx,
  MelonLoader, Cyberpunk (Archive-Mods, Cyber Engine Tweaks, redscript, TweakXL, RED4ext), SKSE/F4SE, UE4SS,
  Unreal-`~mods`, dazu Mod-Ordner von BG3, Sims 4, ETS2/ATS, Cities: Skylines. Mit einem Klick übernommen
- **Spieldateien sind geschützt:** Im Hauptordner eines Spiels gelten nur die gefundenen Mod-Dateien (z. B. `*.asi`,
  `dinput8.dll`, `ScriptHookV.dll`) als Mods – alles andere kann GAMEVAULT dort weder ausschalten noch entfernen
- **Roblox gruppiert:** Roblox selbst ist jetzt ein eigener Eintrag (startet die Roblox-App, zeigt die gesamte
  Roblox-Spielzeit). Die einzelnen Erlebnisse erscheinen auf seiner Seite statt einzeln in „Alle Spiele“; über den
  Plattformfilter „Roblox“ oder die Suche sind sie weiter direkt zu finden

## 0.5.0 – Phasen 7–9, Roblox, Hintergrundbetrieb, Bilder- und Erfolge-Korrekturen (2026-12-09)

### Korrekturen
- **Bilder:** Steam hat die Bildadressen neuerer Spiele geändert (mit Hash-Ordner) – deshalb blieben viele Spiele ohne Bild.
  GAMEVAULT nimmt jetzt zuerst die Bilder, die der Steam-Client schon auf dem PC hat (`appcache\librarycache`, alte und
  neue Ablage), dann die richtigen Adressen aus `appinfo.vdf`, dann die klassischen. Zuerst alle Bilder (schnell),
  danach die Store-Infos (langsam, wegen des Steam-Limits). Fehlgeschlagene Versuche von 0.4.0 werden sofort wiederholt
- **Bilder auch für Epic, Ubisoft, EA, GOG, Xbox, Battle.net und manuelle Spiele:** Suche im Steam-Store mit exakt
  gleichem Titel (nur bei eindeutigem Treffer, damit nie ein falsches Bild erscheint)
- **Erfolge:** Es werden jetzt alle Steam-Spiele synchronisiert (gespielte täglich, andere wöchentlich), nicht mehr nur
  40 kürzlich gespielte. Ein einzelnes Spiel ohne Statistiken bricht die Synchronisierung nicht mehr ab, Serverfehler
  überschreiben keine Erfolge mehr. Die Synchronisierung läuft parallel zur Bildersuche
- **Steam-Level & Abzeichen** auf der Erfolge-Seite (Level, XP, alle Abzeichen inkl. Glanz-Abzeichen)
- **Updater:** sucht jetzt alle 6 Stunden (auch im Hintergrund), meldet neue Versionen per Windows-Benachrichtigung
  und kann Updates auf Wunsch automatisch installieren (beim Start oder im Hintergrund, nie während eines Spiels)
- **App-Symbol:** eigene, vereinfachte Varianten für kleine Größen (16–48 px); der Installer lässt Windows die Symbole
  neu laden, damit Desktop-Verknüpfung und Taskleiste sofort das GAMEVAULT-Logo zeigen

### Roblox
- Gespielte Roblox-Spiele werden automatisch aus den Roblox-Protokollen erkannt (auch Bloxstrap/Fishstrap), mit
  Namen, Bildern und Beschreibung (öffentliche Roblox-Schnittstelle, kein Konto nötig)
- Spielzeit pro Roblox-Spiel aus den Protokollen (Beitritt bis Verlassen), Unterorte werden dem Spiel zugeordnet
- Weitere Roblox-Spiele per Link oder Place-ID hinzufügen; Start direkt ins Spiel über `roblox://`

### Phase 7 – Mods & Backups
- **Spielstände sichern:** Spielstand-Ordner pro Spiel (mit Vorschlägen anhand des Spielnamens und Steam-Cloud-Ordnern),
  ZIP-Sicherungen in `Dokumente\GAMEVAULT\Spielstände`, automatisch nach jedem Spielen, Wiederherstellen mit
  vorheriger Sicherung des aktuellen Stands – es wird nie etwas gelöscht
- **Mods:** Mod-Ordner pro Spiel, Mods an/aus (Verschieben in `.gamevault-disabled`), Dateien/Ordner/ZIPs hinzufügen,
  Notizen, Entfernen in `Dokumente\GAMEVAULT\Entfernte Mods` (wiederherstellbar). Änderungen nur bei geschlossenem Spiel
- Seiten **Mods** und **Backups** (Spielstände + GAMEVAULT-Daten) sind jetzt freigeschaltet

### Phase 8 – Anpassung
- **Hintergrundbetrieb:** Das X lässt GAMEVAULT im Infobereich weiterlaufen (Spielzeit wird weiter erfasst); Menü mit
  Öffnen, Bibliothek, Statistiken, Update-Suche und Beenden. Ein zweiter Start holt nur das vorhandene Fenster nach vorn
- **Mit Windows starten**, auf Wunsch versteckt
- **Globales Tastenkürzel** (Standard `Strg+Umschalt+G`) zum Öffnen/Verstecken, frei belegbar
- **Windows-Benachrichtigungen:** neue Erfolge, Zusammenfassung nach dem Spielen, neue Version, fehlgeschlagene Sicherung
- **Startseite anpassen:** Bereiche ein-/ausblenden und sortieren, neuer Bereich „Deine Woche“
- Kompakte Darstellung (Dichte) zusätzlich zu Theme und Akzentfarbe

### Phase 9 – Feinschliff
- Diagnose kopieren (Version und Einstellungen ohne Schlüssel, Pfade oder Spielnamen) für Fehlerberichte
- Neue Tests: Roblox-Protokolle, Bilderquellen, Spielstand-Sicherung/-Wiederherstellung, Mods, Einstellungen, IPC-Vertrag

## 0.4.0 – Phasen 4–6, komplette Steam-Bibliothek, Datensicherung (2026-12-08)

### Steam: alles übernehmen
- **Auch nicht installierte Spiele:** Steam-Konto wird aus `loginusers.vdf` erkannt; Spiele, die auf diesem PC
  gespielt wurden, kommen aus `localconfig.vdf`, ihre Namen aus Steams `appinfo.vdf` (Formate v27–v29, offline)
- **Optionaler Steam-API-Schlüssel:** komplette Bibliothek inkl. nie gestarteter Spiele, genaue Spielzeit über alle PCs,
  Erfolge. Gespeichert verschlüsselt in der Windows-Anmeldeinformationsverwaltung – nie in Datenbank, Backup oder Log
- **Steam-Spielzeit & „zuletzt gespielt“** werden übernommen und getrennt von GAMEVAULTs Sitzungen gespeichert;
  angezeigt wird pro Spiel der größere Wert (nichts zählt doppelt)
- **Bilder für alle Steam-Spiele:** fehlende Cover, Hintergründe und Logos werden von Valves CDN geladen und lokal
  gespeichert; ohne Hochformat-Cover wird das breite Store-Bild schön eingepasst
- **Beschreibung, Entwickler, Publisher, Genres, Erscheinungsjahr** aus dem Steam-Store – nur leere Felder werden gefüllt
- Online-Abfragen sind abschaltbar, laufen im Hintergrund, respektieren das Steam-Limit und werden nicht wiederholt
- Nicht installierte Steam-Spiele haben einen **Installieren**-Knopf (öffnet Steams Installationsdialog)

### Phase 4 – Weitere Plattformen
- Eigene Adapter (jeweils getestet): **Epic** (Launcher-Manifeste), **Ubisoft Connect** (Registry), **EA App**
  (`installerdata.xml`), **GOG** (Registry, direkter Start), **Xbox / Microsoft Store** (`XboxGames`, `MicrosoftGame.config`,
  Start über `shell:AppsFolder`), **Battle.net** (Produktcodes)
- Ein gemeinsamer Import für alle Launcher mit Status pro Plattform, Filtern (installiert/nicht installiert), Suche
- Geänderte Launcher-Formate werden als „nicht unterstützt“ gemeldet statt zu raten; Plattformen einzeln abschaltbar

### Phase 5 – Statistik-Center
- Zeiträume: Heute, 7/30/90 Tage, 12 Monate, Gesamt, eigener Zeitraum
- Kacheln: Spielzeit, Sitzungen, Ø/längste Sitzung, gespielte Spiele, aktive Tage, meistgespielt, zuletzt gespielt
- Diagramme: Spielzeit pro Tag/Woche/Monat (auch als Tabelle), Tageszeit, Plattformen, Genres, Top-Spiele
- Aktivitätskalender der letzten 12 Monate, Sitzungsverlauf aller Spiele, Spielzeit-Verlauf pro Spiel

### Phase 6 – Erfolge & Medien
- Steam-Erfolge mit Symbol, Beschreibung, Freischaltdatum und Seltenheit; Übersicht, zuletzt freigeschaltet,
  Fortschritt pro Spiel, Erfolge-Tab im Spiel. Andere Plattformen werden ehrlich als „nicht verfügbar“ angezeigt
- **Eigene Herausforderungen:** Spielzeit erreichen, Spiel abschließen (beides automatisch geprüft), eigenes Ziel
- **Galerie:** Steam-Screenshots (automatisch dem Spiel zugeordnet), eigene Ordner (z. B. Xbox Game Bar, NVIDIA),
  einzelne Dateien; Raster/Liste, Vorschaubilder, Vollbild-Ansicht, Suche, Datums-/Spiel-/Favoritenfilter,
  Beschreibung, Tags, Pfad kopieren, Original öffnen, im Ordner zeigen. Originale werden nie verschoben oder gelöscht

### Datensicherung, die eine Deinstallation übersteht
- Tägliche automatische Sicherung (Spiele, Spielzeit, Sammlungen, Notizen, Einstellungen, eigene Bilder) nach
  `Dokumente\GAMEVAULT\Backups` (Ort wählbar), manuelle Sicherungen jederzeit
- Nach einer Neuinstallation bietet der Einrichtungs-Assistent die Wiederherstellung an; auch der Fehlerbildschirm bei
  beschädigter Datenbank zeigt die Sicherungen
- Vor jeder Wiederherstellung wird der aktuelle Stand gesichert; Bildpfade werden danach automatisch repariert

### Behoben
- **Auto-Updater:** Das Update-Plugin war nicht registriert – die Update-Prüfung lief dadurch ins Leere.
  Ab 0.4.0 funktioniert sie; 0.4.0 selbst muss deshalb einmal von Hand installiert werden
- Datenbank-Schema v3 (Migration mit Sicherung vorher, bestehende Daten bleiben erhalten)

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
