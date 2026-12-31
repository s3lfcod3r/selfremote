using System.Diagnostics;
using SelfRemote.Shared;

namespace SelfRemote.Host;

/// <summary>
/// Fetches the pictures of the screen on a thread of its own. At high frame rates the next one is
/// already being fetched while the last one is encoded, so the slower of the two steps sets the pace
/// and not their sum. Below that a picture is only fetched when it is asked for, so it is never old.
/// </summary>
internal sealed unsafe class DesktopGrabber : IDisposable
{
    private const int MinIntervalMs = 15;
    private const int PictureWaitMs = 16;
    private const int ErrorPauseMs = 50;
    private const int IdleAfterMs = 250;
    private const int AnswerWaitMs = 1000;

    private readonly object _lock = new();
    private readonly AutoResetEvent _wake = new(false);
    private readonly AutoResetEvent _news = new(false);
    private readonly ManualResetEventSlim _answered = new(false);
    private readonly ManualResetEventSlim _created = new(false);
    private readonly Thread _thread;
    private volatile bool _stopped;

    // Below: only with the lock.
    private int _width, _height;
    private bool _isAhead;
    private long _lastTakeMs;
    private byte[] _ready = [];
    private int _readyWidth, _readyHeight;
    private bool _hasReady;
    private int _error;

    public int ScreenWidth { get; private set; }
    public int ScreenHeight { get; private set; }

    public DesktopGrabber()
    {
        _thread = new Thread(Run) { IsBackground = true, Name = "SelfRemote screen" };
        _thread.Start();
        _created.Wait();
    }

    /// <summary>
    /// 1 with a new picture, which then is in <paramref name="buffer"/>; the old buffer is used for the
    /// next ones. 0 when nothing changed, below 0 an error of the capturer.
    /// </summary>
    public int Take(ref byte[] buffer, int width, int height, bool isAhead)
    {
        bool mustWait;
        lock (_lock)
        {
            _width = width;
            _height = height;
            _isAhead = isAhead;
            _lastTakeMs = Environment.TickCount64;
            mustWait = !isAhead || !HasFitting();
            // Reset with the lock: whatever is reported from here on is news.
            if (mustWait) _news.Reset();
            if (!isAhead) _answered.Reset();
        }
        _wake.Set();
        if (mustWait)
        {
            if (isAhead) _news.WaitOne(PictureWaitMs);
            else _answered.Wait(AnswerWaitMs);
        }
        lock (_lock)
        {
            if (!HasFitting()) return _error;
            (buffer, _ready) = (_ready, buffer);
            _hasReady = false;
            return 1;
        }
    }

    /// <summary>True when the next picture is already there.</summary>
    public bool HasNext { get { lock (_lock) return HasFitting(); } }

    private bool HasFitting() => _hasReady && _readyWidth == _width && _readyHeight == _height;

    private void Run()
    {
        IntPtr capturer = IntPtr.Zero;
        try
        {
            capturer = SelfRemoteNativeMethods.selfremote_dxgi_capturer_create(out int screenWidth, out int screenHeight);
            (ScreenWidth, ScreenHeight) = (screenWidth, screenHeight);
            _created.Set();
            byte[] work = [];
            while (!_stopped)
            {
                bool isAhead;
                lock (_lock) isAhead = _isAhead && Environment.TickCount64 - _lastTakeMs < IdleAfterMs;
                if (!isAhead) _wake.WaitOne();
                if (_stopped) break;
                Fetch(capturer, ref work);
            }
        }
        catch (Exception ex)
        {
            SelfRemoteLogger.Shared.Error("CAPTURE", $"DesktopGrabber: {ex}");
            lock (_lock) _error = -1;
        }
        finally
        {
            _created.Set();
            _answered.Set();
            if (capturer != IntPtr.Zero)
                SelfRemoteNativeMethods.selfremote_dxgi_capturer_destroy(capturer);
        }
    }

    private void Fetch(IntPtr capturer, ref byte[] work)
    {
        int width, height;
        bool isAhead;
        lock (_lock) (width, height, isAhead) = (_width, _height, _isAhead);
        int bytes = width * height * 4;
        if (bytes <= 0) return;
        if (work.Length < bytes) work = new byte[bytes];

        long start = Stopwatch.GetTimestamp();
        int result;
        fixed (byte* target = work)
            result = SelfRemoteNativeMethods.selfremote_dxgi_capturer_grab_bgra(capturer, width, height, target, width * 4, out _);
        lock (_lock)
        {
            _error = Math.Min(result, 0);
            if (result == 1)
            {
                (work, _ready) = (_ready, work);
                (_readyWidth, _readyHeight, _hasReady) = (width, height, true);
            }
            if (result != 0) _news.Set();
        }
        _answered.Set();
        if (!isAhead || result == 0) return;
        int pause = result < 0 ? ErrorPauseMs : MinIntervalMs - (int)Stopwatch.GetElapsedTime(start).TotalMilliseconds;
        if (pause > 0) Thread.Sleep(pause);
    }

    public void Dispose()
    {
        _stopped = true;
        _wake.Set();
        _thread.Join();
        _wake.Dispose();
        _news.Dispose();
        _answered.Dispose();
        _created.Dispose();
    }
}
