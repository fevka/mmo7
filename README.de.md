# MMO 7

[English](README.md) · [Türkçe](README.tr.md) · **Deutsch** · [Español](README.es.md) · [简体中文](README.zh.md) · [日本語](README.ja.md)

> ⚠️ **Nur für Mäuse, die nicht mehr funktionieren.** Dies ist für alle, deren MMO7 nicht mehr funktioniert (meist unter Windows 11). **Wenn die originale Mad-Catz-Software und ihr Treiber bei dir noch laufen, installiere dies nicht.** Es ersetzt den Treiber der Maus; die Nutzung erfolgt **auf eigene Gefahr** und ohne Gewährleistung.

Tastenbelegung, Treibereinrichtung und WoW-Addon für die Maus **Mad Catz M.M.O.7**. Die alte Mad-Catz-Software oder ihr Treiber wird nicht gebraucht; es läuft unter Windows 11 auch mit aktivierter Speicherintegrität.

![Hauptfenster: alle Maustasten auf der Zeichnung](docs/main.png)

![Einstellungen: Profile und automatisches Profil](docs/settings.png)

## Funktionen

- **Nutzt den Windows-eigenen WinUSB-Treiber.** Das Programm installiert ihn für die Maus (eine Administratorabfrage) und kann ihn wieder entfernen; dann ist die Maus wieder eine normale Maus.
- **Jede Taste ist belegbar**, in jedem der 3 Modi getrennt: Tastenkürzel, F13–F24, Mausrad hoch/runter und die rechte Seitentaste.
- **Makros:** Tasten mit Haltedauer, Mausklicks, Pausen in Sekunden und Text. Von der Tastatur aufnehmen oder Schritt für Schritt bauen; feste Anzahl, Wiederholen beim Halten oder Start/Stopp per Druck.
- **Präzisionszielen (Sniper):** Taste 13 halten verlangsamt den Zeiger; den Wert wählst du pro Profil.
- **Profile:** Wechsel über das Taskleistensymbol, das Einstellungsfenster, ein Tastenkürzel oder die rechte Seitentaste (kleines Auswahlfenster oder Durchschalten der Favoriten).
- **Automatisches Profil:** Kommt ein bestimmtes Programm in den Vordergrund, wechselt das Profil (auf Wunsch auch der Modus) von selbst.
- **Fertige Profile** für beliebte Spiele und Programme, darunter World of Warcraft, Final Fantasy XIV, Guild Wars 2, Diablo IV und Path of Exile 2.
- **DPI-Stufe pro Profil.** Die aktuelle Stufe wird direkt von der Maus gelesen.
- **6 Sprachen:** Englisch, Türkisch, Deutsch, Spanisch, vereinfachtes Chinesisch und Japanisch. Das Installationsprogramm nutzt dieselben Sprachen.

**Bekannte Einschränkung:** Den Zeiger bewegt das Programm, und Windows blockiert Programmeingaben auf dem Sperrbildschirm und bei Administratorabfragen. Nimm dort die Tastatur (oder eine andere Maus).

## Download

Lade `MMO7-Setup.exe` von der Seite [Releases](https://github.com/fevka/mmo7/releases) herunter, schließe die Maus an und starte die Datei. Das WoW-Addon liegt derselben Version als ZIP bei.

## Ordner

| Ordner | Inhalt |
|---|---|
| `mmo7-rs/` | Das Hauptprogramm (`mmo7.exe`): liest die Maus über WinUSB, wandelt Tasten in Tastenkürzel um, Einstellungsfenster und Taskleistensymbol. |
| `mmo7-setup/` | Das Installationsprogramm (`MMO7-Setup.exe`): installiert nach Program Files, Optionen für Desktopverknüpfung und Autostart, Deinstallation. |
| `addon/Cyborg-MMO7-Reborn/` | WoW-Addon: Zauber, Makros und Gegenstände werden Maustasten zugewiesen. |

## Erstellen

Zuerst das Programm, dann das Installationsprogramm (das Programm wird darin eingebettet):

```powershell
cd mmo7-rs; cargo build --release
cd ..\mmo7-setup; cargo build --release
```

Ergebnis: `mmo7-setup\target\release\MMO7-Setup.exe`

Tests:

```powershell
cd mmo7-rs; cargo test --release
cd ..\mmo7-setup; $env:MMO7_SETUP_TEST = "1"; cargo test --release --target-dir target-test
```

`MMO7_SETUP_TEST` sorgt dafür, dass die Test-EXE ohne Administratorrechte läuft.

## Addon

Den Ordner `addon/Cyborg-MMO7-Reborn` nach `World of Warcraft\_forever_\Interface\AddOns\` kopieren.

## Lizenz

Programm und Installer stehen unter der [GNU GPL v3](LICENSE) oder neuer, das Addon unter der [GNU GPL v2](addon/Cyborg-MMO7-Reborn/LICENSE) oder neuer.
