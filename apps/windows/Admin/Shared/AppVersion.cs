namespace SelfRemote.Shared;

public static class AppVersion
{
    private static string Current
    {
        get
        {
            var v = typeof(AppVersion).Assembly.GetName().Version;
            return v == null ? "?" : $"{v.Major}.{v.Minor}.{Math.Max(0, v.Build)}";
        }
    }

    public static string Display => $"v{Current}";
}
