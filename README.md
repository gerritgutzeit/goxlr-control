[![GoXLR Control Studio](site/cover.png)](https://gerritgutzeit.github.io/goxlr-control/)

# GoXLR Control Studio

Mit deiner **GoXLR Mini** regelst du Musik, Sprachchat, Spiel und Windows-Lautstärke unabhängig voneinander. Die sechs Hardwaretasten lassen sich mit eigenen Hotkeys, Medienbefehlen und Profilwechseln belegen. Studio verbindet sich direkt über den TC-Helicon-Treiber. Die GoXLR Utility wird seit Version 0.4.0 nicht mehr benötigt.

**[Für Windows laden](https://github.com/gerritgutzeit/goxlr-control/releases/latest/download/GoXlrControlStudio-win-Setup.exe)** · [Portable ZIP](https://github.com/gerritgutzeit/goxlr-control/releases/latest/download/GoXlrControlStudio-win-Portable.zip) · [Interaktive Demo](https://gerritgutzeit.github.io/goxlr-control/#demo) · [Releases](https://github.com/gerritgutzeit/goxlr-control/releases)

## In Betrieb nehmen

Du brauchst Windows 10 oder 11 (x64), eine GoXLR Mini und den offiziellen TC-Helicon-Treiber.

1. Beende die offizielle GoXLR-App, die GoXLR Utility samt Daemon und gegebenenfalls die bisherige Studio-Version.
2. Schließe die Mini an. Installiere das Setup oder entpacke das ZIP und starte `GoXlrControlStudio.exe`. Beim USB-Verbindungsaufbau kann der Ton kurz aussetzen. Studio stellt die LEDs ein und lässt das Audio-Routing unverändert.
3. Wähle im Editor einen Fader und weise ihm eine App oder die Windows-Lautstärke zu. Bei **Soft Takeover** zeigt die LED, in welche Richtung du den Fader zum aktuellen Wert bewegen musst. Blau bedeutet nach oben, Orange nach unten.
4. Wähle eine Mute-Taste und klicke auf **Tastenkürzel anlernen**. Drücke die Tastenkombination und bestätige mit **Übernehmen**. Du kannst Drücken, langes Drücken und Loslassen getrennt belegen.

![Editor in der Simulation mit vier Lautstärkereglern und den Einstellungen für Fader D](site/editor.png)

Der Controller läuft nach dem Schließen des Editors im Hintergrund. Über das Symbol im Infobereich kommst du zurück. Die installierte Version prüft beim Start auf Updates und installiert sie nach Bestätigung. Eine manuelle Suche findest du unter **Einstellungen**.

## Profile und Simulation

Studio übernimmt beim ersten regulären Start bestehende Profile in `%APPDATA%\GoXlrControlStudio\v4\state.json`. Die bisherigen Dateien bleiben erhalten. Während einer Editorsitzung kannst du Profiländerungen mit Strg+Z zurücknehmen.

Zum Ausprobieren ohne Hardware starte in PowerShell im entpackten Ordner `.\GoXlrControlStudio.exe --simulate`. Die Simulation hat eine eigene Ablage, liest Windows-Audiositzungen und sendet weder Lautstärkeänderungen noch Hotkeys.

## Entwicklung

| Bereich | Einstieg |
| --- | --- |
| [Controller](controller/) | Rust, USB, Windows Core Audio, Tasten und LEDs |
| [Editor](editor/) | .NET 10 und WPF |
| [Website](site/) | Statisches HTML, CSS und JavaScript auf GitHub Pages |
| [Vorgängerversion](src/) | .NET 8 und GoXLR Utility, mit Referenztests |

Für den aktuellen Build benötigst du Rust für Windows MSVC, die Visual Studio C++ Build Tools, das Windows SDK, PowerShell 7 und das .NET 10 SDK. Die Referenztests benötigen zusätzlich .NET 8.

```powershell
cargo test --manifest-path controller/Cargo.toml --locked
dotnet test GoXlrControl.sln -c Release
./packaging/build-studio.ps1
./tools/test-controller.ps1
./tools/test-editor.ps1
```

[Architektur, Hardwaretests und Rückkehr zur vorherigen Version](docs/STUDIO.md) · [Stabile Releases mit Velopack](docs/planning/release-process.md)

Die [Website-CI](.github/workflows/pages.yml) prüft Layout und Interaktionen in Chrome. Änderungen an der Website auf `main` veröffentlichen nach erfolgreichem Test ausschließlich `site/`. Zum lokalen Test mit Node.js und Chrome im Ordner `tools/site-test` zuerst `npm ci` und dann `npm test` ausführen.

## Lizenz und Credits

Unabhängiges Projekt ohne Verbindung zu TC-Helicon oder Music Tribe. Der Controller nutzt die USB-Bibliothek aus [GoXLR Utility](https://github.com/GoXLR-on-Linux/goxlr-utility). Die App wird mit deren Lizenztext ausgeliefert.

[Projektlizenz (MIT)](LICENSE) · [Geist (SIL Open Font License)](site/geist-license.txt)
