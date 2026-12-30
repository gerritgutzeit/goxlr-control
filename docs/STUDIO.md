# GoXLR Control Studio für Windows x64

[Projektseite](https://gerritgutzeit.github.io/goxlr-control/) · [Downloads](https://github.com/gerritgutzeit/goxlr-control/releases/latest) · [Einrichtung](../README.md#in-betrieb-nehmen)

## Faderansicht

Die Griffe zeigen die Hardwarepositionen. Die farbigen Leisten und großen Prozentwerte zeigen die Windows-Lautstärke. Ein Strich kennzeichnet eine fehlende Lautstärkeangabe. Bei Soft Takeover zeigt der Pfeil die nötige Handbewegung an. Die Glättung betrifft ausschließlich die Darstellung.

Der sichtbare Editor fragt im Ruhezustand nach 60 ms und während der Bewegung nach 16 ms erneut ab. Die tatsächliche Rate hängt von der Antwortzeit des Controllers und der Windows-Zeitplanung ab. Im minimierten Zustand pausieren die Abfragen. [Entwurfsentscheidungen und Fachbegriffe](FADER-DESIGN.md)

Seit Version 0.4.0 besteht Studio aus dem Rust-Controller und einem Editor für .NET 10 mit WPF. Der Editor beendet sich vollständig beim Schließen. Mit dem Symbol im Infobereich lässt er sich erneut öffnen. Die bisherige Anwendung unter `src/` bleibt unabhängig baubar.

## Tastenkürzel anlernen

Ab Version 0.4.1 kannst du bei Mute 1–4, Bleep und Cough direkt **Tastenkürzel anlernen** wählen. Klicke dazu im Abschnitt **Drücken**, **Lang drücken** oder **Loslassen** auf den Aufnahmebutton. Drücke die Kombination und kontrolliere die Anzeige. Eine weitere Eingabe ersetzt die Vorschau. **Übernehmen** speichert die Belegung, Esc bricht ab. Windows kann Systemkürzel während der Aufnahme ausführen.

Die Aktion für langes Drücken kommt ab 500 ms beim Loslassen hinzu. Wenn du ausschließlich die lange Geste nutzen möchtest, wähle für **Drücken** und **Loslassen** jeweils **Keine Aktion**.

## Ausprobieren

1. Das portable ZIP in einen eigenen Ordner entpacken. Das Setup verwendet dieselbe Paket-ID wie die bisherige Version und kann eine vorhandene Installation ersetzen.
2. Zum Ausprobieren ohne Gerätezugriff `GoXlrControlStudio.exe --simulate` starten. Diese Simulation verwendet eine separate Ablage unter `%TEMP%\GoXlrControlStudio-simulation`. Sie liest die Liste der Windows-Audiositzungen, schreibt keine Lautstärken und löst keine Shortcuts aus.
3. Für den Gerätebetrieb die Simulation, die alte App, GoXLR Utility einschließlich Daemon und die offizielle GoXLR-App beenden. Genau eine Mini mit installiertem TC-Helicon-Treiber anschließen. `GoXlrControlStudio.exe` starten. Das Öffnen der USB-Schnittstelle beinhaltet einen Soft-Reset. Die App schreibt Beleuchtung, sobald die Verbindung steht. Sie konfiguriert weder Firmware noch Audio-Routing.
4. Links den Fader oder die Taste wählen. Rechts das Ziel und die Aktion setzen. Textfelder übernehmen Änderungen beim Fokuswechsel. Mit Strg+Z lassen sich Profiländerungen während derselben Editorsitzung zurücknehmen. Das gilt auch für eine abgeschlossene Bewegung des Farbreglers. Globale Einstellungen und das Löschen ganzer Profile haben keinen Undo-Verlauf.
5. Die LED am Fader leuchtet blau, wenn der Fader nach oben muss, und orange, wenn er nach unten muss. Stummschaltung und Pause haben Vorrang. Bei nicht erreichbaren Zielen bleibt die Lautstärke unverändert. Discord-Tasten spiegeln den lokal geschätzten Zustand. Unter Einstellungen ist ein manueller Abgleich möglich.

## Daten und Rückkehr

Beim ersten normalen Start liest der Controller vorhandene Einstellungen und Profile aus `%APPDATA%\GoXlrControlStudio`. Er speichert die neue Konfiguration in `v4\state.json`. Die bisherigen Dateien bleiben unangetastet. Änderungen an der alten Version nach der ersten Übernahme erscheinen nicht automatisch in Studio. Die Einzelprofile können als JSON exportiert werden.

Für die Rückkehr zu Version 0.3.x zuerst Studio über das Symbol im Infobereich beenden und die vorherige App mit der Utility starten. Die portable Ausgabe übernimmt die bestehende Installation nicht. Bei manueller Änderung des Windows-Autostarts auf den richtigen Programmpfad achten.

## Zuständigkeiten

- `controller/src/device.rs` kapselt die auf einen Git-Commit festgelegte USB-Bibliothek aus [GoXLR Utility](https://github.com/GoXLR-on-Linux/goxlr-utility). Der Daemon wird weder gebündelt noch gestartet. Die USB-Bibliothek läuft über den Windows-Treiber.
- `engine.rs` wertet Zustandsänderungen, Übernahme, lange Tastendrücke und Lichtprioritäten aus. `audio.rs` kapselt Windows Core Audio. `actions.rs` sendet Tastenkürzel, Medienbefehle und Programmstarts.
- `config.rs` verwaltet Migration und atomaren Dateiaustausch. `contracts/default.json` enthält die Vorgaben für die Ersteinrichtung. Der Editor nutzt die bisherigen C#-Datenmodelle.
- `ipc.rs` verwendet eine lokale Named Pipe pro Sitzung mit Zugriff für den Besitzer. Auf eine vier Byte lange vorzeichenlose Little-Endian-Länge folgt UTF-8-JSON. Nachrichten enthalten `version: 1` und `op`. `get` liest den Stand, `status` nur die Live-Daten, `save` erwartet `revision` und `config`. Ein veralteter Stand wird zurückgewiesen. `preview` setzt vorübergehend eine LED-Farbe. Nach zwei Sekunden ohne weitere Vorschau gilt wieder die normale Beleuchtung.
- Die Windows-Audiositzungen werden alle zwei Sekunden neu erfasst. Der USB-Eingang reagiert auf Ereignisse. Im Pegelmodus werden Werte alle 50 ms gelesen. Der Editor fragt den Zustand nur während seiner Laufzeit ab.

## Build und Tests

Voraussetzungen sind Rust für Windows MSVC, Visual Studio Build Tools mit der C++-Toolchain, Windows SDK, .NET 10 SDK und PowerShell 7. Für die Referenztests ist zusätzlich .NET 8 erforderlich.

```powershell
dotnet test GoXlrControl.sln -c Release
cargo fmt --manifest-path controller/Cargo.toml --check
cargo clippy --manifest-path controller/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path controller/Cargo.toml --locked
cargo test --manifest-path controller/Cargo.toml --release isolated_audio_roundtrip -- --ignored --nocapture
./packaging/build-studio.ps1 -Version 0.4.0-preview.5
./tools/test-controller.ps1
./tools/test-editor.ps1
./tools/measure-studio.ps1 -Warmup 300 -Seconds 600
dotnet tool install --tool-path artifacts/vpk vpk --version 1.2.158
./packaging/pack-studio.ps1 -Vpk ./artifacts/vpk/vpk.exe
./tools/test-portable.ps1
```

Der Audiotest verwendet eine eigene Windows-Audiositzung mit zufälliger GUID. Die Simulationsprüfungen benötigen eine freie Simulations-Pipe. Bei einem zweiten Paket im selben Ausgabeverzeichnis eine höhere Versionsnummer für Build und Pack wählen. Die Vorschau-CI erzeugt nur Testartefakte. Stabile Tags veröffentlichen Controller und Editor gemeinsam.

Für Gerätetests in einer Konsole `cargo run --manifest-path controller/Cargo.toml -- --monitor` nutzen. Nach dem Öffnen alle vier Fader bewegen und sechs Tasten betätigen. Der Monitor sendet keine Lautstärke- oder Lichtbefehle. `--probe-led` ändert die Beleuchtung für drei Sekunden und setzt anschließend Profilfarben. Die ursprüngliche Beleuchtung wird dabei nicht ausgelesen.

## Offene Hardware- und Langzeittests

Die Prüfung am angeschlossenen Mini belegt direkte Eingaben, das Testmuster und die Rückkehr zu Profilfarben. Die Eingangserfassung und der isolierte Windows-Audiotest sind getrennte Nachweise. Für die vollständige Abnahme fehlen insbesondere folgende Prüfungen.

- Zusammenspiel von echtem Fader, hörbarer Anwendung, LED-Pegel und Shortcut im Zielprogramm. Pegel, mehrere Anwendungen, gleichzeitige Eingaben, Gerätewechsel und Discord-Abgleich protokollieren.
- Kaltstart ohne Utility sowie je 20 USB- und Standby-Zyklen. Keine unbeabsichtigten Aktionen beim Wiederverbinden, keine verlorenen Tasten und keine doppelten Controller.
- Acht Stunden mit aktiver Mini und wiederholtem Öffnen und Schließen. CPU, privaten residenten Speicher, Handles und Reaktionszeiten gegen die Vorgängerversion mit Utility vergleichen. Die kurze Simulationsmessung ist hierfür kein Ersatz.
- Windows 10 und 11 mit 100, 125, 150 und 200 Prozent Skalierung sowie Monitorwechsel. Installation, Upgrade, abgebrochenes Update und Wiederherstellung in entbehrlichen Testumgebungen prüfen.
- Den Einrichtungsablauf auf einer neuen Maschine prüfen. Die Diagnose hält die letzten 200 Statuswechsel der laufenden Sitzung im Speicher. Geräte ohne lesbaren Windows-Namen erscheinen mit Geräte-ID. Die Vorschau ist nicht signiert.
