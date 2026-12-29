use super::*;
use telei::session::Peer;

fn peer(id: u64, permission: Permission) -> Peer {
    let (access, _) = tokio::sync::watch::channel(permission);
    Peer {
        id,
        name: format!("Visitante {id}"),
        fingerprint: format!("ABC{id}"),
        request: false,
        link: String::new(),
        report: Default::default(),
        access,
    }
}

pub(super) fn room() -> (Bridge, Model) {
    let mut m = Model::demo();
    let mut b = Bridge::default();
    b.configure(&mut m);
    m.voice = true;
    m.act(Action::Go(Page::Call));
    (b, m)
}

fn screen(ctx: &Context, id: u64) -> (Screen, Arc<Live>) {
    let live = Live::new(ctx, vec![]);
    (
        Screen::new(id, format!("rota-{id}"), Some(live.clone())),
        live,
    )
}

#[test]
fn host_confirms_and_revokes_by_identity() {
    let ctx = Context::default();
    let (mut b, mut m) = room();
    m.act(Action::Publish);
    let live = Live::new(&ctx, b.channels(&m.studio));
    b.session = Some(Session {
        role: Role::Host,
        live: live.clone(),
    });
    live.room
        .lock()
        .unwrap()
        .peers
        .push(peer(50, Permission::Allowed(Grant::default())));
    {
        let mut room = live.room.lock().unwrap();
        room.decide(
            50,
            Permission::Allowed(Grant {
                mouse: true,
                keys: true,
                epoch: 0,
            }),
        );
        assert!(room.controller().is_none());
        room.peers[0].request = true;
        room.decide(50, Permission::Allowed(Grant::default()));
        assert!(!room.peers[0].request && !room.peers[0].rights().any());
        room.peers[0].request = true;
    }
    b.poll(&ctx, &mut m);
    assert_eq!(m.access[0], Access::Watching(Rights::default()));
    b.dispatch(&ctx, &mut m, Action::Open(Panel::Access(0)));
    b.dispatch(&ctx, &mut m, Action::Mouse);
    b.dispatch(&ctx, &mut m, Action::Apply(0));
    let controller = live.room.lock().unwrap().controller();
    assert_eq!(controller, Some(50));
    live.room
        .lock()
        .unwrap()
        .peers
        .push(peer(52, Permission::Allowed(Grant::default())));
    live.room.lock().unwrap().peers[1].request = true;
    b.poll(&ctx, &mut m);
    assert_eq!(m.access[1], Access::Watching(Rights::default()));
    b.dispatch(&ctx, &mut m, Action::Open(Panel::Access(1)));
    b.dispatch(&ctx, &mut m, Action::Keyboard);
    b.dispatch(&ctx, &mut m, Action::Apply(1));
    assert!(!m.error.is_empty());
    {
        let mut room = live.room.lock().unwrap();
        assert_eq!(room.controller(), Some(50));
        assert!(!room.peers[1].rights().any());
        room.remove(52);
    }
    b.poll(&ctx, &mut m);
    b.dispatch(&ctx, &mut m, Action::Revoke);
    let controller = live.room.lock().unwrap().controller();
    assert_eq!(controller, None);
    b.dispatch(&ctx, &mut m, Action::Open(Panel::Access(0)));
    b.dispatch(&ctx, &mut m, Action::Keyboard);
    {
        let mut room = live.room.lock().unwrap();
        room.remove(50);
        room.peers
            .push(peer(51, Permission::Allowed(Grant::default())));
    }
    b.poll(&ctx, &mut m);
    assert_eq!(m.panel, Some(Panel::Controls));
    b.dispatch(&ctx, &mut m, Action::Apply(0));
    let controller = live.room.lock().unwrap().controller();
    assert_eq!(controller, None);
    b.dispatch(&ctx, &mut m, Action::Track(0));
    b.dispatch(&ctx, &mut m, Action::Gain(0, 42));
    let track = live.tracks.lock().unwrap()[0].clone();
    assert!(track.on && track.gain == 42 && track.source == Source::System);
    b.dispatch(&ctx, &mut m, Action::Stop);
    assert!(live.done() && !b.active() && m.live.is_none());
    assert!(m.studio.tracks.iter().all(|t| !t.on));
    assert_eq!(m.studio.tracks[0].gain, 42);
}

