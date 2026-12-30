using System.IO;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using Microsoft.Win32;
using GoXlrControl.Config;

namespace Studio;

public partial class MainWindow
{
    void Add(UIElement element) => Form.Children.Add(element);
    void Heading(string text)
    {
        var heading = Label(text, 22);
        heading.FontWeight = FontWeights.SemiBold;
        heading.Margin = new Thickness(4, 0, 4, 10);
        Add(heading);
    }
    void Hint(string text) => Add(Label(text, 13));
    void TextField(string label, string? value, Action<string> commit, bool multi = false)
    {
        Hint(label);
        var box = new TextBox { Text = value ?? "", AcceptsReturn = multi, TextWrapping = multi ? TextWrapping.Wrap : TextWrapping.NoWrap };
        box.KeyDown += (_, e) => { if (e.Key == Key.Enter && !multi) { e.Handled = true; Keyboard.ClearFocus(); } };
        box.LostKeyboardFocus += (_, _) =>
        {
            if (box.Text.Trim() != (value ?? "") && box.IsLoaded) commit(box.Text.Trim());
        };
        Add(box);
    }
    void Check(string title, bool value, Action<bool> change)
    {
        var box = new CheckBox { Content = title, IsChecked = value };
        box.Click += (_, _) => change(box.IsChecked == true);
        Add(box);
    }
    void Choice(string label, string[] items, int current, Action<int> change)
    {
        Hint(label);
        var box = new ComboBox { ItemsSource = items, SelectedIndex = current };
        box.SelectionChanged += (_, _) => { if (box.SelectedIndex >= 0) change(box.SelectedIndex); };
        Add(box);
    }

    void AddColourSliders(int index, FaderBinding f, Action<string> commit)
    {
        var panel = new StackPanel();
        var rgb = Convert.ToInt32(FaderAccentColours.Resolve(f), 16);
        bool inFlight = false;
        foreach (var (name, shift) in new[] { ("Rot", 16), ("Grün", 8), ("Blau", 0) })
        {
            var slider = new Slider
            {
                Minimum = 0,
                Maximum = 255,
                TickFrequency = 1,
                IsSnapToTickEnabled = true,
                Value = (rgb >> shift) & 255,
                Margin = new Thickness(3),
                ToolTip = name
            };
            var row = new DockPanel();
            var label = Label(name, 13); label.Width = 38;
            row.Children.Add(label); row.Children.Add(slider); panel.Children.Add(row);
            bool dirty = false;
            slider.ValueChanged += async (_, _) =>
            {
                dirty = true;
                rgb = (rgb & ~(255 << shift)) | ((int)slider.Value << shift);
                if (inFlight || busy) return;
                inFlight = true;
                try { await client.Call(new { version = 1, op = "preview", index, rgb, revision }); }
                catch (Exception e) { Notice.Text = e.Message; }
                finally { inFlight = false; }
            };
            void Finish()
            {
                if (!dirty) return;
                dirty = false;
                commit(rgb.ToString("X6"));
            }
            slider.AddHandler(Mouse.MouseUpEvent, new MouseButtonEventHandler((_, _) => Finish()), true);
            slider.KeyUp += (_, _) => Finish();
            slider.LostKeyboardFocus += (_, _) => Finish();
        }
        Add(new Expander { Header = "Farbe fein einstellen", Foreground = System.Windows.Media.Brushes.White, Content = panel, Margin = new Thickness(3, 8, 3, 4) });
    }

    string[] DeviceNames => devices.Select(id =>
    {
        try
        {
            var key = id.Split('.').Last();
            var value = Registry.GetValue(@"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render\" + key + @"\Properties",
                "{a45c254e-df1c-4efd-8020-67d146a850e0},14", null);
            return value as string ?? id;
        }
        catch (UnauthorizedAccessException) { return id; }
    }).ToArray();

