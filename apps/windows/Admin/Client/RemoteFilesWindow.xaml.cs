using System.Globalization;
using System.IO;
using System.Text.Json;
using System.Windows;
using System.Windows.Input;

namespace SelfRemote.Client;

using SelfRemote.Shared;
using DataFormats = System.Windows.DataFormats;
using DragDropEffects = System.Windows.DragDropEffects;
using DragEventArgs = System.Windows.DragEventArgs;
using KeyEventArgs = System.Windows.Input.KeyEventArgs;

/// Files of the other computer: look around, copy in both directions, create, rename, delete.
public partial class RemoteFilesWindow : Window
{
    private const int MaxFolderDepth = 32;

    private sealed record FileRow(string Name, string Path, bool IsDir, bool IsSymlink, string SizeText, string ChangedText);
    private sealed record PlaceRow(string Name, string Path);
    private sealed record Job(string From, string To, bool Upload);

    private readonly RemoteTools _tools;
    private RemoteFolder? _folder;
    private string _separator = "\\";
    private bool _busy, _loaded;
    private CancellationTokenSource? _transfer;
    private Func<string, Task>? _answer;

    public RemoteFilesWindow(RemoteTools tools)
    {
        _tools = tools;
        InitializeComponent();
        Title = L10n.F("files.title", tools.Alias);
        tools.ConnectionChanged += OnConnectionChanged;
        Closed += (_, _) =>
        {
            tools.ConnectionChanged -= OnConnectionChanged;
            _transfer?.Cancel();
        };
        Loaded += async (_, _) => await LoadPlacesAsync();
        UpdateButtons();
    }

    private async void OnConnectionChanged()
    {
        UpdateButtons();
        if (_tools.IsConnected && !_loaded) await LoadPlacesAsync();
        else Say(_tools.IsConnected ? "" : L10n.T("tools.not_connected"));
    }

    private async Task LoadPlacesAsync()
    {
        ListHint.Text = L10n.T("files.loading");
        var reply = await _tools.AskAsync("get_roots");
        if (!reply.Ok || reply.Result.Deserialize<RemoteRoots>() is not { } roots)
        {
            ListHint.Text = Explain(reply.Error);
            return;
        }
        _loaded = true;
        _separator = roots.Separator == "/" ? "/" : "\\";
        PlacesList.ItemsSource = roots.Places.Select(p => new PlaceRow(PlaceName(p), p.Path)).ToList();
        await OpenAsync(roots.HomePath);
    }

    private static string PlaceName(RemotePlace place) => place.Kind switch
    {
        "home" => L10n.T("files.place_home"),
        "desktop" => L10n.T("files.place_desktop"),
        "downloads" => L10n.T("files.place_downloads"),
        "documents" => L10n.T("files.place_documents"),
        _ => place.Label
    };

    /// The core answers in English; the common cases get a plain sentence.
    private static string Explain(string error)
    {
        if (error.Contains("disabled", StringComparison.OrdinalIgnoreCase)) return L10n.T("files.err_not_allowed");
        if (error.Contains("os error 5)", StringComparison.Ordinal)) return L10n.T("files.err_denied");
        if (error.Contains("os error 2)", StringComparison.Ordinal) || error.Contains("os error 3)", StringComparison.Ordinal))
            return L10n.T("files.err_missing");
        return string.IsNullOrEmpty(error) ? L10n.T("tools.failed") : error;
    }

    private static T? Read<T>(RemoteReply reply) where T : class => reply.Ok ? reply.Result.Deserialize<T>() : null;