#[test]
fn a_request_choice_never_follows_a_reused_slot() {
    let ctx = Context::default();
    let (mut b, mut m) = room();
    m.act(Action::Publish);
    let live = Live::new(&ctx, b.channels(&m.studio));
    b.session = Some(Session {
        role: Role::Host,
        live: live.clone(),
    });
    let mut first = peer(1, Permission::ViewOnly);
    first.request = true;
    let (access, _) = tokio::sync::watch::channel(Permission::Allowed(Grant::default()));
    first.access = access;
    live.room.lock().unwrap().peers.push(first);
    b.poll(&ctx, &mut m);
    // A click already on its way when the card appears is not an answer.
    assert!(!b.ask.as_ref().unwrap().armed());
    b.ask.as_mut().unwrap().since -= Duration::from_secs(2);
    b.poll(&ctx, &mut m);
    assert!(b.ask.as_ref().unwrap().armed());
    live.room.lock().unwrap().peers[0].id = 2;
    b.poll(&ctx, &mut m);
    let ask = b.ask.clone().unwrap();
    assert!(ask.id == 2 && !ask.armed());
    let all = Rights {
        mouse: true,
        keys: true,
    };
    b.answer(&mut m, 1, all);
    assert!(b.ask.is_some() && live.room.lock().unwrap().controller().is_none());
    // An answer that arrives after the person left changes nothing.
    live.room.lock().unwrap().peers[0].id = 3;
    b.answer(&mut m, 2, all);
    assert!(live.room.lock().unwrap().controller().is_none());
    b.poll(&ctx, &mut m);
    b.answer(&mut m, 3, Rights { keys: false, ..all });
    let rights = live.room.lock().unwrap().peers[0].rights();
    assert!(rights.mouse && !rights.keys);
    b.poll(&ctx, &mut m);
    assert!(b.ask.is_none());
}

#[test]
fn viewer_waits_for_grant_and_resets_input_on_pause() {
    let ctx = Context::default();
    let (mut b, mut m) = room();
    let (s, live) = screen(&ctx, 7);
    b.screens.push(s);
    m.tune(vec![7]);
    m.act(Action::Watch(7));
    // Joining gives video but no input rights.
    *live.status.lock().unwrap() = Permission::Allowed(Grant::default());
    b.poll(&ctx, &mut m);
    b.dispatch(&ctx, &mut m, Action::Ask);
    assert!(live.outbox.try_next().is_none());
    live.show(1, 1, &[1, 2, 3, 255]);
    b.poll(&ctx, &mut m);
    b.dispatch(&ctx, &mut m, Action::Ask);
    assert!(matches!(live.outbox.try_next(), Some(Command::Request)));
    m.step(40.);
    b.poll(&ctx, &mut m);
    assert!(matches!(m.guest, Guest::Asked(_)));
    *live.status.lock().unwrap() = Permission::Allowed(Grant {
        epoch: 1,
        ..Default::default()
    });
    b.poll(&ctx, &mut m);
    assert_eq!(m.guest, Guest::Idle);
    b.dispatch(&ctx, &mut m, Action::Ask);
    assert!(matches!(live.outbox.try_next(), Some(Command::Request)));
    *live.status.lock().unwrap() = Permission::Allowed(Grant {
        keys: true,
        mouse: false,
        epoch: 42,
    });
    b.poll(&ctx, &mut m);
    assert_eq!(m.guest, Guest::Granted);
    b.dispatch(&ctx, &mut m, Action::Use);
    assert_eq!(m.guest, Guest::Using);
    b.dispatch(&ctx, &mut m, Action::Use);
    assert!(matches!(
        live.outbox.try_next(),
        Some(Command::Input(42, Input::Reset))
    ));
    b.dispatch(&ctx, &mut m, Action::Use);
    b.dispatch(&ctx, &mut m, Action::Open(Panel::Link));
    b.poll(&ctx, &mut m);
    assert_eq!(m.guest, Guest::Granted);
    assert!(matches!(
        live.outbox.try_next(),
        Some(Command::Input(42, Input::Reset))
    ));
    *live.status.lock().unwrap() = Permission::Pending;
    b.poll(&ctx, &mut m);
    assert!(b.screens[0].frame.is_none() && !b.screens[0].grant.any());
    assert_eq!(m.guest, Guest::Idle);
    b.dispatch(&ctx, &mut m, Action::Ask);
    assert!(live.outbox.try_next().is_none());
    b.end_channel(&mut m);
    assert!(live.done() && b.screens.is_empty() && m.focus.is_none());
}

#[test]
fn several_screens_share_one_voice_and_one_control() {
    let ctx = Context::default();
    let (mut b, mut m) = room();
    let (s, first) = screen(&ctx, 7);
    b.screens.push(s);
    let (s, second) = screen(&ctx, 8);
    b.screens.push(s);
    let routes = vec![(7, "rota-7".to_string()), (8, "rota-8".to_string())];
    m.tune(vec![7, 8]);
    m.act(Action::Watch(7));
    m.act(Action::Look(Stage::Grid));
    m.volume = 26;
    b.tune(&ctx, &m, &routes);
    let heard = |l: &Live| l.volume.load(Acquire);
    assert_eq!((heard(&first), heard(&second)), (26, 0));
    m.act(Action::Listen(8));
    b.tune(&ctx, &m, &routes);
    assert_eq!((heard(&first), heard(&second)), (0, 26));
    // Control belongs to the screen in focus. Changing screens lets go of it.
    m.act(Action::Watch(7));
    let grant = Permission::Allowed(Grant {
        keys: true,
        mouse: true,
        epoch: 5,
    });
    *first.status.lock().unwrap() = grant;
    first.show(1, 1, &[1, 2, 3, 255]);
    second.show(1, 1, &[1, 2, 3, 255]);
    b.poll(&ctx, &mut m);
    b.dispatch(&ctx, &mut m, Action::Use);
    assert_eq!(m.guest, Guest::Using);
    b.dispatch(&ctx, &mut m, Action::Watch(8));
    b.tune(&ctx, &m, &routes);
    b.poll(&ctx, &mut m);
    assert_eq!(m.guest, Guest::Idle);
    assert!(matches!(
        first.outbox.try_next(),
        Some(Command::Input(5, Input::Reset))
    ));
    assert_eq!((heard(&first), heard(&second)), (0, 26));
    // Going back within the grace period reuses the same connection.
    assert!(!first.done());
    b.screens[0].idle = Some(Instant::now() - GRACE * 2);
    b.tune(&ctx, &m, &routes);
    assert!(first.done() && !second.done());
    assert!(b.screens[0].frame.is_some());
    // Whoever stops transmitting disappears at once.
    b.tune(&ctx, &m, &routes[..1]);
    assert!(second.done() && b.screens.len() == 1);
}

