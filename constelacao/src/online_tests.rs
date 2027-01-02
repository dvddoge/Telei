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
    assert!(!net.mic && net.room.is_none() && !m.voice && m.page != Page::Call);
    assert_eq!(bridge.name, "Alfa");
    net.logout(&mut bridge);
    assert!(net.view.is_none() && net.name.is_empty());
    assert_eq!(bridge.name, "Visitante");
}

#[test]
fn remembering_is_opt_in_and_reset_clears_session_state() {
    let mut net = Online::default();
    assert!(!net.remember);
    net.remember = true;
    net.restoring = true;
    net.saved_available = true;
    net.switching = Some(9);
    net.logout(&mut bridge::Bridge::default());
    assert!(!net.remember && !net.restoring && !net.saved_available);
    assert!(net.switching.is_none() && net.room.is_none() && !net.mic);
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
                            for named in [false, true] {
                                net.named = named;
                                let face = net.face();
                                ui.push_id(named, |ui| net.form(ui, &art, face, &|_| 1.));
                            }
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
    m.act(Action::Watch(1));
    assert!(m.panel.is_none() && !m.voice && m.page == Page::Home);
    assert!(m.focus.is_none() && net.routes().is_empty());
}

#[test]
fn only_server_owners_can_open_invites_for_the_selected_server() {
    let mut net = Online {
        current_server: Some(1),
        view: Some(Arc::new(view())),
        ..Default::default()
    };
    assert!(net.can_invite(Page::Server));
    assert!(!net.can_invite(Page::Friends) && !net.can_invite(Page::Home));
    let mut other = view();
    other.chat.groups[0].owner = 2;
    net.view = Some(Arc::new(other));
    assert!(!net.can_invite(Page::Server) && !net.can_invite(Page::Call));
}

#[test]
fn field_colors_survive_system_theme_hover_and_focus() {
    let ctx = Context::default();
    setup(&ctx);
    for theme in [Theme::Light, Theme::Dark] {
        for state in 0..3 {
            let pos = pos2(90., 125.);
            let raw = RawInput {
                screen_rect: Some(r(0., 0., 560., 520.)),
                system_theme: Some(theme),
                events: vec![Event::PointerMoved(if state == 0 {
                    Pos2::ZERO
                } else {
                    pos
                })],
                ..Default::default()
            };
            let mut email = if state == 0 {
                String::new()
            } else {
                "nome@exemplo.com".into()
            };
            let mut server = if state == 0 {
                String::new()
            } else {
                "Servidor A".into()
            };
            let output = ctx.run(raw, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    access::entry(ui, "E-mail", "Seu e-mail", &mut email, 254, false);
                    let response = input(
                        ui,
                        r(10., 100., 360., 48.),
                        "field",
                        &mut server,
                        "Nome do servidor",
                        24,
                    );
                    if state == 1 {
                        response.request_focus();
                    }
                    if state == 2 {
                        assert!(response.has_focus());
                    }
                });
            });
            let expected = if state == 0 {
                ["Seu e-mail", "Nome do servidor"]
            } else {
                ["nome@exemplo.com", "Servidor A"]
            };
            for label in expected {
                let text = output
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        Shape::Text(t) if t.galley.text() == label => Some(t),
                        _ => None,
                    })
                    .expect("campo visível");
                let color = text.galley.job.sections[0].format.color;
                assert_eq!(
                    color,
                    if state == 0 { HINT } else { FG },
                    "{theme:?} {label}"
                );
            }
            let style = ctx.style();
            assert_eq!(style.visuals.widgets.hovered.text_color(), FG);
            assert_eq!(style.visuals.widgets.active.text_color(), FG);
        }
    }
}
