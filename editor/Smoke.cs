using System.IO;
using System.Windows.Input;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace Studio;

public partial class MainWindow
{
    // Only runs with --simulate --smoke against the isolated simulation pipe.
    async Task SmokeTest()
    {
        try
        {
            if (config == null) throw new InvalidOperationException(State.Text);
            if (Shortcut(Key.M, ModifierKeys.Control | ModifierKeys.Shift) != "Ctrl+Shift+M"
                || Shortcut(Key.D2, ModifierKeys.Alt) != "Alt+2"
                || Shortcut(Key.F24, ModifierKeys.None) != "F24"
                || Shortcut(Key.LeftCtrl, ModifierKeys.Control) != null)
                throw new InvalidOperationException("Shortcut capture failed");
            var original = Profile.Faders[0].Label;
            Change(c => c.Current.Faders[0].Label = "Smoke");
            while (busy) await Task.Delay(20);
            if (Profile.Faders[0].Label != "Smoke") throw new InvalidOperationException(Notice.Text);
            UndoClick(this, new RoutedEventArgs());
            while (busy) await Task.Delay(20);
            if (Profile.Faders[0].Label != original) throw new InvalidOperationException("Undo failed");
            foreach (var width in new[] { 600d, 1090d })
            {
                Width = width;
                for (int i = 0; i < 13; i++) { Select(i); UpdateLayout(); }
                if (System.Windows.Controls.Grid.GetRow(Detail) != (width < 900 ? 1 : 0)) throw new InvalidOperationException("Layout failed");
            }
            double low = 0, high = 0;
            for (int i = 0; i < 6; i++) low = FaderTrack.Follow(low, 1, 1d / 60);
            for (int i = 0; i < 12; i++) high = FaderTrack.Follow(high, 1, 1d / 120);
            if (Math.Abs(low - high) > .00001 || low < .95 || low > 1 || FaderTrack.Follow(1, 0, .4) != 0)
                throw new InvalidOperationException("Fader smoothing failed");
            // Deterministic display fixture. No configuration is sent or saved.
            string[] labels = ["Virtual Desktop", "Chrome", "Discord", "Master"];
            for (int i = 0; i < 4; i++) Profile.Faders[i].Label = labels[i];
            Profile.Faders[0].Target.Kind = GoXlrControl.Config.FaderTargetKind.Application;
            Profile.Faders[3].Target.Kind = GoXlrControl.Config.FaderTargetKind.MasterVolume;
            Select(3);
            var position = 0d;
            foreach (double destination in new[] { 1d, .1, .97, .03, 1, 0 })
            {
                for (int frame = 0; frame < 32; frame++)
                {
                    var next = FaderTrack.Follow(position, destination, 1d / 90);
                    if (next < Math.Min(position, destination) || next > Math.Max(position, destination))
                        throw new InvalidOperationException("Fader overshoot");
                    position = next;
                }
                if (position != destination) throw new InvalidOperationException("Fader did not settle");
            }
            var fixture = await client.Call(new { version = 1, op = "frame", faders = new[] { 165, 98, 196, 62 }, pressed = new bool[6] });
            fixture["levels"] = System.Text.Json.Nodes.JsonNode.Parse("[0.65,0.38,0.77,0.45]");
            fixture["direction"] = System.Text.Json.Nodes.JsonNode.Parse("[0,0,0,1]");
            ShowState(fixture);
            Notice.Text = "";
            await Task.Delay(300);
            var root = this;
            var target = new RenderTargetBitmap((int)root.ActualWidth, (int)root.ActualHeight, 96, 96, PixelFormats.Pbgra32);
            target.Render(root);
            var png = new PngBitmapEncoder();
            png.Frames.Add(BitmapFrame.Create(target));
            using var stream = File.Create("editor-smoke.png");
            png.Save(stream);
            Application.Current.Shutdown(0);
        }
        catch (Exception ex)
        {
            File.WriteAllText("editor-smoke.log", ex.ToString());
            Application.Current.Shutdown(1);
        }
    }
}
