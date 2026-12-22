using System.Windows;
using System.Windows.Media;

namespace Studio;

// Two independent scales. The cap follows the physical rail, the segmented
// strip follows Windows, including inverted and non-linear bindings.
internal sealed class FaderTrack : FrameworkElement
{
    readonly DrawingVisual scale = new(), cap = new(), meter = new();
    readonly TranslateTransform offset = new();
    readonly VisualCollection visuals;
    readonly SolidColorBrush accent;
    readonly Brush glow;
    readonly double[] displayed = [double.NaN, double.NaN];
    readonly double[] target = [double.NaN, double.NaN];
    TimeSpan? last;
    bool running;
    int lastLit = -1;
    double Travel => Math.Max(0, ActualHeight - 36);
    int Segments => Math.Max(12, (int)(Travel / 6));
    protected override int VisualChildrenCount => visuals.Count;
    protected override Visual GetVisualChild(int index) => visuals[index];

    public FaderTrack(SolidColorBrush colour)
    {
        MinHeight = 160;
        accent = colour;
        var c = accent.Color;
        glow = new RadialGradientBrush(Color.FromArgb(65, c.R, c.G, c.B), Color.FromArgb(0, c.R, c.G, c.B));
        visuals = new VisualCollection(this) { scale, meter, cap };
        cap.Transform = offset;
        SizeChanged += (_, _) => DrawScale();
        Unloaded += (_, _) => Stop();
        IsVisibleChanged += (_, _) => { if (!IsVisible) Snap(); };
    }

    static SolidColorBrush Grey(byte v) => new(Color.FromRgb(v, (byte)(v + 2), (byte)(v + 6)));

    void DrawScale()
    {
        double w = ActualWidth, x = Math.Round(w / 2) - 5, h = Travel;
        using (var dc = scale.RenderOpen())
        {
            dc.DrawRoundedRectangle(Grey(7), new Pen(Grey(48), 1), new Rect(x - 7, 9, 14, h + 18), 7, 7);
            dc.DrawRoundedRectangle(Grey(39), null, new Rect(x - 1, 18, 2, h), 1, 1);
            var fine = new Pen(Grey(79), 1);
            var major = new Pen(Grey(151), 1.5);
            for (int j = 0; j <= 30; j++)
            {
                double y = Math.Round(18 + j * h / 30) + 0.5;
                bool large = j % 5 == 0;
                dc.DrawLine(large ? major : fine, new Point(x - (large ? 35 : 28), y), new Point(x - 20, y));
            }
        }
        using (var dc = cap.RenderOpen())
        {
            double width = Math.Min(66, Math.Max(36, w - 50));
            var face = new LinearGradientBrush
            {
                StartPoint = new(0, 0),
                EndPoint = new(0, 1),
                GradientStops = new GradientStopCollection {
                    new(Grey(117).Color,0),new(Grey(54).Color,.12),new(Grey(32).Color,.43),
                    new(Grey(26).Color,.55),new(Grey(64).Color,.91),new(Grey(35).Color,1)
                }
            };
            dc.DrawEllipse(glow, null, new Point(x, 18), width * .98, 50);
            dc.DrawRoundedRectangle(Grey(6), null, new Rect(x - width / 2 - 1, 3, width + 2, 35), 7, 7);
            dc.DrawRoundedRectangle(face, new Pen(Grey(122), 1), new Rect(x - width / 2, 2, width, 32), 6, 6);
            dc.DrawRoundedRectangle(accent, null, new Rect(x - width / 2 + 3, 16.5, width - 6, 3), 1.5, 1.5);
            foreach (int y in new[] { 10, 25 })
                dc.DrawLine(new Pen(Grey(16), 1), new Point(x - 10, y), new Point(x + 10, y));
        }
        lastLit = -1;
        Paint();
    }

    void Paint()
    {
        if (ActualWidth <= 0 || Travel < 20) return;
        cap.Opacity = double.IsNaN(displayed[0]) ? 0 : 1;
        if (cap.Opacity > 0) offset.Y = Travel * (1 - displayed[0]);
        int lit = double.IsNaN(displayed[1]) ? 0 : (int)Math.Ceiling(displayed[1] * Segments);
        if (lastLit == lit) return;
        lastLit = lit;
        using var dc = meter.RenderOpen();
        var empty = Grey(52);
        double x = Math.Round(ActualWidth / 2) + Math.Min(40, ActualWidth / 2 - 11);
        double pitch = (Travel + 4) / Segments;
        for (int j = 0; j < Segments; j++)
            dc.DrawRoundedRectangle(j < lit ? accent : empty, null, new Rect(x - 4, 16 + pitch * (Segments - 1 - j), 8, pitch - 1.6), 1, 1);
    }

    public bool Update(int? raw, double? volume)
    {
        double position = raw / 255d ?? double.NaN;
        double level = volume.HasValue ? Math.Clamp(volume.Value, 0, 1) : double.NaN;
        if (position.Equals(target[0]) && level.Equals(target[1])) return false;
        target[0] = position;
        target[1] = level;
        if (!IsVisible || !SystemParameters.ClientAreaAnimation) { Snap(); return true; }
        for (int i = 0; i < 2; i++)
            if (!double.IsFinite(displayed[i]) || !double.IsFinite(target[i])) displayed[i] = target[i];
        if (!running)
        {
            running = true;
            CompositionTarget.Rendering += Tick;
        }
        return true;
    }

    internal static double Follow(double from, double to, double elapsed)
    {
        if (!double.IsFinite(from) || !double.IsFinite(to)) return to;
        double error = (to - from) * Math.Exp(-elapsed / .030);
        return Math.Abs(error) < .001 ? to : to - error;
    }

    void Tick(object? sender, EventArgs args)
    {
        var time = ((RenderingEventArgs)args).RenderingTime;
        if (last == time) return;
        double dt = last.HasValue ? (time - last.Value).TotalSeconds : 1d / 60;
        last = time;
        for (int i = 0; i < 2; i++) displayed[i] = Follow(displayed[i], target[i], dt);
        Paint();
        if (displayed[0].Equals(target[0]) && displayed[1].Equals(target[1])) Stop();
    }

    void Snap()
    {
        Stop();
        target.CopyTo(displayed, 0);
        Paint();
    }
    void Stop()
    {
        if (running) CompositionTarget.Rendering -= Tick;
        running = false;
        last = null;
    }
}
