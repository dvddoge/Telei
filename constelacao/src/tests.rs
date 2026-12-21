use crate::model::{Action::*, *};

#[test]
fn live_sessions_never_invent_viewers_or_grant_by_timeout() {
    let mut m = Model::demo();
    m.real = true;
    m.act(Publish);
    assert!(m.live.is_some());
    assert_eq!(m.access, [Access::Outside; 6]);
    m.act(Stop);
    m.act(Watch);
    assert_eq!(m.panel, Some(Panel::Join));
    m.act(Go(Page::Watch));
    m.act(Ask);
    m.step(90.);
    assert_ne!(m.guest, Guest::Granted);
}

#[test]
fn private_defaults_and_consent() {
    let mut m = Model::demo();
    assert!(m.muted && !m.mic && m.controller().is_none());
    assert!(m.studio.tracks.iter().all(|t| !t.on));
    m.act(Mic);
    assert_eq!(m.panel, Some(Panel::Mic));
    assert!(!m.mic);
    m.act(Close);
    m.act(Mic);
    m.act(Mic);
    assert!(m.mic);
    m.act(Pause);
    assert!(!m.mic);
    m.act(Disconnect);
    m.act(Mic);
    assert!(!m.mic);
}
#[test]
fn control_is_independent_exclusive_and_revocable() {
    let mut m = Model::demo();
    m.act(Publish);
    m.rights.mouse = true;
    m.act(Apply(1));
    assert_eq!(m.access[1], Access::Pending);
    assert_eq!(m.controller(), None);
    m.act(Admit(1));
    assert_eq!(m.access[1], Access::Watching(Rights::default()));
    m.act(Open(Panel::Access(1)));
    m.rights.mouse = true;
    m.act(Apply(1));
    assert_eq!(m.controller(), Some(1));
    assert_eq!(
        m.access[1],
        Access::Watching(Rights {
            mouse: true,
            keys: false
        })
    );
    m.act(Open(Panel::Access(2)));
    m.rights.keys = true;
    m.act(Apply(2));
    assert!(!m.error.is_empty());
    assert_eq!(m.controller(), Some(1));
    m.act(Open(Panel::Access(1)));
    m.rights.keys = true;
    m.act(Apply(1));
    assert_eq!(
        m.access[1],
        Access::Watching(Rights {
            mouse: true,
            keys: true
        })
    );
    m.act(Open(Panel::Access(1)));
    m.rights.mouse = false;
    m.act(Apply(1));
    assert_eq!(
        m.access[1],
        Access::Watching(Rights {
            mouse: false,
            keys: true
        })
    );
    m.act(Revoke);
    assert_eq!(m.controller(), None);
    assert_eq!(m.access[1], Access::Watching(Rights::default()));
    m.act(Refuse(1));
    m.act(Admit(1));
    assert_eq!(m.access[1], Access::Outside);
}
#[test]
fn failure_and_room_change_never_restore_permissions() {
    let mut m = Model::demo();
    m.act(Publish);
    m.act(Track(1));
    m.rights.mouse = true;
    m.act(Apply(2));
    m.act(Interrupt);
    assert_eq!(m.controller(), None);
    assert!(!m.studio.tracks[1].on);
    m.act(Retry);
    m.step(0.9);
    assert!(!m.connected());
    m.step(1.6);
    assert!(m.connected());
    assert!(m.controller().is_none());
    m.act(Voice((0, 1)));
    assert_eq!(m.panel, Some(Panel::Change((0, 1))));
    assert!(m.live.is_some());
    m.act(ConfirmRoom((0, 1)));
    assert!(m.live.is_none() && m.access == [Access::Outside; 6] && m.muted);
    assert_eq!(m.members(), vec![0, 2, 4]);
}
#[test]
fn tracks_and_quality() {
    let mut m = Model::demo();
    for t in [0, 1, 2, 4] {
        m.act(Track(t))
    }
    assert_eq!(
        m.studio.tracks.iter().map(|t| t.on).collect::<Vec<_>>(),
        [false, true, true, false, true]
    );
    m.act(Track(0));
    assert_eq!(
        m.studio.tracks.iter().map(|t| t.on).collect::<Vec<_>>(),
        [true, true, false, false, false]
    );
    m.studio.res = 1440;
    m.studio.source = 3;
    m.studio.recommend();
    assert_eq!(m.studio.format(), "720p  ·  60 fps  ·  36 Mb/s");
    m.act(Open(Panel::Preview));
    m.act(Back);
    assert_eq!(m.panel, Some(Panel::Mixer));
    m.act(Back);
    assert_eq!(m.panel, Some(Panel::Quality));
    m.act(Back);
    assert_eq!(m.panel, Some(Panel::Source));
}
#[test]
fn ticket_and_guest_state() {
    let mut m = Model::demo();
    m.act(Open(Panel::Join));
    m.field = "invalid".into();
    m.act(Watch);
    assert_eq!(m.panel, Some(Panel::Join));
    assert!(!m.error.is_empty());
    m.field = CODE.into();
    m.act(Watch);
    assert_eq!(m.page, Page::Watch);
    assert!(!m.connected());
    m.step(1.2);
    m.act(Ask);
    m.step(2.);
    assert!(matches!(m.guest, Guest::Asked(_)));
    m.step(3.);
    assert_eq!(m.guest, Guest::Granted);
    m.act(Use);
    assert_eq!(m.guest, Guest::Using);
    m.act(Use);
    assert_eq!(m.guest, Guest::Granted);
    m.act(ExitViewer);
    assert_eq!(m.guest, Guest::Idle);
    m.act(Open(Panel::Join));
    m.field = ROOM_CODE.into();
    m.act(Watch);
    assert_eq!(m.page, Page::Call);
}
#[test]
fn social_actions_and_per_thread_drafts() {
    let mut m = Model::demo();
    m.act(Accept(6));
    m.act(Decline(7));
    assert!(m.people[6].friend && !m.people[7].friend && m.pending.is_empty());
    m.act(Open(Panel::NewGroup));
    m.field = "Teste".into();
    m.act(CreateGroup);
    let g = m.group.unwrap();
    m.field = "galeria".into();
    m.act(CreateChannel(false));
    let t = Thread::Channel((g, 1));
    assert_eq!(m.page, Page::Chat(t));
    m.drafts.insert(t, "  São José ".into());
    m.act(Go(Page::Home));
    m.act(Go(Page::Chat(t)));
    m.act(Send(t));
    assert_eq!(m.messages[&t][0].body, "São José");
    m.act(Send(t));
    assert_eq!(m.messages[&t].len(), 1);
    m.act(React(t, 0));
    assert!(m.messages[&t][0].heart);
    m.act(Open(Panel::Edit));
    m.field = "  ".into();
    m.act(Save);
    assert_eq!(m.name(0), "Davi");
    m.field = "David".into();
    m.act(Save);
    assert_eq!(m.name(0), "David");
    m.act(Voice((g, 0)));
    m.act(Resume);
    assert_eq!(m.members(), vec![0]);
}
#[test]
fn studio_locks_live_parameters_but_keeps_mixing() {
    let mut m = Model::demo();
    m.act(ChooseSource(2));
    m.act(Resolution(720));
    m.act(FrameRate(30));
    m.act(BitRate(8));
    m.act(Publish);
    m.act(ChooseSource(1));
    m.act(Resolution(1440));
    m.act(FrameRate(60));
    m.act(BitRate(50));
    assert_eq!(m.studio.source, 2);
    assert_eq!(m.studio.format(), "720p  ·  30 fps  ·  8 Mb/s");
    m.act(Track(2));
    m.act(Gain(2, 72));
    assert_eq!(m.studio.tracks[2].gain, 72);
    m.act(Open(Panel::Access(2)));
    m.act(Mouse);
    m.act(Keyboard);
    m.act(Apply(2));
    m.act(Stop);
    assert!(m.controller().is_none() && m.live.is_none() && m.voice.is_some());
}
#[test]
fn changing_avatar_preserves_six_distinct_worlds() {
    let mut m = Model::demo();
    m.act(Open(Panel::Edit));
    m.edit_avatar = 4;
    m.act(Save);
    let mut ids = m.people[..6].iter().map(|p| p.avatar).collect::<Vec<_>>();
    assert_eq!(ids[0], 4);
    ids.sort_unstable();
    assert_eq!(ids, vec![0, 1, 2, 3, 4, 5]);
}
