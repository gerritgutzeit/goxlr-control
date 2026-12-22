using System.IO;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;
using GoXlrControl.Config;

namespace Studio;

public partial class MainWindow : Window
{
    readonly bool simulation = Environment.GetCommandLineArgs().Contains("--simulate");
    readonly Client client;
    readonly DispatcherTimer timer = new() { Interval = TimeSpan.FromMilliseconds(60) };
    readonly Dictionary<string, Stack<ControllerProfile>> history = [];
    readonly FaderTrack[] tracks = new FaderTrack[4];
    readonly TextBlock[] hints = new TextBlock[4];
    long activeUntil;
    readonly TextBlock[] levels = new TextBlock[4];
    readonly Button[] pads = new Button[6];
    Configuration? config;
    ControllerProfile Profile => config!.Current;
    Stack<ControllerProfile> History => history.TryGetValue(Profile.Id, out var h) ? h : history[Profile.Id] = new();
    JsonNode? snapshot;
    int selected, revision;
    bool busy, loading, polling;
    string[] apps = [], devices = [];
    public MainWindow()
    {
        InitializeComponent();
        Width = Math.Min(Width, SystemParameters.WorkArea.Width);
        Height = Math.Min(Height, SystemParameters.WorkArea.Height);
        Layout.IsEnabled = false;
        client = new(simulation);
        SizeChanged += (_, _) =>
        {
            bool narrow = ActualWidth < 900;
            Layout.ColumnDefinitions[1].Width = new GridLength(narrow ? 0 : 348);
            Layout.RowDefinitions[1].Height = narrow ? new GridLength(1, GridUnitType.Star) : new GridLength(0);
            Grid.SetRow(Detail, narrow ? 1 : 0);
            Grid.SetColumn(Detail, narrow ? 0 : 1);
        };
        timer.Tick += async (_, _) =>
        {
            timer.Stop();
            if (WindowState != WindowState.Minimized) await Poll();
            if (IsLoaded)
            {
                timer.Interval = TimeSpan.FromMilliseconds(WindowState == WindowState.Minimized ? 500 :
                    config == null ? 1200 : Environment.TickCount64 < activeUntil ? 16 : 60);
                timer.Start();
            }
        };
        Loaded += async (_, _) =>
        {
            await Poll();
            if (simulation && Environment.GetCommandLineArgs().Contains("--smoke"))
            {
                await SmokeTest();
                return;
            }
            timer.Start();
        };
        Closing += (_, e) =>
        {
            if (Keyboard.FocusedElement is TextBox) Keyboard.ClearFocus();
            if (busy) { e.Cancel = true; Notice.Text = "Speichern läuft …"; }
        };
        Closed += (_, _) => { timer.Stop(); client.Dispose(); };
        PreviewKeyDown += (_, e) =>
        {
            if (e.Key == Key.Z && Keyboard.Modifiers == ModifierKeys.Control && Keyboard.FocusedElement is not TextBox)
            { e.Handled = true; UndoClick(this, e); }
        };
    }

    async Task Poll()
    {
        if (busy || polling) return;
        polling = true;
        try
        {
            var r = await client.Call(new { version = 1, op = config == null ? "get" : "status" });
            if (busy) return;
            if (config == null || revision != (int)r["revision"]!)
            {
                if (r["config"] == null) r = await client.Call(new { version = 1, op = "get" });
                if (busy) return;
                history.Clear();
                Receive(r);
            }
            ShowState(r);
        }
        catch (Exception ex) { State.Text = "Controller nicht erreichbar · " + ex.Message; config = null; Layout.IsEnabled = false; }
        finally { polling = false; }
    }

    void Receive(JsonNode r)
    {
        bool initial = config == null;
        config = r["config"]!.Deserialize<Configuration>(Client.Json)!;
        if (initial && !simulation && !config.Settings.WizardCompleted) selected = 12;
        revision = (int)r["revision"]!;
        apps = r["audio"]!["apps"]!.Deserialize<string[]>()!;
        devices = r["audio"]!["devices"]!.Deserialize<string[]>()!;
        Layout.IsEnabled = true;
        loading = true;
        Profiles.ItemsSource = config.Profiles.Select(x => x.Name).ToArray();
        Profiles.SelectedIndex = config.Profiles.IndexOf(Profile);
        loading = false;
        snapshot = r;
        Draw();
        ShowState(r);
    }

