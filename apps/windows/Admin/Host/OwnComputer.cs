using SelfRemote.Shared;

namespace SelfRemote.Host;

/// <summary>
/// Choice of a screen and facts for one's own computer with lasting access. Nobody sits in front of it, so
/// there is nobody to ask, to write to or to draw for. Runs on one thread, given by the caller.
/// </summary>
internal sealed class OwnComputer(SelfRemoteBridge bridge, MultiWindowCaptureManager capture, InputInjector input)
{
    public void SendHost() => bridge.SendAssist(new AssistMessage
    {
        Kind = AssistMessage.Host, CanChat = false, CanDraw = false, CanInfo = true, CanRestart = false, CanElevate = false, IsElevated = false,
        Screens = ScreenArea.Describe(), Screen = capture.Screen.Id, WakeMacs = ComputerFacts.WakeAddresses()
    });

    public void Connected()
    {
        Show(ScreenArea.Find(capture.Screen.Id));
        SendHost();
    }

    public void Handle(AssistMessage? message)
    {
        switch (message?.Kind)
        {
            case AssistMessage.ShowScreen when message.Id is { } id:
                Show(ScreenArea.Find(id));
                SendHost();
                break;
            case AssistMessage.Ask when message.What == AssistWhat.Host:
                Connected();
                break;
            case AssistMessage.Ask when message.What == AssistWhat.Info:
                bridge.SendAssist(new AssistMessage { Kind = AssistMessage.Answer, What = AssistWhat.Info, Outcome = AssistOutcome.Done, Facts = ComputerFacts.Collect() });
                break;
            case AssistMessage.Ask when message.What is { } other:
                bridge.SendAssist(AssistMessage.AnswerTo(other, AssistOutcome.Unsupported));
                break;
        }
    }

    private void Show(ScreenArea screen)
    {
        input.Screen = screen;
        capture.ShowScreen(screen);
    }
}
