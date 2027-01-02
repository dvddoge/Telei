use crate::model::{Action::*, *};

fn room() -> Model {
    let mut m = Model::demo();
    m.voice = true;
    m.people = (1..=4)
        .map(|id| Person {
            id,
            name: format!("Pessoa {id}"),
            avatar: id as usize,
        })
        .collect();
    m.act(Go(Page::Call));
    m
}

#[test]
fn live_sessions_never_invent_viewers_or_grant_by_timeout() {
    let mut m = room();
    m.real = true;
    m.act(Publish);
    assert!(m.live.is_some());
    assert_eq!(m.access, [Access::Outside; 6]);
    m.act(Stop);
    m.tune(vec![2]);
    m.act(Watch(2));
    m.act(Ask);
    m.step(90.);
    assert_ne!(m.guest, Guest::Granted);
}

#[test]
fn private_defaults() {
    let mut m = Model::demo();
    assert!(m.controller().is_none() && m.wanted().is_empty() && m.sound.is_none());
    assert!(m.studio.tracks.iter().all(|t| !t.on));
    m.act(Go(Page::Call));
    m.act(Publish);
    assert!(m.page == Page::Home && m.live.is_none());
}

#[test]
fn a_new_screen_is_offered_but_never_opened_alone() {
    let mut m = room();
    m.tune(vec![2]);
    assert_eq!(m.toast.as_ref().unwrap().watch, Some(2));
    assert!(m.wanted().is_empty() && m.stage == Stage::People);
    m.act(Watch(9));
    assert!(m.focus.is_none());
    m.act(Watch(2));
    assert!(m.toast.is_none());
    assert_eq!((m.wanted(), m.sound), (vec![2], Some(2)));
    m.tune(vec![2, 3]);
    assert_eq!(m.wanted(), vec![2]);
    m.act(Look(Stage::Grid));
    assert_eq!((m.wanted(), m.sound), (vec![2, 3], Some(2)));
    m.act(Listen(3));
    assert_eq!(m.sound, Some(3));
    m.act(Listen(3));
    assert_eq!(m.sound, None);
}

#[test]
fn my_picture_takes_the_center_without_closing_what_i_watch() {
    let mut m = room();
    assert_eq!(m.mirror(), Mirror::Off);
    m.act(Publish);
    assert_eq!((m.stage, m.focus), (Stage::Solo, Some(1)));
    assert_eq!(m.mirror(), Mirror::Large);
    // It never asks the network for my own screen, nor plays its sound.
    assert!(m.wanted().is_empty() && m.sound.is_none());
    m.act(Ask);
    assert_eq!(m.guest, Guest::Idle);
    // Someone else going on air does not take the center away.
    m.tune(vec![2]);
    assert_eq!((m.stage, m.focus), (Stage::Solo, Some(1)));
    m.act(Look(Stage::Grid));
    assert_eq!((m.mosaic(), m.wanted()), (vec![1, 2], vec![2]));
    m.act(Veil);
    assert!(m.mirror() == Mirror::Off && m.live.is_some());
    m.act(Stop);
    assert!(!m.veiled && m.mirror() == Mirror::Off);
    assert_eq!((m.stage, m.focus), (Stage::Solo, Some(2)));
    // Already watching someone, both share the center.
    m.act(Publish);
    assert_eq!(m.stage, Stage::Grid);
    assert_eq!((m.wanted(), m.sound), (vec![2], Some(2)));
    m.tune(vec![]);
    assert_eq!((m.stage, m.focus), (Stage::Solo, Some(1)));
    m.act(Stop);
    assert!(m.stage == Stage::People && m.focus.is_none());
    m.act(Watch(1));
    assert!(m.focus.is_none());
}

#[test]
fn when_a_screen_ends_the_room_settles_without_picking_a_stranger() {
    let mut m = room();
    m.tune(vec![2, 3]);
    m.act(Watch(2));
    m.act(Ask);
    m.step(3.);
    m.act(Use);
    assert_eq!(m.guest, Guest::Using);
    m.tune(vec![3]);
    assert_eq!((m.stage, m.focus, m.sound), (Stage::People, None, None));
    assert_eq!(m.guest, Guest::Idle);
    m.tune(vec![3, 4]);
    m.act(Look(Stage::Grid));
    m.tune(vec![4]);
    assert_eq!((m.stage, m.focus), (Stage::Solo, Some(4)));
    m.tune(vec![]);
    assert!(m.stage == Stage::People && m.wanted().is_empty());
}

#[test]
fn changing_screens_gives_the_control_back() {
    let mut m = room();
    m.tune(vec![2, 3]);
    m.act(Watch(2));
    m.act(Ask);
    m.step(1.);
    assert!(matches!(m.guest, Guest::Asked(_)));
    m.step(3.);
    m.act(Use);
    m.act(Watch(3));
    assert_eq!(m.guest, Guest::Idle);
    m.act(Look(Stage::Grid));
    m.act(Ask);
    assert_eq!(m.guest, Guest::Idle);
}

#[test]
fn control_is_independent_exclusive_and_revocable() {
    let mut m = room();
    m.act(Publish);
    m.rights.mouse = true;
    m.act(Apply(4));
    assert_eq!(m.access[4], Access::Outside);
    assert_eq!(m.controller(), None);
    m.act(Open(Panel::Access(1)));
    assert!(!m.rights.any());
    m.act(Mouse);
    m.act(Apply(1));
    assert_eq!(m.controller(), Some(1));
    m.act(Open(Panel::Access(0)));
    m.act(Keyboard);
    m.act(Apply(0));
    assert!(!m.error.is_empty());
    assert_eq!(m.controller(), Some(1));
    m.act(Open(Panel::Access(1)));
    m.act(Keyboard);
    m.act(Apply(1));
    assert_eq!(
        m.access[1],
        Access::Watching(Rights {
            mouse: true,
            keys: true
        })
    );
    m.act(Open(Panel::Access(1)));
    m.act(Mouse);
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
    m.rights.mouse = true;
    m.act(Apply(1));
    assert_eq!(m.access[1], Access::Outside);
}

#[test]
fn leaving_a_room_never_carries_permissions_or_sources() {
    let mut m = room();
    m.act(Publish);
    m.act(Track(1));
    m.rights.mouse = true;
    m.act(Apply(1));
    assert!(m.controller().is_some());
    m.act(Disconnect);
    assert!(m.live.is_none() && !m.voice && m.page == Page::Home);
    assert!(m.controller().is_none() && m.access == [Access::Outside; 6]);
    assert!(m.studio.tracks.iter().all(|t| !t.on));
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
    m.act(Resolution(1440));
    assert_eq!(m.studio.rate, 36);
    m.act(FrameRate(30));
    assert_eq!(m.studio.rate, 24);
}

#[test]
fn studio_locks_live_parameters_but_keeps_mixing() {
    let mut m = room();
    m.act(ChooseSource(2));
    m.act(Resolution(720));
    m.act(FrameRate(30));
    m.act(BitRate(8));
    m.act(Publish);
    m.act(ChooseSource(1));
    m.act(Resolution(1440));
    m.act(FrameRate(60));
    m.act(BitRate(50));
    let s = &m.studio;
    assert_eq!((s.source, s.res, s.fps, s.rate), (2, 720, 30, 8));
    m.act(Track(2));
    m.act(Gain(2, 72));
    assert_eq!(m.studio.tracks[2].gain, 72);
    m.act(Stop);
    assert!(m.controller().is_none() && m.live.is_none() && m.voice);
}