    /// Paths come back in the long Windows form; people know them without the prefix.
    private static string Shown(string path)
        => path.StartsWith(@"\\?\UNC\", StringComparison.Ordinal) ? @"\\" + path[8..]
            : path.StartsWith(@"\\?\", StringComparison.Ordinal) ? path[4..] : path;

    private async Task OpenAsync(string path)
    {
        if (_busy) return;
        _busy = true;
        UpdateButtons();
        try
        {
            var reply = await _tools.AskAsync("list_dir", new { path, show_hidden = false });
            if (Read<RemoteFolder>(reply) is not { } folder)
            {
                if (_folder == null) ListHint.Text = Explain(reply.Error);
                else { Say(Explain(reply.Error)); PathBox.Text = Shown(_folder.Path); }
                return;
            }
            _folder = folder;
            PathBox.Text = Shown(folder.Path);
            FilesList.ItemsSource = folder.Entries
                .OrderByDescending(e => e.IsDir).ThenBy(e => e.Name, StringComparer.CurrentCultureIgnoreCase)
                .Select(ToRow).ToList();
            ListHint.Text = folder.Entries.Count == 0 ? L10n.T("files.empty") : "";
            Say("");
        }
        finally
        {
            _busy = false;
            UpdateButtons();
        }
    }

    private static FileRow ToRow(RemoteEntry e) => new(e.Name, e.Path, e.IsDir, e.IsSymlink,
        e.IsDir ? "" : SizeText(e.Size),
        e.ModifiedMs is 0 or > 253_402_300_799_000 ? "" : DateTimeOffset.FromUnixTimeMilliseconds((long)e.ModifiedMs).LocalDateTime.ToString("g", CultureInfo.CurrentCulture));

    private static string SizeText(ulong bytes)
    {
        string[] units = { "B", "KB", "MB", "GB", "TB" };
        double value = bytes;
        int unit = 0;
        while (value >= 1024 && unit < units.Length - 1) { value /= 1024; unit++; }
        return $"{value.ToString(unit == 0 || value >= 100 ? "0" : "0.0", CultureInfo.CurrentCulture)} {units[unit]}";
    }

    private List<FileRow> Selected => FilesList.SelectedItems.Cast<FileRow>().ToList();
    private Task ReloadAsync() => _folder == null ? LoadPlacesAsync() : OpenAsync(_folder.Path);
    private string Child(string folder, string name) => folder.EndsWith(_separator, StringComparison.Ordinal) ? folder + name : folder + _separator + name;

    private void UpdateButtons()
    {
        bool ready = _tools.IsConnected && _folder != null && !_busy && _transfer == null;
        int count = FilesList.SelectedItems.Count;
        UploadBtn.IsEnabled = NewFolderBtn.IsEnabled = ready;
        DownloadBtn.IsEnabled = DeleteBtn.IsEnabled = ready && count > 0;
        RenameBtn.IsEnabled = ready && count == 1;
        UpBtn.IsEnabled = _tools.IsConnected && !string.IsNullOrEmpty(_folder?.ParentPath);
    }

    private void Say(string text) => StatusText.Text = text;

    private void ShowBar(UIElement bar)
    {
        foreach (UIElement each in new UIElement[] { QuestionBar, TransferBar, StatusText })
            each.Visibility = ReferenceEquals(each, bar) ? Visibility.Visible : Visibility.Collapsed;
    }

    // ---- Looking around -------------------------------------------------

    private async void UpBtn_Click(object sender, RoutedEventArgs e)
    {
        if (!string.IsNullOrEmpty(_folder?.ParentPath)) await OpenAsync(_folder.ParentPath);
    }

    private async void RefreshBtn_Click(object sender, RoutedEventArgs e)
    {
        string typed = PathBox.Text.Trim();
        await (_folder == null || typed.Length == 0 ? ReloadAsync() : OpenAsync(typed));
    }

    private async void PathBox_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter && PathBox.Text.Trim().Length > 0) await OpenAsync(PathBox.Text.Trim());
    }

    private async void PlacesList_SelectionChanged(object sender, System.Windows.Controls.SelectionChangedEventArgs e)
    {
        if (PlacesList.SelectedItem is not PlaceRow place) return;
        PlacesList.SelectedItem = null;
        await OpenAsync(place.Path);
    }

    private void FilesList_SelectionChanged(object sender, System.Windows.Controls.SelectionChangedEventArgs e) => UpdateButtons();

    private async void FilesList_MouseDoubleClick(object sender, MouseButtonEventArgs e)
    {
        if ((e.OriginalSource as FrameworkElement)?.DataContext is FileRow row) await ActivateAsync(row);
    }