    void FaderForm(int i)
    {
        var f = Profile.Faders[i];
        void Edit(Action<FaderBinding> modify) => Change(c => modify(c.Current.Faders[i]));
        Heading($"Fader {f.FaderId}");
        TextField("Bezeichnung", f.Label, t => Edit(x => x.Label = t));
        Choice("Audioziel", ["Keine Zuweisung", "Windows-Lautstärke", "Ausgabegerät", "Anwendung", "App-Gruppe", "Discord"], (int)f.Target.Kind,
            n => Edit(x => x.Target = new() { Kind = (FaderTargetKind)n }));
        var target = f.Target;
        if (target.Kind == FaderTargetKind.EndpointVolume)
            Choice("Ausgabegerät", DeviceNames, Array.IndexOf(devices, target.DeviceId), n => Edit(x => x.Target.DeviceId = devices[n]));
        if (target.Kind is FaderTargetKind.Application or FaderTargetKind.DiscordPlayback or FaderTargetKind.ApplicationGroup)
        {
            bool group = target.Kind == FaderTargetKind.ApplicationGroup;
            void Assign(string path) => Edit(x =>
            {
                var app = new AppIdentity { Value = path, DisplayName = Path.GetFileName(path) };
                if (group)
                {
                    if (!x.Target.Applications.Any(a => a.Value == path)) x.Target.Applications.Add(app);
                }
                else x.Target.Application = app;
            });
            int current = Array.FindIndex(apps, x => string.Equals(x, target.Application?.Value, StringComparison.OrdinalIgnoreCase));
            if (current < 0 && target.Application is { Kind: AppIdentityKind.ExePath } saved)
                current = Array.FindIndex(apps, x => string.Equals(Path.GetFileName(x), Path.GetFileName(saved.Value), StringComparison.OrdinalIgnoreCase)
                    || string.Equals(Path.GetFileNameWithoutExtension(x), saved.Value, StringComparison.OrdinalIgnoreCase));
            Choice("Laufende Anwendung", apps.Select(x => Path.GetFileName(x)).ToArray(), current, n => Assign(apps[n]));
            Add(Btn("Sitzungen aktualisieren", async () =>
            {
                if (busy) return;
                busy = true;
                try { Receive(await client.Call(new { version = 1, op = "refresh" })); }
                catch (Exception e) { Notice.Text = e.Message; }
                finally { busy = false; }
            }));
            Add(Btn("EXE auswählen …", () =>
            {
                var dialog = new OpenFileDialog { Filter = "Anwendung|*.exe" };
                if (dialog.ShowDialog() == true) Assign(dialog.FileName);
            }));
            if (group)
                foreach (var app in target.Applications)
                    Add(Btn("Entfernen · " + Path.GetFileName(app.Value), () => Edit(x => x.Target.Applications.RemoveAll(a => a.Value == app.Value))));
            else
            {
                var app = target.Application?.Value;
                var file = Label(app == null ? "Bitte eine Anwendung wählen." : Path.GetFileName(app), 12);
                file.ToolTip = app;
                file.TextTrimming = TextTrimming.CharacterEllipsis;
                file.TextWrapping = TextWrapping.NoWrap;
                Add(file);
            }
            Check("Alle Sitzungen steuern", target.AggregateSessions, v => Edit(x => x.Target.AggregateSessions = v));
        }
        Choice("Übernahme", ["Soft Takeover", "Direkt bei Bewegung"], (int)f.SyncMode, n => Edit(x => x.SyncMode = (SyncMode)n));
        if (f.SyncMode == SyncMode.SoftTakeover) Hint("Blau ↑ hochziehen   ·   Orange ↓ absenken");
        Hint("LED-Farbe");
        var swatches = new WrapPanel();
        foreach (var color in FaderAccentColours.Presets)
        {
            var b = Btn(FaderAccentColours.Resolve(f) == color ? "●" : "", () => Edit(x => x.AccentColour = color));
            b.Background = Paint(color); b.ToolTip = "#" + color; b.Width = 35; b.Height = 30; b.Padding = new Thickness(0);
            System.Windows.Automation.AutomationProperties.SetName(b, "LED #" + color);
            swatches.Children.Add(b);
        }
        Add(swatches);
        AddColourSliders(i, f, value => Edit(x => x.AccentColour = value));
        TextField("Farbe als Hexwert", f.AccentColour, t =>
        {
            if (FaderAccentColours.Normalize(t) is { } color) Edit(x => x.AccentColour = color);
            else Notice.Text = "Sechs Hex-Zeichen erforderlich.";
        });
        Check("Richtung umkehren", f.Invert, v => Edit(x => x.Invert = v));
        string[] curves = ["Linear", "Logarithmic", "S-Curve"];
        Choice("Kennlinie", curves, Array.FindIndex(curves, c => c.Equals(f.Curve, StringComparison.OrdinalIgnoreCase)), n => Edit(x => x.Curve = curves[n]));
        void Percent(string name, double value, Action<FaderBinding, double> set) =>
            TextField(name, (value * 100).ToString("0.##"), t =>
            {
                if (double.TryParse(t, out var n) && n is >= 0 and <= 100) Edit(x => set(x, n / 100));
                else Notice.Text = "Wert zwischen 0 und 100 eingeben.";
            });
        Percent("Minimum in %", f.Min, (x, n) => x.Min = n);
        Percent("Maximum in %", f.Max, (x, n) => x.Max = n);
        Percent("Totzone in %", f.DeadZone, (x, n) => x.DeadZone = n);
    }
    void ButtonForm(int i)
    {
        var b = Profile.Buttons[i];
        Heading(i < 4 ? $"Mute {i + 1}" : b.ButtonId);
        string[] names = ["Keine Aktion", "Master stummschalten", "Gerät stummschalten", "App stummschalten", "Tastenkürzel", "Discord · Mikrofon", "Discord · Deafen", "Play / Pause", "Nächster Titel", "Voriger Titel", "Programm starten", "Profil wechseln"];
        for (int j = 0; j < 3; j++)
        {
            int k = j;
            ActionRef? Get(ButtonBinding x) => k switch { 0 => x.OnPress, 1 => x.OnLongPress, _ => x.OnRelease };
            void Edit(Action<ActionRef> edit) => Change(c =>
            {
                var x = c.Current.Buttons[i]; var action = Get(x) ?? new();
                edit(action);
                if (k == 0) x.OnPress = action; else if (k == 1) x.OnLongPress = action; else x.OnRelease = action;
            });
            var a = Get(b) ?? new();
            var gesture = new[] { "Drücken", "Lang drücken · ab 500 ms", "Loslassen" }[j];
            void Learn()
            {
                if (RecordShortcut($"{(i < 4 ? $"Mute {i + 1}" : b.ButtonId)} · {gesture}") is { } chord)
                    Edit(x =>
                    {
                        x.Type = ActionType.SendShortcut;
                        x.Parameters.Clear();
                        x.Parameters["chord"] = chord;
                    });
            }
            Choice(gesture, names, (int)a.Type, n => Edit(x => { x.Type = (ActionType)n; x.Parameters.Clear(); }));
            Add(Btn(a.Type == ActionType.SendShortcut ? "Tastenkürzel neu aufnehmen…" : "Tastenkürzel anlernen…", Learn));
            void Param(string key, string title) => TextField(title, a.Parameters.GetValueOrDefault(key), t => Edit(x => x.Parameters[key] = t));
            switch (a.Type)
            {
                case ActionType.SendShortcut: Param("chord", "Tastenfolge · z. B. Ctrl+Shift+M"); break;
                case ActionType.LaunchApplication: Param("path", "Vollständiger Pfad zur EXE"); break;
                case ActionType.ToggleApplicationMute:
                    Choice("Anwendung", apps.Select(x => Path.GetFileName(x)).ToArray(), Array.IndexOf(apps, a.Parameters.GetValueOrDefault("identity")), n => Edit(x => { x.Parameters["identity"] = apps[n]; x.Parameters["kind"] = "exePath"; })); break;
                case ActionType.ToggleEndpointMute:
                    Choice("Gerät", DeviceNames, Array.IndexOf(devices, a.Parameters.GetValueOrDefault("deviceId")), n => Edit(x => x.Parameters["deviceId"] = devices[n])); break;
                case ActionType.SwitchProfile:
                    Choice("Profil", config!.Profiles.Select(x => x.Name).ToArray(), config.Profiles.FindIndex(x => x.Id == a.Parameters.GetValueOrDefault("profileId")), n => Edit(x => x.Parameters["profileId"] = config.Profiles[n].Id)); break;
            }
        }
        Hint("Bei langem Drücken wird die zusätzliche Aktion beim Loslassen ausgelöst.");
    }

