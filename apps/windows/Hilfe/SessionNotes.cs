using SelfRemote.Shared;

namespace SelfRemote.Hilfe;

/// Writes down what changed between two pages of the window. The number itself never goes in.
internal static class SessionNotes
{
    public static void Changed(HelpScreen? before, HelpScreen now)
    {
        if (before?.View != now.View) NoteView(before, now);
        if (now.View != HelpView.Running) return;
        var last = before is { View: HelpView.Running } ? before : new HelpScreen(HelpView.Running, Control: now.Control);
        Switched(last.Control, now.Control, LogWord.ControlOn, LogWord.ControlOff);
        Switched(last.FilesAllowed, now.FilesAllowed, LogWord.FilesOn, LogWord.FilesOff);
        Switched(last.TerminalAllowed, now.TerminalAllowed, LogWord.TerminalOn, LogWord.TerminalOff);
        Switched(last.Rights == RightsState.On, now.Rights == RightsState.On, LogWord.RightsOn, LogWord.RightsOff);
        if (!last.InfoAllowed && now.InfoAllowed) SessionLog.Shared.Note(LogWord.InfoOn);
        Switched(last.Interrupted, now.Interrupted, LogWord.Interrupted, LogWord.Resumed);
        if (last.Question != now.Question && now.Question != HelpTool.None)
            SessionLog.Shared.Note(now.Question switch
            {
                HelpTool.Files => LogWord.FilesAsked,
                HelpTool.Terminal => LogWord.TerminalAsked,
                HelpTool.Info => LogWord.InfoAsked,
                HelpTool.Restart => LogWord.RestartAsked,
                _ => LogWord.RightsAsked
            });
        if (last.Voice == now.Voice) return;
        if (now.Voice == VoiceState.Missing) SessionLog.Shared.Note(LogWord.MicrophoneMissing);
        else Switched(last.Voice == VoiceState.On, now.Voice == VoiceState.On, LogWord.MicrophoneOn, LogWord.MicrophoneOff);
    }

    private static void NoteView(HelpScreen? before, HelpScreen now)
        => SessionLog.Shared.Note(now.View switch
        {
            HelpView.Connecting => LogWord.Connecting,
            HelpView.Ready => LogWord.ServerReachable,
            HelpView.Asking => LogWord.Asked,
            HelpView.Running => now.Control ? LogWord.AnsweredControl : LogWord.AnsweredView,
            HelpView.Declined => LogWord.AnsweredNo,
            HelpView.Refused => LogWord.ServerRefused,
            HelpView.Offline => LogWord.ServerOffline,
            _ => LogWord.Ended
        }, before is { View: HelpView.Running } ? new[] { (LogNumber.Seconds, (long)before.Elapsed.TotalSeconds) } : []);

    private static void Switched(bool before, bool now, LogWord on, LogWord off)
    {
        if (before != now) SessionLog.Shared.Note(now ? on : off);
    }
}