    void ShowState(JsonNode r)
    {
        snapshot = r;
        var version = (string?)r["availableUpdate"];
        UpdateButton.Visibility = version == null ? Visibility.Collapsed : Visibility.Visible;
        UpdateButton.Content = $"Update {version}";
        UpdateButton.IsEnabled = r["updating"]?.GetValue<bool>() != true;
        updateStatus.Text = (string?)r["updateMessage"] ?? "";
        State.Text = config!.Settings.ControllerPaused ? "Ⅱ   Pausiert" : $"●   {r["status"]}";
        if (!string.IsNullOrEmpty((string?)r["message"])) State.Text += "   ·   " + r["message"];
        for (int i = 0; i < 4; i++)
        {
            var v = (int?)r["faders"]?[i];
            var d = (int)r["direction"]![i]!;
            double? volume = (double?)r["levels"]?[i];
            if (tracks[i].Update(v, volume)) activeUntil = Environment.TickCount64 + 480;
            levels[i].Text = volume.HasValue ? $"{volume.Value * 100:0} %" : "—";
            hints[i].Text = v == null ? "Kein Signal" :
                volume == null ? Profile.Faders[i].Target.Kind == FaderTargetKind.None ? "Unbelegt" : "Inaktiv" :
                d != 0 ? d > 0 ? "↑ Hochziehen" : "↓ Absenken" : $"Fader  {v.Value * 100 / 255d:0} %";
        }
        for (int i = 0; i < 6; i++)
            pads[i].Opacity = (bool?)r["pressed"]?[i] == true ? .55 : 1;
    }

    async void Change(Action<Configuration> change, bool record = true, bool undo = false)
    {
        if (busy || loading || config == null) return;
        var before = config;
        busy = true;
        Notice.Text = "";
        try
        {
            var next = before.Copy();
            change(next);
            var result = await client.Call(new { version = 1, op = "save", revision, config = next });
            if (undo) History.Pop();
            else if (record) History.Push(before.Current);
            Receive(result);
            Notice.Text = undo ? "Änderung rückgängig gemacht" : "Gespeichert";
        }
        catch (Exception ex)
        {
            Notice.Text = ex.Message;
            loading = true;
            Profiles.SelectedIndex = before.Profiles.IndexOf(before.Current);
            loading = false;
            Draw();
        }
        finally { busy = false; }
    }

    void UndoClick(object sender, RoutedEventArgs e)
    {
        if (config == null || History.Count == 0) return;
        Change(c => c.Profiles[c.Profiles.IndexOf(c.Current)] = History.Peek(), false, true);
    }
    void SwitchProfile(object sender, SelectionChangedEventArgs e)
    {
        int i = Profiles.SelectedIndex;
        if (!loading && i >= 0) Change(c => c.Settings.ActiveProfileId = c.Profiles[i].Id, false);
    }
    void ProfilesPage(object sender, RoutedEventArgs e) => Select(10);
    void SettingsPage(object sender, RoutedEventArgs e) => Select(11);
    void Select(int i)
    {
        if (config == null || busy) return;
        selected = i; Scroller.ScrollToTop(); Draw();
        if (snapshot != null) ShowState(snapshot);
        if (SystemParameters.ClientAreaAnimation)
            Detail.BeginAnimation(OpacityProperty, new DoubleAnimation(.7, 1, TimeSpan.FromMilliseconds(130)));
    }
    static Brush Paint(string hex) => (Brush)new BrushConverter().ConvertFromString("#" + hex)!;
    static Button Btn(object content, Action click)
    {
        var b = new Button { Content = content };
        b.Click += (_, _) => click();
        return b;
    }
    static TextBlock Label(string text, int size = 14) => new()
    {
        Text = text,
        FontSize = size,
        Margin = new Thickness(4, 6, 4, 4),
        TextWrapping = TextWrapping.Wrap,
        Foreground = Paint(size < 14 ? "B7B7C2" : "F4F4F7")
    };
    static Brush ChannelColour(FaderBinding binding)
    {
        var c = ((SolidColorBrush)Paint(FaderAccentColours.Resolve(binding))).Color;
        // A readable tint of the hardware colour, including very dark presets.
        byte Light(byte x) => (byte)(x + (255 - x) * .35);
        return new SolidColorBrush(Color.FromRgb(Light(c.R), Light(c.G), Light(c.B)));
    }

