using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;

namespace Studio;

public partial class MainWindow
{
    // Keep the emitted names compatible with controller/src/actions.rs.
    static string? Shortcut(Key key, ModifierKeys modifiers)
    {
        var name = key switch
        {
            >= Key.D0 and <= Key.D9 => ((int)key - (int)Key.D0).ToString(),
            >= Key.A and <= Key.Z or >= Key.F1 and <= Key.F24 => key.ToString(),
            Key.PageUp => "PageUp",
            Key.PageDown => "PageDown",
            Key.Return => "Enter",
            Key.Back => "Backspace",
            Key.Space or Key.Tab or Key.Insert or Key.Delete or Key.Home or Key.End
                or Key.Left or Key.Up or Key.Right or Key.Down => key.ToString(),
            _ => null
        };
        if (name == null) return null;
        var parts = new List<string>();
        if (modifiers.HasFlag(ModifierKeys.Control)) parts.Add("Ctrl");
        if (modifiers.HasFlag(ModifierKeys.Alt)) parts.Add("Alt");
        if (modifiers.HasFlag(ModifierKeys.Shift)) parts.Add("Shift");
        if (modifiers.HasFlag(ModifierKeys.Windows)) parts.Add("Win");
        parts.Add(name);
        return string.Join("+", parts);
    }

    string? RecordShortcut(string title)
    {
        var panel = new StackPanel { Margin = new Thickness(22) };
        var dialog = new Window
        {
            Owner = this, Title = title, Width = 430, SizeToContent = SizeToContent.Height,
            ResizeMode = ResizeMode.NoResize, WindowStartupLocation = WindowStartupLocation.CenterOwner,
            Background = Paint("17171F"), Content = panel, ShowInTaskbar = false
        };
        string? chord = null;
        var preview = Label("Tasten jetzt drücken…", 22);
        var accept = Btn("Übernehmen", () => dialog.DialogResult = true);
        accept.IsEnabled = false;
        panel.Children.Add(preview);
        panel.Children.Add(Label("Zum Ändern erneut drücken. Esc bricht ab. Windows kann Systemkürzel direkt ausführen.", 13));
        var actions = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right };
        actions.Children.Add(Btn("Abbrechen", () => dialog.DialogResult = false));
        actions.Children.Add(accept);
        panel.Children.Add(actions);
        dialog.PreviewKeyDown += (_, e) =>
        {
            e.Handled = true;
            if (e.IsRepeat) return;
            var key = e.Key == Key.System ? e.SystemKey : e.Key;
            if (key == Key.Escape) { dialog.DialogResult = false; return; }
            if (key is Key.LeftCtrl or Key.RightCtrl or Key.LeftAlt or Key.RightAlt
                or Key.LeftShift or Key.RightShift or Key.LWin or Key.RWin) return;
            chord = Shortcut(key, Keyboard.Modifiers);
            preview.Text = chord?.Replace("+", " + ") ?? "Taste nicht unterstützt";
            accept.IsEnabled = chord != null;
        };
        return dialog.ShowDialog() == true ? chord : null;
    }
}
