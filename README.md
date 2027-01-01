# MMO 7

**English** · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [简体中文](README.zh.md) · [日本語](README.ja.md)

> ⚠️ **Only for mice that no longer work.** This is for people whose MMO7 stopped working (mostly on Windows 11). **If the original Mad Catz software and driver still work for you, do not install this.** It replaces the mouse's driver; you use it **at your own risk**, with no warranty.

Key manager, driver setup and WoW addon for the **Mad Catz M.M.O.7** mouse. No old Mad Catz software or driver is needed, and it works on Windows 11 with Memory Integrity turned on.

![Main window: every button of the mouse on the drawing](docs/main.png)

![Settings: profiles and auto profile](docs/settings.png)

## Features

- **Uses Windows' own WinUSB driver.** The program installs it for the mouse (one admin prompt) and can remove it again, so the mouse goes back to being a normal mouse.
- **Every button can be remapped**, separately in each of the 3 modes: keyboard shortcuts, F13–F24, wheel up/down, and the right side button.
- **Macros:** keys with hold times, mouse clicks, waits in seconds and text. Record from the keyboard or build step by step; play a set number of times, repeat while held, or press to start and stop.
- **Precision aim (sniper):** hold button 13 to slow the pointer, at a rate you choose per profile.
- **Profiles:** switch from the tray icon, from the settings window, with a hotkey, or with the right side button (a small picker window or cycling through favorites).
- **Auto profile:** the profile (and optionally the mode) changes by itself when a given program comes to the front.
- **Ready-made profiles** for popular games and programs, including World of Warcraft, Final Fantasy XIV, Guild Wars 2, Diablo IV and Path of Exile 2.
- **DPI level per profile.** The current level is read straight from the mouse.
- **6 languages:** English, Turkish, German, Spanish, Simplified Chinese and Japanese. The installer uses the same languages.

**Known limit:** the program moves the pointer, and Windows blocks program input on the lock screen and at administrator permission prompts. Use the keyboard (or another mouse) there.

## Download

Get `MMO7-Setup.exe` from the [Releases](https://github.com/fevka/mmo7/releases) page, plug in the mouse and run it. The WoW addon is attached to the same release as a zip.

## Folders

| Folder | Contents |
|---|---|
| `mmo7-rs/` | The main program (`mmo7.exe`): reads the mouse through WinUSB, turns buttons into keyboard shortcuts, settings window and tray icon. |
| `mmo7-setup/` | The installer (`MMO7-Setup.exe`): installs to Program Files, desktop shortcut and start-with-Windows options, uninstall. |
| `addon/Cyborg-MMO7-Reborn/` | WoW addon: spells, macros and items are assigned to mouse buttons. |

## Building

Build the program first, then the installer (the program is embedded in the installer):

```powershell
cd mmo7-rs; cargo build --release
cd ..\mmo7-setup; cargo build --release
```

Output: `mmo7-setup\target\release\MMO7-Setup.exe`

Tests:

```powershell
cd mmo7-rs; cargo test --release
cd ..\mmo7-setup; $env:MMO7_SETUP_TEST = "1"; cargo test --release --target-dir target-test
```

`MMO7_SETUP_TEST` lets the test exe run without asking for admin rights.

## Addon

Copy the `addon/Cyborg-MMO7-Reborn` folder into `World of Warcraft\_forever_\Interface\AddOns\`.

## License

The program and the installer are licensed under the [GNU GPL v3](LICENSE) or later. The addon is licensed under the [GNU GPL v2](addon/Cyborg-MMO7-Reborn/LICENSE) or later.
