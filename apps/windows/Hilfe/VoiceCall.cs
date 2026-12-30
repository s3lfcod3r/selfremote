using System.Diagnostics;
using SelfRemote.Shared;

namespace SelfRemote.Hilfe;

internal enum VoiceState { Quiet, SpokenTo, On, Missing }

/// Lets the two people talk. The microphone is off until the person in front of this computer
/// switches it on; the other side has no way to do that.
internal sealed class VoiceCall : IDisposable
{
    private const int Rate = 16_000;
    private const int PartSamples = 640; // 40 milliseconds
    private const int Channels = 2;
    private const int QuietLevel = 200; // of 32,768
    private const int QuietPartsKept = 15; // pauses between words belong to the speech
    private const uint CanTalk = 1;
    private const uint IsTalking = 2;
    private static readonly TimeSpan ReadPause = TimeSpan.FromMilliseconds(10);
    private static readonly TimeSpan SpokenToFor = TimeSpan.FromSeconds(8);
    private static readonly TimeSpan Pause = TimeSpan.FromMilliseconds(300);
    private static readonly TimeSpan StopPatience = TimeSpan.FromSeconds(1);

    private readonly SelfRemoteBridge _bridge;
    private readonly object _playLock = new();
    private IntPtr _player;
    private long _lastHeard;
    private CancellationTokenSource? _microphone;
    private Task _reading = Task.CompletedTask;
    private volatile bool _isMissing;
    private bool _isDisposed;

    public VoiceCall(SelfRemoteBridge bridge)
    {
        _bridge = bridge;
        _bridge.SetVoiceState(CanTalk);
    }

    public VoiceState State
    {
        get
        {
            if (_isMissing) return VoiceState.Missing;
            if (_microphone != null) return VoiceState.On;
            long heard = Interlocked.Read(ref _lastHeard);
            return heard != 0 && Stopwatch.GetElapsedTime(heard) < SpokenToFor ? VoiceState.SpokenTo : VoiceState.Quiet;
        }
    }

    /// Only for the switch in the window.
    public void SetMicrophone(bool isOn)
    {
        StopMicrophone();
        if (!isOn || _isDisposed) return;
        var stop = _microphone = new CancellationTokenSource();
        _reading = Task.Factory.StartNew(() => ReadMicrophone(stop.Token), TaskCreationOptions.LongRunning);
    }

    private void StopMicrophone()
    {
        _isMissing = false;
        if (_microphone is not { } running) return;
        _microphone = null;
        running.Cancel();
        // Nothing may be sent any more once the switch is off.
        _reading.Wait(StopPatience);
        running.Dispose();
        _bridge.SetVoiceState(CanTalk);
    }

    private unsafe void ReadMicrophone(CancellationToken stop)
    {
        IntPtr microphone = SelfRemoteNativeMethods.selfremote_wasapi_microphone_create();
        if (microphone == IntPtr.Zero)
        {
            _isMissing = true;
            return;
        }
        try
        {
            _bridge.SetVoiceState(IsTalking);
            var read = new short[PartSamples * Channels];
            var part = new byte[PartSamples];
            int filled = 0, loudest = 0, quietParts = QuietPartsKept;
            while (!stop.IsCancellationRequested)
            {
                int frames;
                fixed (short* start = read)
                    frames = SelfRemoteNativeMethods.selfremote_wasapi_loopback_read_pcm16(microphone, start, PartSamples - filled);
                if (frames < 0)
                {
                    // Unplugged, for example.
                    _isMissing = true;
                    _bridge.SetVoiceState(CanTalk);
                    return;
                }
                for (int i = 0; i < frames; i++)
                {
                    int sample = (read[i * Channels] + read[i * Channels + 1]) / 2;
                    loudest = Math.Max(loudest, Math.Abs(sample));
                    part[filled++] = MuLaw.Encode((short)sample);
                }
                if (filled < PartSamples)
                {
                    stop.WaitHandle.WaitOne(ReadPause);
                    continue;
                }
                quietParts = loudest > QuietLevel ? 0 : quietParts + 1;
                if (quietParts < QuietPartsKept && !stop.IsCancellationRequested) _bridge.SendVoice(part);
                filled = loudest = 0;
            }
        }
        finally
        {
            SelfRemoteNativeMethods.selfremote_wasapi_loopback_destroy(microphone);
        }
    }

    /// What the other person says. Called by the core, not by the window.
    public unsafe void Play(string? base64)
    {
        var data = new byte[PartSamples * 3];
        if (base64 is null || !Convert.TryFromBase64String(base64, data, out int length) || length == 0) return;
        var samples = new short[length];
        for (int i = 0; i < length; i++) samples[i] = MuLaw.Decode(data[i]);
        lock (_playLock)
        {
            if (_isDisposed) return;
            if (_player == IntPtr.Zero) _player = SelfRemoteNativeMethods.selfremote_waveout_create(Rate, 1);
            if (_player == IntPtr.Zero) return;
            // A short head start evens out a line that is not steady.
            bool isStart = Stopwatch.GetElapsedTime(Interlocked.Read(ref _lastHeard)) > Pause;
            fixed (short* silence = isStart ? new short[PartSamples * 2] : [0])
                if (isStart) SelfRemoteNativeMethods.selfremote_waveout_submit_pcm16(_player, silence, PartSamples * 2);
            fixed (short* start = samples)
                SelfRemoteNativeMethods.selfremote_waveout_submit_pcm16(_player, start, length);
        }
        Interlocked.Exchange(ref _lastHeard, Stopwatch.GetTimestamp());
    }

    public void Dispose()
    {
        if (_isDisposed) return;
        StopMicrophone();
        lock (_playLock)
        {
            _isDisposed = true;
            if (_player != IntPtr.Zero) SelfRemoteNativeMethods.selfremote_waveout_destroy(_player);
            _player = IntPtr.Zero;
        }
    }
}

/// G.711 mu-law: speech in one byte per sample.
internal static class MuLaw
{
    private const int Bias = 0x84;
    private const int Max = 32_635;

    public static byte Encode(short sample)
    {
        int size = Math.Min(Max, Math.Abs((int)sample)) + Bias;
        int exponent = System.Numerics.BitOperations.Log2((uint)size) - 7;
        return (byte)~((sample < 0 ? 0x80 : 0) | (exponent << 4) | ((size >> (exponent + 3)) & 0x0F));
    }

    public static short Decode(byte value)
    {
        int bits = ~value & 0xFF;
        int size = ((((bits & 0x0F) << 3) + Bias) << ((bits >> 4) & 7)) - Bias;
        return (short)((bits & 0x80) != 0 ? -size : size);
    }
}
