use super::*;

fn view() -> View {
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
    net.room = Some(room);
    net.mic = true;
    net.drafts.insert(room, "rascunho".into());
    v.chat.groups.clear();
    v.chat.calls.clear();
    net.received(v, &mut m, &mut bridge);
    assert!(!net.mic && net.room.is_none() && net.drafts.is_empty());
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
    let bridge = bridge::Bridge::default();
    for (w, h) in [(560., 520.), (1320., 820.)] {
        for page in 0..5 {
            let input = RawInput {
                screen_rect: Some(r(0., 0., w, h)),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ui.spacing_mut().item_spacing = vec2(10., 9.);
                    ScrollArea::vertical().show(ui, |ui| match page {
                        0 => net.login(ui, &art),
                        1 => net.profile(ui, &art, &v),
                        2 => net.groups(ui, &v),
                        3 => net.friends(ui, &art, &v),
                        _ => net.conversation(ui, &v, Conversation::Channel(2), &bridge, &mut None),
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
