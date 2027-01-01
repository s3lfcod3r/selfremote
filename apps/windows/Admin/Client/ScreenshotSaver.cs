using System.IO;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace SelfRemote.Client;

using SelfRemote.Shared;

/// Saves the current picture as it was received, without the lines drawn on this side.
public static class ScreenshotSaver
{
    private const int BytesPerPixel = 4;

    /// The text for the user, or null when they closed the dialog.
    public static async Task<string?> SaveAsync(BitmapSource picture, Window owner)
    {
        // The stream goes on, so the pixels are copied right away.
        int stride = picture.PixelWidth * BytesPerPixel;
        var pixels = new byte[stride * picture.PixelHeight];
        picture.CopyPixels(pixels, stride, 0);
        var copy = BitmapSource.Create(picture.PixelWidth, picture.PixelHeight, 96, 96, PixelFormats.Bgr32, null, pixels, stride);
        copy.Freeze();

        string name = AssistRules.ScreenshotName(DateTime.Now);
        try
        {
            return L10n.F("assist.shot_saved", await Task.Run(() => WriteToPictures(copy, name)));
        }
        catch (Exception ex) when (IsFileProblem(ex))
        {
            SelfRemoteLogger.Shared.Warn("CLIENT", $"screenshot in the pictures folder failed: {ex.GetType().Name}");
        }
        return await SaveWithDialogAsync(copy, name, owner);
    }

    private static async Task<string?> SaveWithDialogAsync(BitmapSource copy, string name, Window owner)
    {
        var dialog = new Microsoft.Win32.SaveFileDialog { FileName = name, DefaultExt = ".png", Filter = "PNG (*.png)|*.png" };
        if (dialog.ShowDialog(owner) != true) return null;
        try
        {
            await Task.Run(() => Write(copy, dialog.FileName, FileMode.Create));
            return L10n.F("assist.shot_saved", dialog.FileName);
        }
        catch (Exception ex) when (IsFileProblem(ex))
        {
            return L10n.T("assist.shot_failed");
        }
    }

    private static string WriteToPictures(BitmapSource copy, string name)
    {
        string pictures = Environment.GetFolderPath(Environment.SpecialFolder.MyPictures);
        if (pictures.Length == 0) throw new DirectoryNotFoundException();
        string folder = Path.Combine(pictures, "SelfRemote");
        Directory.CreateDirectory(folder);
        string path = Path.Combine(folder, name);
        for (int i = 2; File.Exists(path); i++)
            path = Path.Combine(folder, $"{Path.GetFileNameWithoutExtension(name)}-{i}.png");
        Write(copy, path, FileMode.CreateNew);
        return path;
    }

    private static void Write(BitmapSource copy, string path, FileMode mode)
    {
        var encoder = new PngBitmapEncoder();
        encoder.Frames.Add(BitmapFrame.Create(copy));
        using var file = new FileStream(path, mode, FileAccess.Write);
        encoder.Save(file);
    }

    private static bool IsFileProblem(Exception ex) => ex is IOException or UnauthorizedAccessException or System.Security.SecurityException;
}
