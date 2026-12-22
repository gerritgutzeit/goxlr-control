# Fader, die der Hand folgen

## Drei Ursachen mit unterschiedlichen Symptomen

1. **Zeitliche Abtastung.** Wenn ein gleichmäßiger Zug in Stufen erscheint, fehlen Zwischenwerte. Der alte DispatcherTimer in `editor/MainWindow.xaml.cs` fragte alle 240 ms ab. Das sind gut vier Zustände pro Sekunde. Hier liegt der wichtigste Hebel.
2. **Layout.** Wenn sich Nachbarelemente mitbewegen oder die Darstellung unter Last stockt, lohnt ein Blick auf die Anordnung. Bisher verschob `Position` den Griff über seinen Außenabstand. Der neue Griff hat eine eigene Zeichenebene. Ein Layoutengpass war nicht separat gemessen.
3. **Zustandsdarstellung.** Wenn Hand und Windows unterschiedliche Werte haben, wirkt ein einzelner Regler widersprüchlich. Bei Soft Takeover ist diese Abweichung gewollt. Deshalb zeigen Griff und Leiste verschiedene Messwerte.

## Acht Begriffe für die nächste Iteration

Die Reihenfolge folgt dem Einfluss auf diese Ansicht.

| Begriff und Bedeutung | Beobachtung | Konkreter Auftrag |
|---|---|---|
| [Frame-unabhängige Interpolation in Godot](https://docs.godotengine.org/en/stable/tutorials/math/interpolation.html) nähert sich einem Ziel abhängig von der verstrichenen Zeit. | Der Griff springt. | Mit 60 und 120 Bildern pro Sekunde nach 100 ms dieselbe Position erreichen und ohne Überschwingen anhalten. |
| [CompositionTarget.Rendering in WPF](https://learn.microsoft.com/en-us/dotnet/desktop/wpf/graphics-multimedia/how-to-render-on-a-per-frame-interval-using-compositiontarget) meldet, wann WPF ein Bild zeichnet. | Daten treffen seltener ein als Bildwechsel. | Zwischen Messungen den letzten Zielwert nachführen und im Stillstand die Registrierung lösen. |
| [RenderTransform in WPF](https://learn.microsoft.com/en-us/dotnet/desktop/wpf/advanced/optimizing-performance-layout-and-design) verschiebt die Darstellung unabhängig von der Anordnung ihrer Nachbarn. | Die Griffposition war ein Außenabstand. | Bestehende Transformation aktualisieren und die Skala stehen lassen. |
| [DrawingVisual in WPF](https://learn.microsoft.com/en-us/dotnet/desktop/wpf/advanced/optimizing-performance-2d-graphics-and-imaging) speichert Zeichenbefehle ohne eigenes Layout für jede Form. | Die Skala enthielt viele einzelne Steuerelemente. | Skala, Griff und Leiste getrennt zeichnen, die Skala nur bei Größenänderungen erneuern. |
| [Redundante Farbcodierung nach WCAG](https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html) ergänzt eine Farbe durch ein weiteres lesbares Signal. | Die LED allein erklärt die Übernahme nicht. | Pfeil und Richtung benennen und die tatsächliche Windows-Lautstärke weiter zeigen. |
| [Nichttextlicher Kontrast nach WCAG](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) beschreibt die Sichtbarkeit nötiger grafischer Informationen auf benachbarten Flächen. | Dunkle Profilfarben können verschwinden. | Töne für die Anzeige aufhellen und wichtige Kanten auf 3 zu 1 prüfen. Hardwarefarben beibehalten. |
| [Layout Rounding in WPF](https://learn.microsoft.com/en-us/dotnet/api/system.windows.frameworkelement.uselayoutrounding) rundet das Layout auf Pixelgrenzen. | Statische Details wirken bei Skalierung unscharf. | Die feste Skala an Pixeln ausrichten und die Bewegung separat interpolieren. |
| [Sichtbarer Fokus nach WCAG](https://www.w3.org/WAI/WCAG22/Understanding/focus-visible.html) zeigt, welches Element als Nächstes eine Tastatureingabe erhält. | Eine farbige Auswahl kann wie Tastaturfokus wirken. | Fokus und aktive Bearbeitung unterscheidbar halten. |

## Was benachbarte Bereiche beitragen

**Spieleentwicklung.** Eine Kamera folgt beweglichen Zielen per zeitabhängiger Interpolation. Ein Mischpult braucht zusätzlich einen exakten Endstand und darf bei fehlendem Signal keine Bewegung erfinden. Die Glättung gehört ausschließlich in die Anzeige.

**Barrierefreie Bedienoberflächen.** Kontrast, Fokus und zusätzliche Symbole helfen auch beim schnellen Blick auf den Mixer. Ein Pfeil erklärt die Richtung, aber keine Lautstärke. Deshalb bleibt die Zahl unabhängig davon sichtbar.

**Was leicht übersehen wird.** Im Hintergrund zählen Prozessorlast und Stromverbrauch. Ein minimiertes Fenster braucht keine laufenden Zustandsabfragen. Ein Gerät ohne aktive Audiositzung hat keinen Windows-Wert. Das ist etwas anderes als 0 Prozent.

## Neu formulierter Auftrag

Gestalte die Mini als übersichtliches digitales Mischpult. Der Griff folgt der Hand bildsynchron, die segmentierte Leiste zeigt den Windows-Wert. Bei Soft Takeover bleibt die Differenz ablesbar. Verwende die Profilfarben, klare Typografie und sichtbare Tastenaktionen. Halte den Audiopfad unverändert und beende die Animation, sobald die Anzeige den Zielwert erreicht.
