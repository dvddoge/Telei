use super::*;

pub(super) fn view() -> View {
    let mut v = View {
        me: 1,
        users: vec![hub::User {
            id: 1,
            name: "Alfa".into(),
            avatar: 2,
            status: String::new(),
            presence: Presence::Online,
        }],
        friends: vec![],
        incoming: vec![],
        outgoing: vec![],
        chat: Default::default(),
    };
    v.chat.groups.push(comms::Group {
        id: 1,
        name: "Grupo".into(),
        owner: 1,
        members: vec![1],
        channels: vec![(2, "geral".into())],
    });
    v
}

#[test]
fn lost_membership_clears_the_active_channel_and_microphone() {
    let mut net = Online::default();
    let mut m = Model::demo();
    let mut bridge = bridge::Bridge::default();
    bridge.configure(&mut m);
    let room = Conversation::Channel(2);
    let mut v = view();
    v.chat.calls.push((1, room));
    net.received(v.clone(), &mut m, &mut bridge);
    assert_eq!(m.page, Page::Call);
    assert_eq!(net.room, Some(room));
    net.mic = true;
    v.chat.groups.clear();
    v.chat.calls.clear();
    net.received(v, &mut m, &mut bridge);
    assert!(!net.mic && net.room.is_none() && m.voice.is_none() && m.page != Page::Call);
    assert_eq!(bridge.name, "Alfa");
    net.logout(&mut bridge);
    assert!(net.view.is_none() && net.name.is_empty());
    assert_eq!(bridge.name, "Visitante");
}

#[test]
fn real_account_pages_render_at_minimum_and_desktop_sizes() {
    let ctx = Context::default();
    setup(&ctx);
    let mut net = Online::default();
    let v = view();
    let art = Art::load(&ctx);

    for (w, h) in [(560., 520.), (1320., 820.)] {
        for page in 0..6 {
            let input = RawInput {
                screen_rect: Some(r(0., 0., w, h)),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ui.spacing_mut().item_spacing = vec2(10., 9.);
                    ScrollArea::vertical().show(ui, |ui| match page {
                        0..=2 => {
                            net.signup = page == 1;
                            net.verifying = page == 2;
                            net.form(ui, &art);
                        }
                        3 => net.profile(ui, &art, &v),
                        4 => net.cloud_settings(ui, &mut Model::demo()),
                        _ => net.private_login(ui, &art),
                    });
                });
            });
            assert!(!output.shapes.is_empty());
            // Empty text edits have no glyph bounds. Check the geometry sent to the GPU.
            let meshes = ctx.tessellate(output.shapes, output.pixels_per_point);
            assert!(!meshes.is_empty());
            for item in meshes {
                if let epaint::Primitive::Mesh(mesh) = item.primitive {
                    assert!(
                        mesh.vertices.iter().all(|v| v.pos.is_finite()),
                        "{w}w page {page}"
                    );
                }
            }
        }
    }
}

#[test]
fn resend_timer_is_for_the_requested_address_and_survives_a_failed_code() {
    let now = Instant::now();
    let mut net = Online {
        email: " Test@example.invalid ".into(),
        last_request: Some(("test@example.invalid".into(), now)),
        ..Default::default()
    };
    assert_eq!(net.cooldown(now), 60);
    net.logout(&mut bridge::Bridge::default());
    assert_eq!(net.cooldown(now + Duration::from_secs(59)), 1);
    assert_eq!(net.cooldown(now + Duration::from_secs(60)), 0);
    net.email = "other@example.invalid".into();
    assert_eq!(net.cooldown(now), 0);
}

#[test]
fn old_direct_sessions_cannot_turn_on_voice_or_open_an_inbox() {
    let mut net = Online::default();
    let mut m = Model::demo();
    let mut bridge = bridge::Bridge::default();
    bridge.configure(&mut m);
    m.act(Action::Go(Page::Home));
    let mut old = view();
    old.chat.calls.push((1, Conversation::Direct(42)));
    old.chat.unread.push((Conversation::Direct(42), 2));
    old.chat.speakers.insert(1, 678);
    net.received(old, &mut m, &mut bridge);
    assert!(!net.in_call() && !net.mic && net.view.as_ref().unwrap().chat.unread.is_empty());
    m.act(Action::Open(Panel::Join));
    m.act(Action::Watch);
    assert!(m.panel.is_none() && m.voice.is_none() && m.page == Page::Home);
    assert!(net.watch(0).is_none());
}

#[test]
fn only_server_owners_can_open_invites_for_the_selected_server() {
    let mut net = Online {
        current_server: Some(1),
        view: Some(Arc::new(view())),
        ..Default::default()
    };
    assert!(net.can_invite(Page::Explore));
    assert!(!net.can_invite(Page::Friends) && !net.can_invite(Page::Watch));
    let mut other = view();
    other.chat.groups[0].owner = 2;
    net.view = Some(Arc::new(other));
    assert!(!net.can_invite(Page::Explore) && !net.can_invite(Page::Call));
}