    private async void FilesList_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter && Selected is [var row]) await ActivateAsync(row);
        else if (e.Key == Key.Back && UpBtn.IsEnabled) UpBtn_Click(sender, e);
        else if (e.Key == Key.F2 && RenameBtn.IsEnabled) RenameBtn_Click(sender, e);
        else if (e.Key == Key.Delete && DeleteBtn.IsEnabled) DeleteBtn_Click(sender, e);
        else if (e.Key == Key.F5) await ReloadAsync();
    }

    private async Task ActivateAsync(FileRow row)
    {
        if (row.IsDir) await OpenAsync(row.Path);
        else if (DownloadBtn.IsEnabled) await DownloadAsync(new[] { row });
    }

    // ---- Questions ------------------------------------------------------

    private void Ask(string question, string yes, Func<string, Task> answer, string? input = null, bool danger = false)
    {
        QuestionYes.Style = (Style)FindResource(danger ? "DangerButtonStyle" : "PrimaryButtonStyle");
        _answer = answer;
        QuestionText.Text = question;
        QuestionYes.Content = yes;
        QuestionInput.Visibility = input == null ? Visibility.Collapsed : Visibility.Visible;
        QuestionInput.Text = input ?? "";
        ShowBar(QuestionBar);
        if (input == null) return;
        QuestionInput.Focus();
        QuestionInput.SelectAll();
    }

    private async void QuestionYes_Click(object sender, RoutedEventArgs e)
    {
        var answer = _answer;
        string text = QuestionInput.Text.Trim();
        if (QuestionInput.Visibility == Visibility.Visible && !IsPlainName(text))
        {
            QuestionText.Text = L10n.T("files.bad_name");
            return;
        }
        _answer = null;
        ShowBar(StatusText);
        if (answer != null) await answer(text);
    }

    private void QuestionNo_Click(object sender, RoutedEventArgs e)
    {
        _answer = null;
        ShowBar(StatusText);
    }

    private void QuestionInput_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter) QuestionYes_Click(sender, e);
        else if (e.Key == Key.Escape) QuestionNo_Click(sender, e);
    }

    private void NewFolderBtn_Click(object sender, RoutedEventArgs e)
    {
        string parent = _folder!.Path;
        Ask(L10n.T("files.ask_new_folder"), L10n.T("files.create"),
            name => ChangeAsync("mkdir", new { path = Child(parent, name) }), "");
    }

    private void RenameBtn_Click(object sender, RoutedEventArgs e)
    {
        string parent = _folder!.Path;
        var row = Selected[0];
        Ask(L10n.T("files.ask_rename"), L10n.T("files.rename"),
            name => name == row.Name ? Task.CompletedTask : ChangeAsync("rename", new { from_path = Child(parent, row.Name), to_path = Child(parent, name) }), row.Name);
    }

    private void DeleteBtn_Click(object sender, RoutedEventArgs e)
    {
        var rows = Selected;
        string question = rows.Count == 1 ? L10n.F("files.ask_delete_one", rows[0].Name) : L10n.F("files.ask_delete_many", rows.Count);
        Ask(question, L10n.T("files.delete"), async _ =>
        {
            foreach (var row in rows)
            {
                var reply = await _tools.AskAsync("delete", new { path = row.Path, recursive = row.IsDir });
                if (reply.Ok) continue;
                await ReloadAsync();
                Say($"{row.Name}: {Explain(reply.Error)}");
                return;
            }
            await ReloadAsync();
        }, danger: true);
    }

    private async Task ChangeAsync(string op, object args)
    {
        var reply = await _tools.AskAsync(op, args);
        await ReloadAsync();
        if (!reply.Ok) Say(Explain(reply.Error));
    }

    // ---- Copying --------------------------------------------------------

    private async void UploadBtn_Click(object sender, RoutedEventArgs e)
    {
        var dialog = new Microsoft.Win32.OpenFileDialog { Multiselect = true, Title = L10n.T("files.upload") };
        if (dialog.ShowDialog(this) == true) await UploadAsync(dialog.FileNames);
    }

    private void FilesList_DragOver(object sender, DragEventArgs e)
    {
        e.Effects = UploadBtn.IsEnabled && e.Data.GetDataPresent(DataFormats.FileDrop) ? DragDropEffects.Copy : DragDropEffects.None;
        e.Handled = true;
    }

    private async void FilesList_Drop(object sender, DragEventArgs e)
    {
        if (UploadBtn.IsEnabled && e.Data.GetData(DataFormats.FileDrop) is string[] paths) await UploadAsync(paths);
    }

    private async Task UploadAsync(IReadOnlyList<string> paths)
    {
        var folder = _folder!;
        var taken = folder.Entries.Select(e => e.Name).ToHashSet(StringComparer.OrdinalIgnoreCase);
        var doubles = paths.Select(p => Path.GetFileName(p)!).Where(taken.Contains).ToList();
        async Task Go()
        {
            List<Job> jobs;
            try { jobs = await Task.Run(() => paths.SelectMany(p => UploadJobs(p, folder.Path)).ToList()); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { Say(ex.Message); return; }
            await RunAsync(jobs);
            await ReloadAfterCopyAsync();
        }
        if (doubles.Count == 0) await Go();
        else Ask(doubles.Count == 1 ? L10n.F("files.ask_replace_one", doubles[0]) : L10n.F("files.ask_replace_many", doubles.Count),
            L10n.T("files.replace"), _ => Go());
    }

    private IEnumerable<Job> UploadJobs(string path, string remoteFolder)
    {
        if (File.Exists(path)) return new[] { new Job(path, Child(remoteFolder, Path.GetFileName(path)), true) };
        string root = Path.GetDirectoryName(Path.TrimEndingDirectorySeparator(path))!;
        var options = new EnumerationOptions { RecurseSubdirectories = true, AttributesToSkip = FileAttributes.ReparsePoint, MaxRecursionDepth = MaxFolderDepth };
        return Directory.EnumerateFiles(path, "*", options)
            .Select(file => new Job(file, Child(remoteFolder, Path.GetRelativePath(root, file).Replace("\\", _separator)), true));
    }

    private async void DownloadBtn_Click(object sender, RoutedEventArgs e) => await DownloadAsync(Selected);

    private async Task DownloadAsync(IReadOnlyList<FileRow> rows)
    {
        var dialog = new Microsoft.Win32.OpenFolderDialog { Title = L10n.T("files.download_where") };
        if (dialog.ShowDialog(this) != true) return;
        var jobs = new List<Job>();
        Say(L10n.T("files.loading"));
        foreach (var row in rows)
        {
            if (!IsPlainName(row.Name)) { Say(L10n.F("files.skipped_name", row.Name)); return; }
            string target = FreeName(dialog.FolderName, row.Name);
            if (!row.IsDir) { jobs.Add(new Job(row.Path, target, false)); continue; }
            if (await CollectAsync(row.Path, target, 0, jobs) is { } error) { Say(error); return; }
        }
        await RunAsync(jobs);
    }

    /// Lists a remote folder with everything in it. Returns the reason when something cannot be read.
    private async Task<string?> CollectAsync(string remote, string local, int depth, List<Job> jobs)
    {
        if (depth > MaxFolderDepth) return L10n.T("tools.failed");
        var reply = await _tools.AskAsync("list_dir", new { path = remote, show_hidden = true });
        if (Read<RemoteFolder>(reply) is not { } folder) return $"{Shown(remote)}: {Explain(reply.Error)}";
        try { Directory.CreateDirectory(local); }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { return ex.Message; }
        foreach (var entry in folder.Entries.Where(x => !x.IsSymlink))
        {
            // The names come from the other computer and must never lead out of the chosen folder.
            if (!IsPlainName(entry.Name)) return L10n.F("files.skipped_name", entry.Name);
            string target = Path.Combine(local, entry.Name);
            if (!entry.IsDir) jobs.Add(new Job(entry.Path, target, false));
            else if (await CollectAsync(entry.Path, target, depth + 1, jobs) is { } error) return error;
        }
        return null;
    }

    private static bool IsPlainName(string name)
        => name.Length > 0 && name.TrimEnd(' ', '.').Length == name.Length && name.IndexOfAny(Path.GetInvalidFileNameChars()) < 0;

    private static string FreeName(string folder, string name)
    {
        string path = Path.Combine(folder, name);
        for (int n = 2; File.Exists(path) || Directory.Exists(path); n++)
            path = Path.Combine(folder, $"{Path.GetFileNameWithoutExtension(name)} ({n}){Path.GetExtension(name)}");
        return path;
    }

    private async Task RunAsync(List<Job> jobs)
    {
        if (jobs.Count == 0 || _transfer != null) return;
        var cancel = _transfer = new CancellationTokenSource();
        UpdateButtons();
        ShowBar(TransferBar);
        string? error = null;
        int done = 0;
        try
        {
            foreach (var job in jobs)
            {
                string name = Path.GetFileName(job.Upload ? job.From : job.To);
                string label = jobs.Count == 1 ? name : L10n.F("files.progress_many", done + 1, jobs.Count, name);
                TransferText.Text = label;
                TransferProgress.Value = 0;
                var progress = new Progress<(ulong Done, ulong Total)>(p =>
                {
                    if (p.Total == 0) return;
                    TransferProgress.Value = (double)p.Done / p.Total;
                    TransferText.Text = $"{label}  {SizeText(p.Done)} / {SizeText(p.Total)}";
                });
                error = job.Upload
                    ? await _tools.UploadAsync(job.From, job.To, progress, cancel.Token)
                    : await _tools.DownloadAsync(job.From, job.To, progress, cancel.Token);
                if (error == null) { done++; continue; }
                if (error.Length > 0) error = $"{name}: {Explain(error)}";
                break;
            }
        }
        finally
        {
            _transfer = null;
            cancel.Dispose();
            ShowBar(StatusText);
            UpdateButtons();
        }
        Say(error switch
        {
            null => done == 1 ? L10n.F("files.done_one", Path.GetFileName(jobs[0].To)) : L10n.F("files.done_many", done),
            "" => L10n.F("files.cancelled", done, jobs.Count),
            _ => error
        });
    }

    private async Task ReloadAfterCopyAsync()
    {
        string result = StatusText.Text;
        await ReloadAsync();
        if (StatusText.Text.Length == 0) Say(result);
    }

    private void TransferCancel_Click(object sender, RoutedEventArgs e) => _transfer?.Cancel();
}
