use super::*;
use crate::online::tests::view;
use std::sync::Arc;

fn prefs() -> Preferences {
    Preferences {
        resolution: 720,
        fps: 30,
        mbps: 8,
        volume: 34,
        gains: [23, 54],
        reduced: true,
    }
}

fn profile() -> Snapshot {
    Snapshot::Profile {
        name: "Bia".into(),
        bio: "Olá \"mundo\"".into(),
        avatar: 4,
    }
}

fn fake() -> (Online, Sender<Event>, Receiver<Action>) {
    let (commands, rx) = mpsc::channel();
    let (tx, events) = mpsc::channel();
    let mut online = Online::default();
    online.cloud.connection = Some(Connection { commands, events });
    tx.send(Event::Ready("a@example.invalid".into())).unwrap();
    online.cloud.poll(true);
    (online, tx, rx)
}

#[test]
fn active_account_switch_uses_auth_identity_and_separates_results() {
    let (mut online, old_events, _) = fake();
    let cloud = &mut online.cloud;
    assert_eq!(cloud.email, "a@example.invalid");
    cloud.preview = Some(Snapshot::Preferences(prefs()));
    *cloud = Cloud::default();
    assert!(cloud.email.is_empty() && cloud.preview.is_none());
    let (commands, actions) = mpsc::channel();
    let (tx, events) = mpsc::channel();
    cloud.connection = Some(Connection { commands, events });
    cloud.email = "B@example.invalid".into();
    cloud.busy = true;
    cloud.queue(Action::Fetch(SyncTable::Preferences));
    assert!(actions.try_recv().is_err());
    assert!(old_events.send(Event::Received(Some(profile()))).is_err());
    tx.send(Event::Ready("b@example.invalid".into())).unwrap();
    cloud.poll(true);
    assert_eq!(cloud.email, "b@example.invalid");
    assert!(cloud.ready && !cloud.busy && cloud.preview.is_none());
    assert!(actions.try_recv().is_err());
    cloud.queue(Action::Fetch(SyncTable::Preferences));
    assert!(matches!(
        actions.try_recv(),
        Ok(Action::Fetch(SyncTable::Preferences))
    ));
    tx.send(Event::Received(None)).unwrap();
    cloud.poll(true);
    assert!(cloud.preview.is_none());
    assert_eq!(cloud.email, "b@example.invalid");
}

#[test]
fn only_existing_fields_round_trip() {
    for (data, count) in [(profile(), 3), (Snapshot::Preferences(prefs()), 7)] {
        let json = data.encode().unwrap();
        assert_eq!(json.Size().unwrap(), count);
        assert_eq!(Snapshot::decode(data.table(), &json).unwrap(), data);
    }
    let row = profile().encode().unwrap();
    row.SetNamedValue(&"avatar".into(), &JsonValue::CreateNumberValue(6.).unwrap())
        .unwrap();
    assert!(Snapshot::decode(SyncTable::Profile, &row).is_err());
    let row = Snapshot::Preferences(prefs()).encode().unwrap();
    for invalid in [101., -1., 1.5, 256.] {
        row.SetNamedValue(
            &"volume".into(),
            &JsonValue::CreateNumberValue(invalid).unwrap(),
        )
        .unwrap();
        assert!(Snapshot::decode(SyncTable::Preferences, &row).is_err());
    }
}

#[test]
fn preferences_require_confirmation_and_preserve_permissions() {
    let (mut online, tx, rx) = fake();
    let mut m = Model::demo();
    m.panel = Some(Panel::Settings(crate::model::Tab::General));
    m.studio.tracks[0].on = false;
    m.studio.tracks[1].on = false;
    let before = Preferences::from_model(&m);
    assert!(rx.try_recv().is_err());
    online.cloud.queue(Action::Fetch(SyncTable::Preferences));
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Fetch(SyncTable::Preferences))
    ));
    tx.send(Event::Received(Some(Snapshot::Preferences(prefs()))))
        .unwrap();
    online.cloud.poll(true);
    assert_eq!(Preferences::from_model(&m), before);
    m.live = Some(0.);
    online.apply_preview(&mut m, &egui::Context::default());
    assert_eq!(Preferences::from_model(&m), before);
    m.live = None;
    online.cloud.preview = Some(Snapshot::Preferences(prefs()));
    online.apply_preview(&mut m, &egui::Context::default());
    assert_eq!(Preferences::from_model(&m), prefs());
    assert!(!m.studio.tracks[0].on && !m.studio.tracks[1].on);
    assert!(rx.try_recv().is_err());
}

#[test]
fn received_profile_only_fills_draft() {
    let (mut online, tx, rx) = fake();
    online.view = Some(Arc::new(view()));
    tx.send(Event::Received(Some(profile()))).unwrap();
    online.cloud.poll(true);
    assert!(online.name.is_empty());
    online.apply_preview(&mut Model::demo(), &egui::Context::default());
    assert_eq!(online.name, "Bia");
    assert_eq!(online.avatar, 4);
    assert_eq!(online.view.as_ref().unwrap().users[0].name, "Alfa");
    assert!(rx.try_recv().is_err());
    assert!(online.error.is_empty());
}

#[test]
fn manual_upload_blocks_duplicates_and_expiry_drops_session() {
    let (mut online, tx, rx) = fake();
    online.cloud.queue(Action::Save(profile()));
    online.cloud.queue(Action::Save(profile()));
    assert!(matches!(rx.try_recv(), Ok(Action::Save(_))));
    assert!(rx.try_recv().is_err());
    tx.send(Event::Failed("offline")).unwrap();
    online.cloud.poll(true);
    assert!(!online.cloud.busy);
    assert!(rx.try_recv().is_err());
    online.cloud.preview = Some(profile());
    tx.send(Event::End("expired")).unwrap();
    online.cloud.poll(true);
    assert!(online.cloud.preview.is_none() && online.cloud.connection.is_none());
    assert!(!online.cloud.ready);
}

#[test]
fn connected_settings_render_offline_and_logout_discards_pending_data() {
    let (mut online, tx, rx) = fake();
    let ctx = egui::Context::default();
    crate::setup(&ctx);
    let mut m = Model::demo();
    m.panel = Some(Panel::Settings(crate::model::Tab::General));
    online.view = Some(Arc::new(view()));
    for preview in [None, Some(profile()), Some(Snapshot::Preferences(prefs()))] {
        online.cloud.preview = preview;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(560., 520.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    online.cloud_settings(ui, &mut m);
                });
            },
        );
        assert!(!output.shapes.is_empty());
        assert!(rx.try_recv().is_err());
    }
    online.logout(&mut crate::bridge::Bridge::default());
    assert!(online.cloud.preview.is_none() && online.cloud.connection.is_none());
    assert!(tx.send(Event::Received(Some(profile()))).is_err());
}
