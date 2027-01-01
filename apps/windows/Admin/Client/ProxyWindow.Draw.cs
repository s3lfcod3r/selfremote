using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shapes;
using System.Windows.Threading;

namespace SelfRemote.Client;

/// Drawing on the other screen. The line is shown here at once and goes away as soon as
/// the other side had time to show its own in the picture.
public partial class ProxyWindow
{
    private const double LineWidth = 5;
    private const double EdgeWidth = 7;
    private const double MinPointDistance = 1.5;
    private static readonly TimeSpan SendEvery = TimeSpan.FromMilliseconds(40);
    private static readonly TimeSpan OwnLineStays = TimeSpan.FromMilliseconds(700);
    private static readonly SolidColorBrush LineBrush = Frozen(0x2D, 0xD4, 0xBF);
    private static readonly SolidColorBrush LineEdgeBrush = Frozen(0x0B, 0x2B, 0x27);

    private readonly StrokeBuffer _stroke = new();
    private DispatcherTimer? _strokeTimer;
    private bool _isDrawing;
    private bool _ignoreEscapeUp;
    private System.Windows.Point _lastStrokePoint;
    private Canvas? _ownLine;
    private PointCollection? _ownPoints;

    private void SetupDrawing()
    {
        _strokeTimer = new DispatcherTimer { Interval = SendEvery };
        _strokeTimer.Tick += (_, _) => SendStrokes(done: false);
        InteractiveSurface.LostMouseCapture += (_, _) => EndStroke();
    }

    private void ToggleDrawing()
    {
        if (_isDrawing)
        {
            StopDrawing();
        }
        else if (CanDrawHere)
        {
            _isDrawing = true;
            InteractiveSurface.Cursor = System.Windows.Input.Cursors.Pen;
        }
        SyncAssist();
        FocusInputSurface();
    }

    private void StopDrawing()
    {
        EndStroke();
        if (!_isDrawing) return;
        _isDrawing = false;
        InteractiveSurface.Cursor = _remoteCursor;
    }

    /// True when the key belonged to drawing and must not reach the other computer.
    private bool HandleDrawingKey(Key key, bool isDown)
    {
        if (key != Key.Escape) return false;
        if (!isDown)
        {
            bool isOwn = _ignoreEscapeUp;
            _ignoreEscapeUp = false;
            return isOwn;
        }
        if (!_isDrawing) return _ignoreEscapeUp; // still held down
        _ignoreEscapeUp = true;
        ToggleDrawing();
        return true;
    }

    /// True when the mouse draws and does not reach the other computer.
    private bool HandleDrawingMouseMove(System.Windows.Point local, bool isLeftDown)
    {
        if (!_isDrawing) return false;
        if (!_stroke.IsActive) return true;
        if (!isLeftDown)
        {
            EndStroke();
            return true;
        }
        if ((local - _lastStrokePoint).Length < MinPointDistance) return true;
        _lastStrokePoint = local;
        var (x, y) = PictureShare(local);
        _stroke.Add(x, y);
        _ownPoints?.Add(local);
        return true;
    }

    private bool HandleDrawingMouseDown(System.Windows.Point local, MouseButton button)
    {
        if (!_isDrawing) return false;
        if (button != MouseButton.Left) return true;
        EndStroke();
        InteractiveSurface.CaptureMouse();
        _lastStrokePoint = local;
        var (x, y) = PictureShare(local);
        _stroke.Begin(x, y);
        StartOwnLine(local);
        _strokeTimer?.Start();
        return true;
    }

    private bool HandleDrawingMouseUp(MouseButton button)
    {
        if (!_isDrawing) return false;
        if (button == MouseButton.Left) EndStroke();
        return true;
    }

    private void EndStroke()
    {
        if (!_stroke.IsActive) return;
        _strokeTimer?.Stop();
        SendStrokes(done: true);
        if (InteractiveSurface.IsMouseCaptured) InteractiveSurface.ReleaseMouseCapture();
        RemoveOwnLineSoon();
    }

    private void SendStrokes(bool done)
    {
        foreach (var part in _stroke.Take(done)) _assist?.SendStroke(part);
    }

    private (double X, double Y) PictureShare(System.Windows.Point local)
        => (local.X / Math.Max(1, InteractiveSurface.ActualWidth), local.Y / Math.Max(1, InteractiveSurface.ActualHeight));

    private void StartOwnLine(System.Windows.Point start)
    {
        _ownPoints = new PointCollection { start };
        _ownLine = new Canvas();
        _ownLine.Children.Add(CreateDot(start, EdgeWidth, LineEdgeBrush));
        _ownLine.Children.Add(CreateLine(_ownPoints, EdgeWidth, LineEdgeBrush));
        _ownLine.Children.Add(CreateDot(start, LineWidth, LineBrush));
        _ownLine.Children.Add(CreateLine(_ownPoints, LineWidth, LineBrush));
        DrawLayer.Children.Add(_ownLine);
    }

    private static Polyline CreateLine(PointCollection points, double width, SolidColorBrush brush) => new()
    {
        Points = points,
        Stroke = brush,
        StrokeThickness = width,
        StrokeLineJoin = PenLineJoin.Round,
        StrokeStartLineCap = PenLineCap.Round,
        StrokeEndLineCap = PenLineCap.Round
    };

    private static Ellipse CreateDot(System.Windows.Point center, double size, SolidColorBrush brush)
    {
        var dot = new Ellipse { Width = size, Height = size, Fill = brush };
        Canvas.SetLeft(dot, center.X - size / 2);
        Canvas.SetTop(dot, center.Y - size / 2);
        return dot;
    }

    private void RemoveOwnLineSoon()
    {
        if (_ownLine is not { } line) return;
        _ownLine = null;
        _ownPoints = null;
        var timer = new DispatcherTimer { Interval = OwnLineStays };
        timer.Tick += (_, _) =>
        {
            timer.Stop();
            DrawLayer.Children.Remove(line);
        };
        timer.Start();
    }
}
