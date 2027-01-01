namespace SelfRemote.Client;

using SelfRemote.Shared;

/// A computer that restarts comes back with a new number. This session dials it until it answers.
public sealed partial class RemotePeerSession
{
    private const int MinReturnDelayMs = 5_000;
    private const int MaxReturnDelayMs = 8_000;

    private string _returnNumber = "";
    private DateTime _returnUntilUtc;

    public bool IsReturning { get; private set; }
    public bool IsHelpProgram => _isHelpProgram;

    internal void ExpectReturn(string number)
    {
        _returnNumber = number;
        _returnUntilUtc = DateTime.UtcNow + AssistRules.ReturnTime;
    }

    /// From the overlay in the picture, the start page disconnects through the app.
    public void CancelReturn()
    {
        if (!IsReturning) return;
        Disconnect();
        OnStateMutated?.Invoke();
    }

    /// The computer is still there and says that it will not restart after all. True when it was expected to.
    internal bool CallOffReturn()
    {
        if (_returnNumber.Length == 0 || IsReturning) return false;
        ForgetReturn();
        return true;
    }

    private void ForgetReturn()
    {
        _returnNumber = "";
        IsReturning = false;
    }

    /// The line is gone. True when that was the restart, and the search for the computer has begun.
    private bool BeginReturn()
    {
        if (!HasActiveSession || _returnNumber.Length == 0) return false;
        if (!IsReturning)
        {
            // The restart was called off and the session simply ended much later.
            if (DateTime.UtcNow >= _returnUntilUtc)
            {
                ForgetReturn();
                return false;
            }
            IsReturning = true;
            _returnUntilUtc = DateTime.UtcNow + AssistRules.ReturnTime;
            Target = _returnNumber;
            CaptureResumeBundlesForReconnect();
        }
        WaitForReturn();
        return true;
    }

    /// True when this failed call belonged to the search and has been dealt with.
    private bool ContinueReturn(string rawReason, string reason)
    {
        if (!IsReturning) return false;
        if (rawReason.Contains("consent-denied", StringComparison.Ordinal))
            EndReturn(reason);
        else
            WaitForReturn();
        return true;
    }

    private void WaitForReturn()
    {
        if (EndReturnWhenLate()) return;
        string message = L10n.T("assist.restart_wait");
        PrepareProxiesForReconnect(message);
        foreach (var pw in _proxyWindows.Values) pw.ShowReturnCancel(true);
        IsAwaitingConsent = false;
        Phase = RemoteSessionPhase.Connecting;
        StatusMessage = message;
        ScheduleAutoReconnect(immediate: false);
    }

    private bool EndReturnWhenLate()
    {
        if (!IsReturning || DateTime.UtcNow < _returnUntilUtc) return false;
        EndReturn(L10n.T("assist.restart_gone"));
        return true;
    }

    private void EndReturn(string reason)
    {
        ForgetReturn();
        CancelAutoReconnect();
        HasActiveSession = false;
        _resumeBundleIdsOnReconnect.Clear();
        CleanupSessionWindows();
        ErrorMessage = reason;
        Phase = RemoteSessionPhase.Error;
    }

    private void FinishReturn()
    {
        if (!IsReturning) return;
        ForgetReturn();
        foreach (var pw in _proxyWindows.Values) pw.ShowReturnCancel(false);
    }
}
