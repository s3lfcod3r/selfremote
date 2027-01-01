namespace SelfRemote.Host;

/// <summary>Where the pictures of a screen come from: this program, or its helper with administrator rights.</summary>
internal interface IDesktopSource : IDisposable
{
    int ScreenWidth { get; }
    int ScreenHeight { get; }

    /// <summary>
    /// 1 with a new picture, which then is in <paramref name="buffer"/>; the old buffer is used for the
    /// next ones. 0 when nothing changed, below 0 an error of the capturer.
    /// </summary>
    int Take(ref byte[] buffer, int width, int height, bool isAhead);

    /// <summary>True when the next picture is already there.</summary>
    bool HasNext { get; }
}