    void ProfileForm()
    {
        Heading("Profile");
        TextField("Name", Profile.Name, t => Change(c => c.Current.Name = t));
        TextField("Beschreibung", Profile.Description, t => Change(c => c.Current.Description = t), true);
        void Create(ControllerProfile p)
        {
            p.Id = Guid.NewGuid().ToString("N");
            Change(c => { c.Profiles.Add(p); c.Settings.ActiveProfileId = p.Id; }, false);
        }
        Add(Btn("Neues Profil", () =>
        {
            var p = ControllerProfile.CreateDefault("Neues Profil");
            foreach (var f in p.Faders) f.SyncMode = SyncMode.SoftTakeover;
            Create(p);
        }));
        Add(Btn("Duplizieren", () => { var p = config!.Copy().Current; p.Name += " – Kopie"; Create(p); }));
        Add(Btn("Exportieren …", () => Export(Profile, Profile.Name)));
        Add(Btn("Importieren …", () =>
        {
            var dialog = new OpenFileDialog { Filter = "Profil|*.json" };
            if (dialog.ShowDialog() != true) return;
            try
            {
                var p = JsonSerializer.Deserialize<ControllerProfile>(File.ReadAllText(dialog.FileName), Client.Json) ?? throw new InvalidDataException();
                var commands = p.Buttons.SelectMany(b => new[] { b.OnPress, b.OnLongPress, b.OnRelease }).Where(a => a?.Type == ActionType.LaunchApplication).Select(a => a!.Parameters.GetValueOrDefault("path"));
                if (MessageBox.Show($"Profil {p.Name} aktivieren? Enthaltene Programmstarts:\n" + string.Join("\n", commands), "Import prüfen", MessageBoxButton.YesNo) == MessageBoxResult.Yes) Create(p);
            }
            catch (Exception ex) { Notice.Text = ex.Message; }
        }));
        if (config!.Profiles.Count > 1) Add(Btn("Profil löschen", () =>
        {
            if (MessageBox.Show($"„{Profile.Name}“ löschen?", "Löschen", MessageBoxButton.YesNo) == MessageBoxResult.Yes)
                Change(c => { c.Profiles.Remove(c.Current); c.Settings.ActiveProfileId = c.Profiles[0].Id; }, false);
        }));
    }
    void Export(object? data, string name)
    {
        try
        {
            var dialog = new SaveFileDialog { FileName = name + ".json", Filter = "JSON|*.json" };
            if (dialog.ShowDialog() == true) File.WriteAllText(dialog.FileName, JsonSerializer.Serialize(data, JsonConfig.Options));
        }
        catch (Exception e) { Notice.Text = e.Message; }
    }
    void SetupForm()
    {
        Heading("Mini einrichten");
        Hint("1   Gerät verbinden");
        Add(Label("Schließe eine GoXLR Mini mit TC-Helicon-Treiber an. Beende die GoXLR App und den Utility-Dienst. Den Verbindungsstatus siehst du unten."));
        Hint("2   Fader prüfen");
        Add(Label("Bewege einen Fader. Die Stellung erscheint links. Bei Soft Takeover zeigt Blau nach oben und Orange nach unten."));
        Hint("3   Windows einrichten");
        Check("Mit Windows starten", config!.Settings.StartWithWindows, v => Change(c => c.Settings.StartWithWindows = v, false));
        Check("Standardgerät folgen", config.Settings.FollowDefaultPlayback, v => Change(c => c.Settings.FollowDefaultPlayback = v, false));
        Add(Btn("Zur ersten Belegung", () =>
        {
            selected = 0;
            Change(c => c.Settings.WizardCompleted = true, false);
        }));
    }

