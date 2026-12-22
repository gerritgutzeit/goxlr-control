<p align="center">
  <img src="docs/assets/header.png" alt="GoXLR Control Studio — Turn your GoXLR Mini into a powerful control surface for Windows." width="100%"/>
</p>

# GoXLR Control Studio

## Windows x64 ab Version 0.4.0

[Setup und portable Ausgabe](https://github.com/gerritgutzeit/goxlr-control/releases/latest) · [Einrichtung, Entwicklung und Tests](docs/STUDIO.md)

Der Rust-Controller spricht direkt mit der GoXLR Mini über den TC-Helicon-Treiber. Den WPF-Editor kannst du nach dem Einrichten schließen. **Vor dem Wechsel die GoXLR Utility einschließlich Daemon und die offizielle GoXLR-App beenden.** Die bisherigen Profile werden beim ersten Start in eine getrennte Ablage übernommen.

Beim Start prüft Studio den stabilen GitHub-Kanal. Ein verfügbares Update erscheint im Editor und wird nach Bestätigung installiert. Unter Einstellungen kannst du manuell nach Updates suchen.

## Bisherige Version mit GoXLR Utility

Inoffizielle Windows-Desktop-App, die eine **TC-Helicon GoXLR Mini** über die [GoXLR Utility](https://github.com/GoXLR-on-Linux/goxlr-utility) als programmierbare Control Surface nutzt — Fader, Buttons und Mute-Tasten für System-Audio, Apps und eigene Aktionen.

> Nicht affiliated mit TC-Helicon / Music Tribe oder dem GoXLR Utility Projekt.

## Was es tut

- Fader steuern Windows-Master- und Anwendungs-Lautstärke
- Buttons lösen Mute, Media-Keys, Shortcuts (z. B. Discord Mute/Deafen) aus
- LED-Feedback am Gerät (Status / Peak-Proxy, optional exklusiv)
- Profile lokal speichern; Auto-Update über Velopack (GitHub Releases)
- **Kein** Audio-Routing über die GoXLR erforderlich

## Voraussetzungen

1. Windows 10/11 x64
2. Offizielle GoXLR-Treiber (bereits vorhanden, wenn Official App je installiert war)
3. [GoXLR Utility 1.2.4+](https://github.com/GoXLR-on-Linux/goxlr-utility/releases) — **nicht** parallel zur Official App  
   Die App kann die Utility selbst installieren (winget → GitHub-Installer) und den Daemon automatisch starten. Die Utility-UI musst du nicht manuell öffnen.
4. .NET 8 (bei self-contained Build / Setup.exe nicht nötig)

## Installation (Release)

1. Neueste **Setup.exe** von [Releases](https://github.com/gerritgutzeit/goxlr-control/releases) laden (`GoXlrControlStudio-win-Setup.exe`)
2. Installieren — Updates erscheinen danach in der App als **Update**-Button

## Schnellstart (Entwicklung)

```powershell
dotnet build GoXlrControl.sln
dotnet test GoXlrControl.sln
dotnet run --project tools/GoXlrControl.DiagHost
dotnet run --project src/GoXlrControl.App
```

Simulation ohne Hardware: Settings → **Simulated Hardware** aktivieren und App neu starten. DiagHost fragt beim Start nach Simulation.

## Publish / Release

Ein stabiler Tag `vX.Y.Z` löst den Release-Workflow für den Rust-Controller und den .NET-10-Editor aus.

Lokal:

```powershell
.\packaging\build-studio.ps1 -Version 0.4.0
.\packaging\pack-studio.ps1 -Version 0.4.0
```

Details: [`docs/planning/release-process.md`](docs/planning/release-process.md).

Legacy ohne Updater: Inno Setup 6 mit `packaging/GoXlrControlStudio.iss`.

## Bekannte Einschränkungen

- GoXLR Utility und offizielle GoXLR App schließen sich gegenseitig aus.
- Fader liefern Channel-Volumen (0–255), keine Rohachsen.
- Discord Mute/Deafen = `IDiscordIntegration` FALLBACK (Shortcut); bestätigter State nur nach Discord-Approval (HYBRID/NATIVE).
- Lighting / OBS / Auto-Profile-Switch sind Post-MVP.

## Dokumentation

Siehe [`docs/`](docs/) — Architektur, Forschung, MVP, Tests (Deutsch).

## Lizenz

Siehe `LICENSE` (MIT).
