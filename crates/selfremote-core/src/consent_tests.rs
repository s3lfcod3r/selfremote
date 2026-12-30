use super::*;
use crate::identity::DeviceIdentity;
use crate::protocol::pb::ControlEnvelope;
use crate::transport::{
    accept_iroh_session, connect_via_iroh, IncomingChannels, PeerSession,
};
use crate::wan::PinRateLimiter;

const SHORT: Duration = Duration::from_secs(5);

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
    assert!(files_work(&mut client, 1).await);
    assert!(gate.status().files_open);
    assert!(terminal_works(&mut client, 7).await);
    assert!(gate.status().terminal_open);

    assert!(gate.set_control(false));
    assert!(!gate.status().terminal_open && !gate.status().files_open);
    assert!(!arrives(&client, &mut host, click()).await);
    assert!(!files_work(&mut client, 2).await);
    assert!(!terminal_works(&mut client, 8).await);

    assert!(gate.set_control(true));
    assert!(arrives(&client, &mut host, click()).await);
    assert!(files_work(&mut client, 3).await);
    assert!(terminal_works(&mut client, 9).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn taking_control_back_stops_a_running_transfer() {
    let (gate, _host, _client) = connected(Permission::Control).await;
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
