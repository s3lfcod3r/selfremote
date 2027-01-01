#if PICTURES
using System.IO;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using SelfRemote.Shared;

namespace SelfRemote.Hilfe;

/// Test build only: draws every state in both color schemes into PNG files.
internal static class Pictures
{
    private const double Scale = 1.5;

    private static readonly (string Name, HelpScreen Screen)[] Screens =
    {
        ("1-verbinden", new HelpScreen(HelpView.Connecting)),
        ("2-bereit", new HelpScreen(HelpView.Ready, "482719356")),
        ("3-fragt", new HelpScreen(HelpView.Asking)),
        ("4-laeuft", new HelpScreen(HelpView.Running, "", true, false, false, TimeSpan.FromSeconds(75))),
        ("5-laeuft-alles", new HelpScreen(HelpView.Running, "", true, true, true, TimeSpan.FromSeconds(754))),
        ("5b-unterbrochen", new HelpScreen(HelpView.Running, "", true, false, false, TimeSpan.FromSeconds(75), true)),
        ("5c-rechte-chat", new HelpScreen(HelpView.Running, "", true, false, false, TimeSpan.FromSeconds(75), Rights: RightsState.On, HasUnread: true)),
        ("5d-frage-rechte", new HelpScreen(HelpView.Running, "", true, false, false, TimeSpan.FromSeconds(75), Question: HelpTool.Elevate)),
        ("5e-frage-neustart", new HelpScreen(HelpView.Running, "", true, false, false, TimeSpan.FromSeconds(75), Question: HelpTool.Restart)),
        ("5f-frage-infos", new HelpScreen(HelpView.Running, "", true, false, false, TimeSpan.FromSeconds(75), Question: HelpTool.Info)),
        ("6-beendet", new HelpScreen(HelpView.Ended)),
        ("7-abgelehnt", new HelpScreen(HelpView.Declined)),
        ("8-offline", new HelpScreen(HelpView.Offline)),
        ("9-dienst", new HelpScreen(HelpView.Refused))
    };

    public static int WriteAll(System.Windows.Application app, string folder)
    {
        Directory.CreateDirectory(folder);
        app.ShutdownMode = ShutdownMode.OnExplicitShutdown;
        foreach (var theme in new[] { ThemeChoice.Light, ThemeChoice.Dark })
        {
            ThemeManager.SetSelection(theme);
            var window = new HelpWindow();
            foreach (var (name, screen) in Screens)
            {
                window.Render(screen);
                window.Dispatcher.Invoke(() => { }, DispatcherPriority.ApplicationIdle);
                Save(window, Path.Combine(folder, $"{ThemeManager.ToCode(theme)}-{name}.png"));
                if (screen.View != HelpView.Running) continue;
                window.Fold(true);
                window.Dispatcher.Invoke(() => { }, DispatcherPriority.ApplicationIdle);
                Save(window, Path.Combine(folder, $"{ThemeManager.ToCode(theme)}-{name}-klein.png"));
                window.Fold(false);
            }
            window.Close();

            var named = new HelpWindow("remote.example.net");
            foreach (var (name, screen) in Screens.Where(s => s.Name is "2-bereit" or "3-fragt"))
            {
                named.Render(screen);
                named.Dispatcher.Invoke(() => { }, DispatcherPriority.ApplicationIdle);
                Save(named, Path.Combine(folder, $"{ThemeManager.ToCode(theme)}-{name}-server.png"));
            }
            named.Close();

            var chat = new ChatWindow();
            chat.Add("Klick bitte oben rechts auf das Zahnrad.", isOwn: false);
            chat.Add("Ich sehe da nur ein Schloss. Ist das richtig, oder muss ich vorher noch etwas anderes öffnen?", isOwn: true);
            chat.Add("Ja, das Schloss.", isOwn: false);
            Save(chat, Path.Combine(folder, $"{ThemeManager.ToCode(theme)}-chat.png"));
            chat.Close();
        }
        return 0;
    }

    private static void Save(Window window, string path)
    {
        // Nothing is opened on the screen for this.
        var content = (FrameworkElement)window.Content;
        content.Measure(new System.Windows.Size(window.Width, double.IsNaN(window.Height) ? double.PositiveInfinity : window.Height));
        content.Arrange(new Rect(0, 0, window.Width, double.IsNaN(window.Height) ? content.DesiredSize.Height : window.Height));
        content.UpdateLayout();
        var bitmap = new RenderTargetBitmap((int)(content.ActualWidth * Scale), (int)(content.ActualHeight * Scale),
            96 * Scale, 96 * Scale, PixelFormats.Pbgra32);
        bitmap.Render(content);
        var encoder = new PngBitmapEncoder();
        encoder.Frames.Add(BitmapFrame.Create(bitmap));
        using var file = File.Create(path);
        encoder.Save(file);
    }
}
#endif