#[test]
fn the_light_behind_a_picture_keeps_its_colors() {
    let mut image = ColorImage::filled([160, 90], Color32::from_rgb(200, 10, 10));
    let one = haze(&image);
    assert_eq!(one.size, [48, 27]);
    assert!(one.pixels.iter().all(|c| c.r() > 190 && c.g() < 20));
    image.pixels[..80 * 90].fill(Color32::from_rgb(10, 10, 200));
    let two = haze(&image);
    assert!(two.pixels[24].b() > 180 && two.pixels[26 * 48 + 24].r() > 180);
    haze(&ColorImage::filled([1, 1], Color32::WHITE));
}

#[test]
#[ignore = "Sessão interativa do Windows. Captura local, sem gravação, relay ou reprodução de áudio."]
fn broadcast_between_two_bridges() {
    const { assert!(telei::LOCAL_TEST) };
    let ctx = Context::default();
    let ((mut host, mut h), (mut viewer, mut v)) = (room(), room());
    macro_rules! until {
        ($condition:expr) => {{
            let start = Instant::now();
            loop {
                host.poll(&ctx, &mut h);
                viewer.poll(&ctx, &mut v);
                assert!(
                    host.failure.is_empty() && viewer.screens.iter().all(|s| s.failure.is_empty()),
                    "{}",
                    host.failure
                );
                if $condition {
                    break;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(15),
                    "{}",
                    stringify!($condition)
                );
                std::thread::sleep(Duration::from_millis(20));
            }
        }};
    }
    host.dispatch(&ctx, &mut h, Action::Open(Panel::Source));
    host.dispatch(&ctx, &mut h, Action::Resolution(720));
    host.dispatch(&ctx, &mut h, Action::FrameRate(30));
    host.dispatch(&ctx, &mut h, Action::Track(0));
    until!(host.ready());
    host.dispatch(&ctx, &mut h, Action::Publish);
    assert_eq!(h.panel, None);
    assert_eq!(h.page, Page::Call);
    until!(host.invite_ready);
    crate::hub::tests::during_call(host.invitation().unwrap(), |ticket| {
        v.tune(vec![2]);
        v.act(Action::Watch(2));
        viewer.tune(&ctx, &v, &[(2, ticket)]);
        until!(viewer.screens[0].frame.is_some());
        assert_eq!(h.access[0], Access::Watching(Rights::default()));
        assert!(!viewer.screens[0].grant.any());
        assert_eq!(host.viewers[0].fingerprint, viewer.screens[0].code);
        viewer.dispatch(&ctx, &mut v, Action::Ask);
        until!(host.ask.is_some());
        let id = host.ask.as_ref().unwrap().id;
        host.answer(
            &mut h,
            id,
            Rights {
                mouse: true,
                keys: false,
            },
        );
        until!(v.guest == Guest::Granted);
        assert!(viewer.screens[0].grant.mouse && !viewer.screens[0].grant.keys);
        host.dispatch(&ctx, &mut h, Action::Revoke);
        until!(v.guest == Guest::Idle);
        viewer.end_channel(&mut v);
        until!(h.access[0] == Access::Outside);
        host.dispatch(&ctx, &mut h, Action::Stop);
        assert!(!host.active() && viewer.screens.is_empty());
    });
}

#[test]
#[ignore = "Requer monitor e sessão interativa do Windows. Prévia local, sem transmissão."]
fn monitor_preview_closes_without_network() {
    let ctx = Context::default();
    let (mut b, mut m) = room();
    b.dispatch(&ctx, &mut m, Action::Open(Panel::Source));
    assert!(!b.targets.is_empty());
    let live = b.session.as_ref().unwrap().live.clone();
    let begin = Instant::now();
    while !b.ready() {
        b.poll(&ctx, &mut m);
        assert!(
            b.active() && begin.elapsed().as_secs() < 12,
            "{}",
            b.failure
        );
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(live.invite.lock().unwrap().is_empty() && m.live.is_none());
    // Only now the window has to stay out of the picture.
    assert!(b.sees_itself());
    b.dispatch(&ctx, &mut m, Action::Close);
    assert!(live.done() && !b.active() && !b.ready());
    assert!(!b.sees_itself());
}
