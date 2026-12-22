namespace Studio;

public partial class App : System.Windows.Application
{
    Mutex? instance;
    protected override void OnStartup(System.Windows.StartupEventArgs e)
    {
        bool sim = e.Args.Contains("--simulate");
        instance = new Mutex(true, $"Local\\GoXlrControlStudio.Editor.{sim}", out var first);
        if (!first)
        {
            foreach (var other in System.Diagnostics.Process.GetProcessesByName("Studio.Editor"))
            {
                if (other.Id == Environment.ProcessId || other.MainWindowHandle == 0) continue;
                ShowWindow(other.MainWindowHandle, 9);
                SetForegroundWindow(other.MainWindowHandle);
                break;
            }
            Shutdown(2);
            return;
        }
        base.OnStartup(e);
    }
    [System.Runtime.InteropServices.DllImport("user32.dll")]
    static extern bool SetForegroundWindow(nint hwnd);
    [System.Runtime.InteropServices.DllImport("user32.dll")]
    static extern bool ShowWindow(nint hwnd, int cmd);
}