    void Channel(int i)
    {
        var f = Profile.Faders[i];
        var accent = (SolidColorBrush)ChannelColour(f);
        var c = accent.Color;
        bool active = selected == i;
        var panel = new DockPanel();
        var face = new DockPanel();
        var top = new StackPanel { Margin = new Thickness(0, 8, 0, 0) };
        var id = Label(f.FaderId, 13);
        id.Foreground = accent;
        id.FontWeight = FontWeights.Bold;
        id.Margin = new Thickness(0);
        id.HorizontalAlignment = HorizontalAlignment.Center;
        top.Children.Add(new Border { Background = new SolidColorBrush(Color.FromArgb(34, c.R, c.G, c.B)), CornerRadius = new CornerRadius(8), Width = 30, Padding = new Thickness(0, 4, 0, 4), Child = id });
        var name = Label(f.Label, 15);
        name.Margin = new Thickness(4, 8, 4, 0);
        name.TextAlignment = TextAlignment.Center;
        name.FontWeight = FontWeights.SemiBold;
        name.TextWrapping = TextWrapping.NoWrap;
        name.TextTrimming = TextTrimming.CharacterEllipsis;
        top.Children.Add(name);
        levels[i] = Label("—", 27);
        levels[i].Margin = new Thickness(0, 3, 0, 0);
        levels[i].FontWeight = FontWeights.SemiBold;
        levels[i].Typography.NumeralAlignment = FontNumeralAlignment.Tabular;
        levels[i].TextAlignment = TextAlignment.Center;
        levels[i].TextWrapping = TextWrapping.NoWrap;
        top.Children.Add(levels[i]);
        DockPanel.SetDock(top, Dock.Top);
        face.Children.Add(top);
        hints[i] = Label("", 12);
        hints[i].TextAlignment = TextAlignment.Center;
        hints[i].TextWrapping = TextWrapping.NoWrap;
        hints[i].Margin = new Thickness(0, 9, 0, 9);
        DockPanel.SetDock(hints[i], Dock.Bottom);
        face.Children.Add(hints[i]);
        tracks[i] = new FaderTrack(accent) { Margin = new Thickness(0, 12, 0, 2) };
        face.Children.Add(tracks[i]);
        var button = Btn(face, () => Select(i));
        button.ToolTip = $"Fader {f.FaderId} · {f.Label} bearbeiten";
        System.Windows.Automation.AutomationProperties.SetName(button, button.ToolTip.ToString());
        button.Padding = new Thickness(2);
        button.HorizontalContentAlignment = HorizontalAlignment.Stretch;
        button.VerticalContentAlignment = VerticalAlignment.Stretch;
        byte Tint(byte component) => (byte)(21 + component * (active ? .24 : .105));
        button.Background = new LinearGradientBrush
        {
            StartPoint = new(.5, 0),
            EndPoint = new(.5, 1),
            GradientStops = new GradientStopCollection {
                new(Color.FromRgb(Tint(c.R),Tint(c.G),Tint(c.B)),0),
                new(Color.FromRgb(25,26,32),.47), new(Color.FromRgb(20,21,26),1) }
        };
        button.BorderBrush = active ? accent : Paint("2B2C32");
        var pad = Pad(i);
        DockPanel.SetDock(pad, Dock.Bottom);
        panel.Children.Add(pad);
        panel.Children.Add(button);
        Channels.Children.Add(panel);
    }
    void Draw()
    {
        if (config == null) return;
        Undo.IsEnabled = History.Count > 0;
        Channels.Children.Clear(); Pads.Children.Clear(); Form.Children.Clear();
        for (int i = 0; i < 4; i++) Channel(i);
        Pads.Children.Add(Pad(4)); Pads.Children.Add(Pad(5));
        if (selected < 4) FaderForm(selected);
        else if (selected < 10) ButtonForm(selected - 4);
        else if (selected == 10) ProfileForm();
        else if (selected == 11) SettingsForm();
        else SetupForm();
    }

    Button Pad(int i)
    {
        string title = i < 4 ? $"Mute {i + 1}" : i == 4 ? "Bleep" : "Cough";
        var type = Profile.Buttons[i].OnPress.Type;
        var action = type switch
        {
            ActionType.None => "Unbelegt",
            ActionType.ToggleMasterMute => "Master-Mute",
            ActionType.MediaPlayPause => "Play / Pause",
            ActionType.MediaPrevious => "Zurück",
            ActionType.MediaNext => "Weiter",
            ActionType.SendShortcut => "Shortcut",
            ActionType.DiscordMute => "Discord-Mute",
            ActionType.DiscordDeafen => "Deafen",
            ActionType.LaunchApplication => "App starten",
            ActionType.SwitchProfile => "Profil",
            _ => "Mute"
        };
        var text = new StackPanel();
        var key = Label(title, 13); key.FontWeight = FontWeights.SemiBold;
        key.Margin = new Thickness(0); key.HorizontalAlignment = HorizontalAlignment.Center;
        text.Children.Add(key);
        var caption = Label(action, 12);
        caption.Margin = new Thickness(0, 3, 0, 0);
        caption.HorizontalAlignment = HorizontalAlignment.Center;
        text.Children.Add(caption);
        var btn = pads[i] = Btn(text, () => Select(i + 4));
        if (i >= 4) btn.MinWidth = 106;
        System.Windows.Automation.AutomationProperties.SetName(btn, title + " · " + action);
        btn.ToolTip = Profile.Buttons[i].OnPress.Type.ToString();
        btn.Padding = new Thickness(5, 10, 5, 10);
        if (selected == i + 4) btn.BorderBrush = Paint("CCFA80");
        return btn;
    }
}
