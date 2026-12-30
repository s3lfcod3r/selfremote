using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using Microsoft.Win32;

namespace SelfRemote.Shared;

public enum ThemeChoice
{
    System,
    Light,
    Dark
}

/// Light/dark switch: swaps the palette dictionary; XAML follows through DynamicResource.
public static class ThemeManager
{
    private const string PersonalizeKey = @"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    private const string PalettePrefix = "Palette";
    private const int DwmUseImmersiveDarkMode = 20;

    private static bool _hooked;

    public static ThemeChoice Selection { get; private set; } = ThemeChoice.System;
    public static bool IsDark { get; private set; } = true;

    /// Raised after the palette was replaced.
    public static event Action? Changed;

    public static string ToCode(ThemeChoice choice) => choice switch
    {
        ThemeChoice.Light => "light",
        ThemeChoice.Dark => "dark",
        _ => "system"
    };

    public static ThemeChoice FromCode(string? code) => (code ?? "").Trim().ToLowerInvariant() switch
    {
        "light" => ThemeChoice.Light,
        "dark" => ThemeChoice.Dark,
        _ => ThemeChoice.System
    };

    public static void Initialize(string? savedCode)
    {
        Selection = FromCode(savedCode);
        if (System.Windows.Application.Current == null) return;

        if (!_hooked)
        {
            _hooked = true;
            SystemEvents.UserPreferenceChanged += (_, e) =>
            {
                if (e.Category == UserPreferenceCategory.General && Selection == ThemeChoice.System)
                    System.Windows.Application.Current?.Dispatcher.BeginInvoke(new Action(() => Apply(force: false)));
            };
            EventManager.RegisterClassHandler(typeof(Window), FrameworkElement.LoadedEvent,
                new RoutedEventHandler((sender, _) =>
                {
                    if (sender is not Window window) return;
                    window.SetResourceReference(System.Windows.Controls.Control.FontFamilyProperty, "AppFont");
                    ApplyWindowFrame(window);
                }));
        }
        Apply(force: true);
    }

    public static void SetSelection(ThemeChoice choice)
    {
        Selection = choice;
        Apply(force: false);
    }

    public static SolidColorBrush Brush(string key)
        => (SolidColorBrush)System.Windows.Application.Current.FindResource(key);

    public static System.Windows.Media.FontFamily MonoFont
        => (System.Windows.Media.FontFamily)System.Windows.Application.Current.FindResource("MonoFont");

    public static System.Drawing.Color DrawingColor(string key)
    {
        var c = Brush(key).Color;
        return System.Drawing.Color.FromArgb(c.A, c.R, c.G, c.B);
    }

    private static void Apply(bool force)
    {
        var app = System.Windows.Application.Current;
        if (app == null) return;

        bool dark = Selection == ThemeChoice.Dark || (Selection == ThemeChoice.System && SystemPrefersDark());
        if (!force && dark == IsDark) return;
        IsDark = dark;

        var merged = app.Resources.MergedDictionaries;
        var old = merged.Where(d => d.Source?.OriginalString.Contains(PalettePrefix, StringComparison.Ordinal) == true).ToList();
        merged.Insert(0, new ResourceDictionary
        {
            Source = new Uri($"/{typeof(ThemeManager).Assembly.GetName().Name};component/Views/{PalettePrefix}{(dark ? "Dark" : "Light")}.xaml", UriKind.Relative)
        });
        foreach (var dict in old)
            merged.Remove(dict);

        foreach (Window window in app.Windows)
            ApplyWindowFrame(window);
        Changed?.Invoke();
    }

    private static bool SystemPrefersDark()
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(PersonalizeKey);
            return key?.GetValue("AppsUseLightTheme") is int light && light == 0;
        }
        catch (Exception ex) when (ex is System.Security.SecurityException or System.IO.IOException or UnauthorizedAccessException)
        {
            SelfRemoteLogger.Shared.Warn("THEME", $"Windows-Farbmodus nicht lesbar: {ex.Message}");
            return false;
        }
    }

    private static void ApplyWindowFrame(Window? window)
    {
        if (window == null) return;
        IntPtr hwnd = new WindowInteropHelper(window).Handle;
        if (hwnd == IntPtr.Zero) return;
        int dark = IsDark ? 1 : 0;
        Win32Interop.DwmSetWindowAttribute(hwnd, DwmUseImmersiveDarkMode, ref dark, sizeof(int));
    }
}
