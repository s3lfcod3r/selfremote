use super::*;
use crate::identity::DeviceIdentity;
use crate::protocol::pb::ControlEnvelope;
use crate::transport::{
    accept_iroh_session, connect_via_iroh, IncomingChannels, PeerSession,
};
use crate::wan::PinRateLimiter;

const SHORT: Duration = Duration::from_secs(5);
/// A Mac offers no command line, whatever the person allows.
const HAS_TERMINAL: bool = cfg!(any(target_os = "linux", target_os = "windows"));

/// Help program with the test root key, so that an admin can be certified.
fn helper() -> (DeviceIdentity, Arc<ConsentGate>) {
    let mut id = DeviceIdentity::for_help().unwrap();
    id.admin_root = DeviceIdentity::ephemeral("x").unwrap().admin_root;
    let gate = id.consent.clone().unwrap();
    (id, gate)
}

async fn endpoint(id: &DeviceIdentity) -> iroh::Endpoint {
    crate::transport::init_crypto();
    iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
        .secret_key(id.iroh_secret.clone())
        .alpns(vec![crate::wan::ALPN_SELFREMOTE.to_vec()])
        .relay_mode(iroh::RelayMode::Disabled)
        .bind()
        .await
        .unwrap()
}

type Side = (Arc<PeerSession>, IncomingChannels);
type Dial = (crate::error::Result<Side>, crate::error::Result<Side>);

struct Pair {
    gate: Arc<ConsentGate>,
    dial: tokio::task::JoinHandle<Dial>,
}

fn admin() -> DeviceIdentity {
    let id = DeviceIdentity::ephemeral("Admin").unwrap();
    assert!(id.is_admin_device(), "tests certify themselves");
    id
}

async fn dial(host_id: DeviceIdentity, gate: Arc<ConsentGate>) -> Pair {
    let (host_ep, client_id) = (endpoint(&host_id).await, admin());
    let client_ep = endpoint(&client_id).await;
    let addr = host_ep.addr();
    let dial = tokio::spawn(async move {
        let limiter = PinRateLimiter::default();
        let (host, client) = tokio::join!(
            accept_iroh_session(&host_ep, &host_id, &limiter),
            connect_via_iroh(&client_ep, &client_id, addr, ""),
        );
        // Endpoints must outlive the sessions.
        std::mem::forget((host_ep, client_ep));
        (host.map(|r| (r.0, r.1)), client.map(|r| (r.0, r.1)))
    });
    Pair { gate, dial }
}

async fn until(what: &str, check: impl Fn() -> bool) {
    let end = Instant::now() + SHORT;
    while !check() {
        assert!(Instant::now() < end, "never happened: {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn asked(pair: &Pair) -> u32 {
    until("the question", || pair.gate.status().phase == Phase::Asking).await;
    pair.gate.status().request_id
}

async fn connected(answer: Permission) -> (Arc<ConsentGate>, Side, Side) {
    let (id, gate) = helper();
    let pair = dial(id, gate).await;
    let request = asked(&pair).await;
    assert!(pair.gate.answer(request, Some(answer)));
    let (host, client) = pair.dial.await.unwrap();
    (pair.gate, host.unwrap(), client.unwrap())
}

fn env(payload: Payload) -> ControlEnvelope {
    ControlEnvelope { seq: 1, payload: Some(payload) }
}

fn list_files(req_id: u64) -> Payload {
    Payload::FsReq(pb::FsRequest {
        req_id,
        op: Some(pb::fs_request::Op::ListDir(Default::default())),
    })
}

fn open_terminal(term_id: u32) -> Payload {
    Payload::TermOpen(pb::TermOpenRequest { term_id, cols: 80, rows: 24, ..Default::default() })
}

fn click() -> Payload {
    Payload::MouseEvent(Default::default())
}

async fn reply(client: &mut Side, want: impl Fn(&Payload) -> bool) -> Payload {
    tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            let got = client.1.control_rx.recv().await.expect("session ended");
            if let Some(p) = got.payload.filter(|p| want(p)) {
                return p;
            }
        }
    })
    .await
    .expect("no reply")
}

