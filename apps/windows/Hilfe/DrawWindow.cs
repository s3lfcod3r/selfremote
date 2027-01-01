using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Shapes;
using SelfRemote.Host;
using SelfRemote.Shared;

namespace SelfRemote.Hilfe;

/// What the other side draws on the screen. Clicks go through it, and it is only there while there is a line.
internal sealed class DrawWindow : Window
{
    private const int MostStrokes = 200;
    private const int MostPoints = 4000;
    private const double LineWidth = 5;
    private const double EdgeWidth = 8;
    private static readonly TimeSpan Visible = TimeSpan.FromSeconds(5);
    private static readonly TimeSpan Fading = TimeSpan.FromSeconds(1);
    private static readonly System.Windows.Media.Brush Line = Frozen(0xFF, 0x2D, 0xD4, 0xBF);
    private static readonly System.Windows.Media.Brush Edge = Frozen(0xB0, 0x06, 0x2B, 0x2A);

    private readonly System.Windows.Controls.Canvas _canvas = new();
    private readonly Dictionary<uint, Stroke> _strokes = new();
    private readonly Window _above;
    private ScreenArea _screen = ScreenArea.Main;

    private sealed record Stroke(PointCollection Points, Polyline Edge, Polyline Line);

    /// `above` always stays in front: the button that ends the session must not be covered.
    public DrawWindow(Window above)
    {
        _above = above;
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        AllowsTransparency = true;
        Background = System.Windows.Media.Brushes.Transparent;
        ShowInTaskbar = false;
        ShowActivated = false;
        Topmost = true;
        Focusable = false;
        IsHitTestVisible = false;
        Title = Texts.ProgramName + " ";
        Content = _canvas;
        SourceInitialized += (_, _) =>
        {
            IntPtr handle = new WindowInteropHelper(this).Handle;
            uint style = Win32Interop.GetWindowLong(handle, Win32Interop.GWL_EXSTYLE);
            Win32Interop.SetWindowLong(handle, Win32Interop.GWL_EXSTYLE,
                style | Win32Interop.WS_EX_TRANSPARENT | Win32Interop.WS_EX_TOOLWINDOW | Win32Interop.WS_EX_NOACTIVATE);
        };
    }

    public void Draw(AssistMessage message, ScreenArea screen)
    {
        if (message.Clear == true) Clear();
        if (message.Points is not { Count: >= 2 } points || message.Id is not { } id)
        {
            if (message is { Done: true, Id: { } finished }) Finish(finished);
            return;
        }
        if (!IsVisible) Show();
        if (screen != _screen || Width <= 1) Cover(screen);
        if (!_strokes.TryGetValue(id, out var stroke))
        {
            if (_strokes.Count >= MostStrokes) return;
            _strokes[id] = stroke = Begin();
        }
        for (int i = 0; i + 1 < points.Count && stroke.Points.Count < MostPoints; i += 2)
        {
            if (!float.IsFinite(points[i]) || !float.IsFinite(points[i + 1])) continue;
            stroke.Points.Add(new System.Windows.Point(Math.Clamp(points[i], 0, 1) * ActualWidth, Math.Clamp(points[i + 1], 0, 1) * ActualHeight));
        }
        // A single point has no length; this one shows up as a dot.
        if (stroke.Points.Count == 1) stroke.Points.Add(stroke.Points[0] + new Vector(0.1, 0));
        if (message.Done == true) Finish(id);
    }

    public void Clear()
    {
        _strokes.Clear();
        _canvas.Children.Clear();
        if (IsVisible) Hide();
    }

    private Stroke Begin()
    {
        var points = new PointCollection();
        var stroke = new Stroke(points, Shape(points, Edge, EdgeWidth), Shape(points, Line, LineWidth));
        _canvas.Children.Add(stroke.Edge);
        _canvas.Children.Add(stroke.Line);
        return stroke;
    }

    private static Polyline Shape(PointCollection points, System.Windows.Media.Brush brush, double width) => new()
    {
        Points = points, Stroke = brush, StrokeThickness = width, StrokeLineJoin = PenLineJoin.Round,
        StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round
    };

    private void Finish(uint id)
    {
        if (!_strokes.TryGetValue(id, out var stroke)) return;
        var fade = new DoubleAnimation(0, Fading) { BeginTime = Visible };
        fade.Completed += (_, _) =>
        {
            _canvas.Children.Remove(stroke.Edge);
            _canvas.Children.Remove(stroke.Line);
            if (_strokes.TryGetValue(id, out var current) && current == stroke) _strokes.Remove(id);
            if (_canvas.Children.Count == 0 && IsVisible) Hide();
        };
        stroke.Edge.BeginAnimation(OpacityProperty, fade);
        stroke.Line.BeginAnimation(OpacityProperty, new DoubleAnimation(0, Fading) { BeginTime = Visible });
    }

    /// Twice: moving to a screen with another scale makes Windows change the size once more.
    private void Cover(ScreenArea screen)
    {
        _screen = screen;
        IntPtr handle = new WindowInteropHelper(this).Handle;
        for (int i = 0; i < 2; i++)
            Win32Interop.SetWindowPos(handle, Win32Interop.HWND_TOPMOST, screen.Left, screen.Top, screen.Width, screen.Height, Win32Interop.SWP_NOACTIVATE);
        UpdateLayout();
        Win32Interop.SetWindowPos(new WindowInteropHelper(_above).Handle, Win32Interop.HWND_TOPMOST, 0, 0, 0, 0,
            Win32Interop.SWP_NOMOVE | Win32Interop.SWP_NOSIZE | Win32Interop.SWP_NOACTIVATE);
    }

    private static System.Windows.Media.Brush Frozen(byte alpha, byte red, byte green, byte blue)
    {
        var brush = new SolidColorBrush(System.Windows.Media.Color.FromArgb(alpha, red, green, blue));
        brush.Freeze();
        return brush;
    }
}