    void SettingsForm()
    {
        Heading("Einstellungen");
        var s = config!.Settings;
        void Set(Action<AppSettings> edit) => Change(c => edit(c.Settings), false);
        Check("Controller pausieren", s.ControllerPaused, v => Set(x => x.ControllerPaused = v));
        if (!simulation)
        {
            Check("Mit Windows starten", s.StartWithWindows, v => Set(x => x.StartWithWindows = v));
            Check("Autostart ohne Editor", s.StartMinimized, v => Set(x => x.StartMinimized = v));
            Check("Simulation nach Neustart", s.UseSimulatedHardware, v => Set(x => x.UseSimulatedHardware = v));
        }
        Check("Standardgerät folgen", s.FollowDefaultPlayback, v => Set(x => x.FollowDefaultPlayback = v));
        if (!s.FollowDefaultPlayback) Choice("Ausgabegerät", DeviceNames, Array.IndexOf(devices, s.SelectedPlaybackDeviceId), i => Set(x => x.SelectedPlaybackDeviceId = devices[i]));
        Choice("Beleuchtung", ["Aus", "Status", "Pegel"], (int)s.LightingMode, n => Set(x => x.LightingMode = (LightingMode)n));
        Check("Exklusive Beleuchtung", s.ExclusiveLightingControl, v => Set(x => x.ExclusiveLightingControl = v));
        TextField("Seriennummer · leer für automatische Wahl", s.SelectedDeviceSerial, t => Set(x => x.SelectedDeviceSerial = t));
        TextField("Discord · Mikrofon", s.DiscordMuteChord, t => Set(x => x.DiscordMuteChord = t));
        TextField("Discord · Deafen", s.DiscordDeafenChord, t => Set(x => x.DiscordDeafenChord = t));
        Hint("Discord-Status manuell abgleichen");
        for (int i = 0; i < 2; i++)
        {
            int n = i;
            Check(i == 0 ? "Mikrofon aus" : "Deafen", (bool)snapshot!["discord"]![i]!, async v =>
            {
                var values = snapshot!["discord"]!.Deserialize<bool[]>()!; values[n] = v;
                try { await client.Call(new { version = 1, op = "sync", discord = values }); } catch (Exception e) { Notice.Text = e.Message; }
            });
        }
        Add(Btn("Einrichtung öffnen", () => Select(12)));
        Add(Btn("Diagnose exportieren", async () =>
        {
            try { Export(await client.Call(new { version = 1, op = "diagnostics" }), "Diagnose"); }
            catch (Exception e) { Notice.Text = e.Message; }
        }));
        if (!simulation && !s.UseSimulatedHardware)
        {
            Add(Btn("Nach Updates suchen", async () =>
            {
                try { await client.Call(new { version = 1, op = "checkUpdate" }); }
                catch (Exception e) { Notice.Text = e.Message; }
            }));
            Add(updateStatus);
        }
    }

    readonly TextBlock updateStatus = Label("", 12);

    async void UpdateClick(object sender, RoutedEventArgs e)
    {
        if (busy || snapshot?["availableUpdate"] is not { } version) return;
        if (MessageBox.Show($"Version {version} installieren und Studio neu starten?", "Update", MessageBoxButton.YesNo) != MessageBoxResult.Yes) return;
        try
        {
            await client.Call(new { version = 1, op = "update" });
            Close();
        }
        catch (Exception ex) { Notice.Text = ex.Message; }
    }
}