async fn files_work(client: &mut Side, id: u64) -> bool {
    client.0.send_control(&env(list_files(id))).await.unwrap();
    match reply(client, |p| matches!(p, Payload::FsResp(_))).await {
        Payload::FsResp(r) => r.ok,
        _ => unreachable!(),
    }
}

async fn terminal_works(client: &mut Side, id: u32) -> bool {
    client.0.send_control(&env(open_terminal(id))).await.unwrap();
    match reply(client, |p| matches!(p, Payload::TermOpenResp(_))).await {
        Payload::TermOpenResp(r) => r.ok,
        _ => unreachable!(),
    }
}

/// What reaches the program that moves the mouse. The ping marks the end.
async fn arrives(client: &Side, host: &mut Side, payload: Payload) -> bool {
    client.0.send_control(&env(payload)).await.unwrap();
    client.0.send_control(&env(Payload::Ping(Default::default()))).await.unwrap();
    let first = tokio::time::timeout(SHORT, host.1.control_rx.recv()).await.unwrap().unwrap();
    if matches!(first.payload, Some(Payload::Ping(_))) {
        return false;
    }
    tokio::time::timeout(SHORT, host.1.control_rx.recv()).await.unwrap().unwrap();
    true
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_gets_in_before_the_person_agrees() {
    let (id, gate) = helper();
    let pair = dial(id, gate).await;
    asked(&pair).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!pair.dial.is_finished(), "a session exists without permission");
    assert!(!pair.gate.has_control());
    pair.dial.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_no_reaches_the_admin_and_uses_up_the_number() {
    let (id, gate) = helper();
    let pair = dial(id.clone(), gate).await;
    let request = asked(&pair).await;
    assert!(pair.gate.answer(request, None));
    let (host, client) = pair.dial.await.unwrap();
    assert!(host.is_err());
    assert_eq!(rejection(client), CONSENT_DENIED);
    assert_eq!(pair.gate.status().phase, Phase::Over);
    // The same number does not even ask again.
    let again = dial(id, pair.gate).await;
    assert_eq!(rejection(again.dial.await.unwrap().1), CONSENT_DENIED);
}

fn rejection(client: crate::error::Result<Side>) -> String {
    match client {
        Err(crate::error::SelfRemoteError::PairingRejected(reason)) => reason,
        Err(other) => panic!("expected a refusal, got {other:?}"),
        Ok(_) => panic!("got in"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn no_answer_is_a_no() {
    let (id, gate) = helper();
    gate.set_wait(Duration::from_millis(300));
    let pair = dial(id, gate).await;
    assert_eq!(rejection(pair.dial.await.unwrap().1), CONSENT_TIMEOUT);
    assert_eq!(pair.gate.status().phase, Phase::Ready);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_late_click_does_not_allow_somebody_else() {
    let gate = ConsentGate::new();
    gate.set_wait(Duration::from_millis(50));
    assert!(gate.ask("a", std::future::pending()).await.is_err());
    let old = gate.status().request_id;
    gate.set_wait(SHORT);
    let waiting = Arc::clone(&gate);
    let second = tokio::spawn(async move { waiting.ask("a", std::future::pending()).await });
    until("the second question", || gate.status().phase == Phase::Asking).await;
    assert!(!gate.answer(old, Some(Permission::Control)));
    assert_eq!(gate.status().phase, Phase::Asking);
    assert!(gate.ask("a", std::future::pending()).await.is_err_and(|e| e == CONSENT_BUSY));
    // The admin gives up: the question disappears again.
    second.abort();
    until("an empty screen", || gate.status().phase == Phase::Ready).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_test_is_refused_without_a_question() {
    let (id, gate) = helper();
    let (host_ep, client_id) = (endpoint(&id).await, admin());
    let client_ep = endpoint(&client_id).await;
    let addr = host_ep.addr();
    let limiter = PinRateLimiter::default();
    let test = async {
        crate::transport::dial_iroh_with_progress(&client_ep, addr, |_| {})
            .await
            .unwrap()
            .handshake_with_options(&client_id, "", true)
            .await
            .map(|r| (r.0, r.1))
    };
    let (host, client) = tokio::join!(accept_iroh_session(&host_ep, &id, &limiter), test);
    assert!(host.is_err());
    assert_eq!(rejection(client), CONSENT_DENIED);
    assert_eq!(gate.status().request_id, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_waiting_admin_is_told() {
    let (id, gate) = helper();
    let (host_ep, client_id) = (endpoint(&id).await, admin());
    let client_ep = endpoint(&client_id).await;
    let addr = host_ep.addr();
    let told = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let tell = Arc::clone(&told);
    let host = tokio::spawn(async move {
        let _ = accept_iroh_session(&host_ep, &id, &PinRateLimiter::default()).await;
    });
    // The app keeps its endpoint too, which is what delivers the goodbye.
    let dialing = client_ep.clone();
    let client = tokio::spawn(async move {
        let pending = crate::transport::dial_iroh_with_progress(&dialing, addr, |_| {}).await;
        let pending = pending.unwrap().on_waiting(move || tell.store(true, Ordering::SeqCst));
        let _ = pending.handshake(&client_id, "").await;
    });
    until("the notice", || told.load(Ordering::SeqCst)).await;
    // Giving up takes the question off the screen.
    client.abort();
    until("an empty screen", || gate.status().phase == Phase::Ready).await;
    host.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn watching_only_shows_the_screen() {
    let (gate, mut host, mut client) = connected(Permission::View).await;
    for payload in [
        click(),
        Payload::ScrollEvent(Default::default()),
        Payload::KeyEvent(Default::default()),
        Payload::TextCommit(Default::default()),
        Payload::ClipboardSync(Default::default()),
        Payload::FileDrop(Default::default()),
        Payload::AppAction(Default::default()),
        Payload::ResizeWindow(Default::default()),
        Payload::FocusWindow(Default::default()),
        Payload::MobileViewport(Default::default()),
        Payload::HostScreenPowerReq(Default::default()),
        Payload::StartSession(pb::StartSessionRequest {
            bundle_id: "exe:C:\\Windows\\notepad.exe".into(),
            ..Default::default()
        }),
    ] {
        let name = format!("{payload:?}");
        assert!(!arrives(&client, &mut host, payload).await, "got through: {name}");
    }
    let desktop = pb::StartSessionRequest { bundle_id: FULL_DESKTOP.into(), ..Default::default() };
    assert!(arrives(&client, &mut host, Payload::StartSession(desktop)).await);
    // Talking is no access.
    assert!(arrives(&client, &mut host, Payload::Voice(Default::default())).await);
    assert!(!files_work(&mut client, 1).await);
    assert!(!terminal_works(&mut client, 1).await);
    let secret = std::env::temp_dir().join(format!("selfremote-{}.txt", std::process::id()));
    std::fs::write(&secret, "x").unwrap();
    let target = secret.with_extension("up");
    let _ = client
        .0
        .send_file_transfer_upload("up-1".into(), secret.clone(), target.display().to_string(), 0)
        .await;
    client.0.send_file_blob(0, 0.0, 0.0, "consent-blob".into(), "a.txt".into(), secret.clone()).await.ok();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!target.exists(), "a file was written");
    let inbox = crate::identity::default_cache_dir().join("selfremote-inbox").join("consent-blob");
    assert!(!inbox.exists(), "a dropped file was written");
    let _ = std::fs::remove_file(secret);
    let status = gate.status();
    assert!(!status.files_open && !status.terminal_open && !status.control);
    assert!(!gate.allows_outbound(&Payload::ClipboardSync(Default::default())));
}

#[tokio::test(flavor = "multi_thread")]
async fn control_can_be_taken_back_and_given_again() {
    let (gate, mut host, mut client) = connected(Permission::Control).await;
    assert!(arrives(&client, &mut host, click()).await);
    // The screen of the person stays on in any case.
    assert!(!arrives(&client, &mut host, Payload::HostScreenPowerReq(Default::default())).await);
    allow_tool(&gate, &mut client, Tool::Files).await;
    allow_tool(&gate, &mut client, Tool::Terminal).await;
    assert!(files_work(&mut client, 1).await);
    assert!(gate.status().files_open);
    assert_eq!(terminal_works(&mut client, 7).await, HAS_TERMINAL);
    assert_eq!(gate.status().terminal_open, HAS_TERMINAL);

    assert!(gate.set_control(false));
    assert!(!gate.status().terminal_open && !gate.status().files_open);
    assert!(!arrives(&client, &mut host, click()).await);
    assert!(!files_work(&mut client, 2).await);
    assert!(!terminal_works(&mut client, 8).await);

    assert!(gate.set_control(true));
    assert!(arrives(&client, &mut host, click()).await);
    // The old permissions are gone, each needs a new yes.
    assert!(!files_work(&mut client, 3).await);
    assert!(!terminal_works(&mut client, 9).await);
    assert_eq!(gate.status().question, Some(Tool::Files));
}

/// Lets the admin ask for `tool` and the person say yes.
async fn allow_tool(gate: &Arc<ConsentGate>, client: &mut Side, tool: Tool) {
    let works = match tool {
        Tool::Files => files_work(client, 90).await,
        Tool::Terminal => terminal_works(client, 90).await,
        other => panic!("{other:?} is a matter of the app"),
    };
    assert!(!works, "open without a question");
    assert_eq!(gate.status().question, Some(tool));
    assert!(gate.set_tool(tool, true));
}

async fn files_error(client: &mut Side) -> String {
    client.0.send_control(&env(list_files(70))).await.unwrap();
    match reply(client, |p| matches!(p, Payload::FsResp(_))).await {
        Payload::FsResp(r) => r.error,
        _ => unreachable!(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn control_alone_opens_neither_files_nor_terminal() {
    let (gate, mut host, mut client) = connected(Permission::Control).await;
    assert_eq!(files_error(&mut client).await, AWAITING_CONSENT);
    // Nobody can click the button from afar while the question is open.
    let start = pb::StartSessionRequest { bundle_id: "exe:cmd.exe".into(), ..Default::default() };
    for payload in [click(), Payload::KeyEvent(Default::default()), Payload::TextCommit(Default::default()),
        Payload::ClipboardSync(Default::default()), Payload::AppAction(Default::default()), Payload::StartSession(start)] {
        assert!(!arrives(&client, &mut host, payload).await);
    }
    // One permission is not the other, and a yes needs its question.
    assert!(!gate.set_tool(Tool::Terminal, true));
    assert!(!terminal_works(&mut client, 1).await);
    assert!(gate.set_tool(Tool::Files, true));
    assert!(files_work(&mut client, 2).await);
    assert!(arrives(&client, &mut host, click()).await);
    assert!(!gate.status().terminal_allowed && gate.status().question.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_no_nobody_is_asked_again_at_once() {
    let (gate, mut host, mut client) = connected(Permission::Control).await;
    assert_eq!(files_error(&mut client).await, AWAITING_CONSENT);
    assert!(gate.set_tool(Tool::Files, false));
    assert_eq!(files_error(&mut client).await, CONSENT_DENIED);
    assert!(gate.status().question.is_none() && !gate.set_tool(Tool::Files, true));
    assert!(arrives(&client, &mut host, click()).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_cannot_be_dropped_without_a_permission() {
    let (gate, _host, client) = connected(Permission::Control).await;
    let file = std::env::temp_dir().join(format!("selfremote-drop-{}.txt", std::process::id()));
    std::fs::write(&file, "x").unwrap();
    client.0.send_file_blob(0, 0.0, 0.0, "drop-blob".into(), "a.txt".into(), file.clone()).await.ok();
    until("the question", || gate.status().question == Some(Tool::Files)).await;
    assert!(!crate::identity::default_cache_dir().join("selfremote-inbox").join("drop-blob").exists());
    let target = file.with_extension("up");
    let _ = client.0.send_file_transfer_upload("up-2".into(), file.clone(), target.display().to_string(), 0).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(!target.exists());
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_helped_computer_cannot_write_files_on_the_other_side() {
    let (_gate, host, _client) = connected(Permission::Control).await;
    let file = std::env::temp_dir().join(format!("selfremote-back-{}.txt", std::process::id()));
    std::fs::write(&file, "x").unwrap();
    let target = file.with_extension("planted");
    let _ = host.0.send_file_transfer_upload("back-1".into(), file.clone(), target.display().to_string(), 0).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!target.exists());
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_permission_ends_without_the_other() {
    let (gate, mut host, mut client) = connected(Permission::Control).await;
    allow_tool(&gate, &mut client, Tool::Files).await;
    allow_tool(&gate, &mut client, Tool::Terminal).await;
    assert_eq!(terminal_works(&mut client, 5).await, HAS_TERMINAL);
    let running = gate.begin_transfer("one-ends").unwrap();
    assert!(gate.set_tool(Tool::Files, false));
    assert!(crate::transport::is_blob_cancelled("one-ends"));
    drop(running);
    assert!(!files_work(&mut client, 6).await && gate.status().terminal_open == HAS_TERMINAL);
    assert!(gate.set_tool(Tool::Terminal, false));
    until("a closed terminal", || !gate.status().terminal_open).await;
    if HAS_TERMINAL {
        // Otherwise the window of the person who helps would look as if it still worked.
        reply(&mut client, |p| matches!(p, Payload::TermClose(end) if end.term_id == 5)).await;
    }
    assert!(!terminal_works(&mut client, 7).await);
    assert!(arrives(&client, &mut host, click()).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_with_its_own_files_gets_the_requests_and_the_core_reads_nothing() {
    let (gate, mut host, mut client) = connected(Permission::Control).await;
    gate.leave_files_to_app();
    allow_tool(&gate, &mut client, Tool::Files).await;
    client.0.send_control(&env(list_files(3))).await.unwrap();
    let got = tokio::time::timeout(SHORT, host.1.control_rx.recv()).await.unwrap().unwrap();
    assert!(matches!(got.payload, Some(Payload::FsReq(r)) if r.req_id == 3));

    let source = std::env::temp_dir().join(format!("selfremote-app-{}.txt", std::process::id()));
    std::fs::write(&source, "hello").unwrap();
    let outside = source.with_extension("outside");
    client.0.send_file_transfer_upload("app-1".into(), source.clone(), outside.display().to_string(), 0).await
        .unwrap_or_else(|e| {
            let inbox = crate::identity::default_cache_dir().join("selfremote-inbox");
            panic!("{e}; {} can be made: {:?}", inbox.display(), std::fs::create_dir_all(&inbox));
        });
    let arrived = loop {
        let next = tokio::time::timeout(SHORT, host.1.control_rx.recv()).await.unwrap().unwrap();
        if let Some(Payload::FileTransferProgress(p)) = next.payload {
            if p.state == 0 {
                break p;
            }
        }
    };
    assert!(!outside.exists() && arrived.remote_path == outside.display().to_string());
    assert_eq!(std::fs::read(&arrived.filename).unwrap(), b"hello");

    let file = std::fs::File::open(&source).unwrap();
    host.0.send_opened_file(&gate, 4, "app-2".into(), "/a/b.txt".into(), file, 0).await.unwrap();
    match reply(&mut client, |p| matches!(p, Payload::FsResp(_))).await {
        Payload::FsResp(r) => assert!(r.ok && r.req_id == 4),
        _ => unreachable!(),
    }
    gate.set_tool(Tool::Files, false);
    let file = std::fs::File::open(&source).unwrap();
    assert!(host.0.send_opened_file(&gate, 5, "app-3".into(), "/a/b.txt".into(), file, 0).await.is_err());
    let _ = std::fs::remove_dir_all(std::path::Path::new(&arrived.filename).parent().unwrap());
    let _ = std::fs::remove_file(source);
}

#[tokio::test(flavor = "multi_thread")]
async fn taking_control_back_stops_a_running_transfer() {
    let (gate, _host, mut client) = connected(Permission::Control).await;
    allow_tool(&gate, &mut client, Tool::Files).await;
    let transfer = gate.begin_transfer("running").unwrap();
    assert!(gate.status().files_open);
    gate.set_control(false);
    assert!(crate::transport::is_blob_cancelled("running"));
    drop(transfer);
    assert!(gate.begin_transfer("next").is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_end_of_the_session_is_final() {
    let (gate, _host, client) = connected(Permission::Control).await;
    assert_eq!(gate.status().phase, Phase::Running);
    client.0.close();
    until("the end", || gate.status().phase == Phase::Over).await;
    assert!(!gate.has_control());
    assert!(!gate.set_control(true));
    assert!(gate.ask("a", std::future::pending()).await.is_err());
}

#[test]
fn every_start_has_its_own_number_and_no_admin_rights() {
    let (a, b) = (DeviceIdentity::for_help().unwrap(), DeviceIdentity::for_help().unwrap());
    assert_ne!(a.device_code, b.device_code);
    assert!(a.admin_cert.is_empty() && !a.is_admin_device());
    assert!(a.config_path.as_os_str().is_empty(), "nothing may be written to disk");
    assert_eq!(a.admin_root, DeviceIdentity::for_help().unwrap().admin_root);
}

#[test]
fn a_device_without_a_host_name_shows_the_name_it_was_given() {
    crate::identity::set_help_device_name("  Tablet  ");
    let named = DeviceIdentity::for_help().unwrap().device_name;
    crate::identity::set_help_device_name("");
    assert_eq!(named, "Tablet");
    assert!(!DeviceIdentity::for_help().unwrap().device_name.is_empty());
}

/// An allowed session of the device "a".
async fn allowed(gate: &Arc<ConsentGate>, permission: Permission) -> Grant {
    let asking = Arc::clone(gate);
    let ask = tokio::spawn(async move { asking.ask("a", std::future::pending()).await });
    until("the question", || gate.status().phase == Phase::Asking).await;
    assert!(gate.resume("a").is_none(), "nobody has agreed yet");
    assert!(gate.answer(gate.status().request_id, Some(permission)));
    ask.await.unwrap().map_err(|_| "refused").unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_broken_line_only_the_same_device_comes_back() {
    let gate = ConsentGate::new();
    allowed(&gate, Permission::Control).await.interrupt();
    let status = gate.status();
    assert!(status.interrupted && status.phase == Phase::Running && status.control);
    assert!(gate.resume("b").is_none() && gate.resume("").is_none());
    assert_eq!(gate.ask("b", std::future::pending()).await.err(), Some(CONSENT_DENIED));

    let again = gate.resume("a").unwrap();
    assert!(again.permission == Permission::Control && !gate.status().interrupted);
    drop(again);
    assert_eq!(gate.status().phase, Phase::Over);
    assert!(gate.resume("a").is_none(), "a goodbye is final");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_the_person_takes_back_meanwhile_stays_taken_back() {
    let gate = ConsentGate::new();
    allowed(&gate, Permission::Control).await.interrupt();
    assert!(gate.set_control(false));
    assert_eq!(gate.resume("a").unwrap().permission, Permission::View);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_line_does_not_wait_forever() {
    let gate = ConsentGate::new();
    gate.set_resume_wait(Duration::from_millis(80));
    allowed(&gate, Permission::Control).await.interrupt();
    until("the end", || gate.status().phase == Phase::Over).await;
    assert!(!gate.has_control() && gate.resume("a").is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_old_line_cannot_end_the_new_one() {
    let gate = ConsentGate::new();
    let old = allowed(&gate, Permission::View).await;
    let new = gate.resume("a").unwrap();
    drop(old);
    assert_eq!(gate.status().phase, Phase::Running);
    new.interrupt();
    let (late, newest) = (gate.resume("a").unwrap(), gate.resume("a").unwrap());
    late.interrupt();
    assert!(!gate.status().interrupted);
    drop(newest);
    assert_eq!(gate.status().phase, Phase::Over);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_admin_can_tell_a_goodbye_from_a_broken_line() {
    let (_gate, host, mut client) = connected(Permission::Control).await;
    assert!(!client.0.said_goodbye());
    host.0.close();
    tokio::time::timeout(Duration::from_secs(10), async { while client.1.control_rx.recv().await.is_some() {} })
        .await
        .expect("the session goes on");
    assert!(client.0.said_goodbye(), "the goodbye is not seen");
    assert!(!host.0.said_goodbye(), "only the other side can say it");
}

fn assist(kind: Kind) -> Payload {
    Payload::Assist(pb::Assist { kind: Some(kind) })
}

/// Asks for something and returns what the core answers on its own: 0 waiting, 1 denied, 2 busy, 5 unsupported.
async fn ask(client: &mut Side, what: pb::AssistWhat) -> u32 {
    client.0.send_control(&env(assist(Kind::Ask(what as i32)))).await.unwrap();
    match reply(client, |p| matches!(p, Payload::Assist(a) if matches!(a.kind, Some(Kind::Answer(_))))).await {
        Payload::Assist(pb::Assist { kind: Some(Kind::Answer(answer)) }) => {
            assert_eq!(answer.what, what as i32);
            answer.outcome
        }
        _ => unreachable!(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn restart_rights_and_facts_each_have_their_own_question() {
    let (gate, mut host, mut client) = connected(Permission::Control).await;
    // A question the app cannot show would only stand in the way.
    assert_eq!(ask(&mut client, pb::AssistWhat::Restart).await, 5);
    assert!(gate.status().question.is_none());

    gate.offer(&[Tool::Info, Tool::Restart, Tool::Elevate]);
    assert_eq!(ask(&mut client, pb::AssistWhat::Elevate).await, 0);
    assert_eq!(gate.status().question, Some(Tool::Elevate));
    assert_eq!(ask(&mut client, pb::AssistWhat::Info).await, 2);
    assert!(!arrives(&client, &mut host, click()).await);
    assert!(!gate.set_tool(Tool::Restart, true) && gate.set_tool(Tool::Elevate, true));
    assert!(gate.status().elevate_allowed && !gate.status().info_allowed);
    // From now on the app decides.
    assert!(arrives(&client, &mut host, assist(Kind::Ask(pb::AssistWhat::Elevate as i32))).await);

    // One yes is one restart.
    for _ in 0..2 {
        assert_eq!(ask(&mut client, pb::AssistWhat::Restart).await, 0);
        assert!(gate.set_tool(Tool::Restart, true));
    }
    assert_eq!(ask(&mut client, pb::AssistWhat::Restart).await, 0);
    assert!(gate.set_tool(Tool::Restart, false));
    assert_eq!(ask(&mut client, pb::AssistWhat::Restart).await, 1);

    gate.set_control(false);
    assert!(!gate.status().elevate_allowed);
    assert_eq!(ask(&mut client, pb::AssistWhat::Elevate).await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn watching_allows_chat_and_drawing_but_no_question_is_covered() {
    let (gate, mut host, mut client) = connected(Permission::View).await;
    gate.offer(&[Tool::Info, Tool::Restart]);
    let stroke = || assist(Kind::Stroke(pb::AssistStroke { points: vec![0.5, 0.5], ..Default::default() }));
    for payload in [stroke(), assist(Kind::Text("Hallo".into())), assist(Kind::Screen(2)),
        assist(Kind::Ask(pb::AssistWhat::Host as i32))] {
        assert!(arrives(&client, &mut host, payload).await);
    }
    // Only the helped side says what it offers and what the person decided.
    for payload in [assist(Kind::Host(Default::default())), assist(Kind::Answer(Default::default()))] {
        assert!(!arrives(&client, &mut host, payload).await);
    }
    assert_eq!(ask(&mut client, pb::AssistWhat::Restart).await, 1);
    assert_eq!(ask(&mut client, pb::AssistWhat::Info).await, 0);
    assert!(!arrives(&client, &mut host, stroke()).await);
    assert!(arrives(&client, &mut host, assist(Kind::Text("noch da?".into()))).await);
    assert!(gate.set_tool(Tool::Info, true) && gate.status().info_allowed);
    assert!(arrives(&client, &mut host, stroke()).await);
}

#[test]
fn the_number_after_a_restart_is_known_before() {
    let (secret, number) = DeviceIdentity::prepare_return();
    let back = DeviceIdentity::for_return(&secret).unwrap();
    assert_eq!(back.device_code, number);
    assert!(back.consent.is_some() && !back.is_admin_device());
    assert_ne!(DeviceIdentity::prepare_return().1, number);
    assert!(DeviceIdentity::for_return("no key").is_none());
}
