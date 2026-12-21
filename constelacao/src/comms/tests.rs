use super::{Command::*, Room::*, *};

fn friends(a: u64, b: u64) -> bool {
    (a == 1 || b == 1) && a != b
}

#[test]
fn private_history_and_read_cursor_survive_but_invites_do_not() {
    let (mut db, mut calls) = (Data::default(), Calls::default());
    let dm = Direct(2);
    let body = "Encontro às dez";
    assert!(
        db.apply(&mut calls, 1, Send(dm, body.into()), &friends)
            .unwrap()
    );
    assert!(db.apply(&mut calls, 3, Read(dm), &friends).is_err());
    assert!(
        db.apply(&mut calls, 3, Send(dm, body.into()), &friends)
            .is_err()
    );
    let code = "telei1-exemplo";
    assert!(
        db.apply(&mut calls, 1, Send(dm, code.into()), &friends)
            .is_err()
    );
    assert!(
        !db.apply(&mut calls, 1, Invite(dm, code.into()), &friends)
            .unwrap()
    );
    assert_eq!(db.view(&calls, 2, &friends).unread, [(Direct(1), 2)]);
    assert!(db.view(&calls, 3, &friends).unread.is_empty());
    db.apply(&mut calls, 2, Read(Direct(1)), &friends).unwrap();
    let view = db.view(&calls, 2, &friends);
    assert!(view.unread.is_empty());
    assert_eq!(view.messages[0].text, body);
    assert_eq!(view.messages[0].room, Direct(1));
    assert_eq!(view.messages[1].invite.as_deref(), Some(code));
    let saved = postcard::to_allocvec(&db).unwrap();
    assert!(!saved.windows(code.len()).any(|s| s == code.as_bytes()));
    calls.leave(1);
    assert_eq!(db.view(&calls, 2, &friends).messages.len(), 1);
    let mut db: Data = postcard::from_bytes(&saved).unwrap();
    let mut calls = Calls::default();
    assert!(db.view(&calls, 2, &friends).unread.is_empty());
    db.apply(&mut calls, 2, Read(Direct(1)), &friends).unwrap();
    let view = db.view(&calls, 2, &friends);
    assert_eq!(view.messages.len(), 1);
    assert_eq!(view.messages[0].text, body);
}

#[test]
fn membership_controls_text_and_voice_and_forbids_late_audio() {
    let (mut db, mut calls) = (Data::default(), Calls::default());
    db.apply(&mut calls, 1, CreateGroup("Jogos".into()), &friends)
        .unwrap();
    let g = &db.groups[0];
    let (g, room) = (g.id, Channel(g.channels[0].0));
    for cmd in [
        Read(room),
        Send(room, "a".into()),
        Join(room),
        AddMember(g, 2),
    ] {
        assert!(db.apply(&mut calls, 2, cmd, &friends).is_err());
    }
    for id in [2, 3] {
        db.apply(&mut calls, 1, AddMember(g, id), &friends).unwrap();
    }
    assert!(
        db.apply(&mut calls, 2, AddChannel(g, "novo".into()), &friends)
            .is_err()
    );
    assert!(
        db.apply(&mut calls, 2, RemoveMember(g, 3), &friends)
            .is_err()
    );
    assert!(
        db.apply(&mut calls, 2, Invite(room, "telei1-abc".into()), &friends)
            .is_err()
    );
    db.apply(&mut calls, 1, AddChannel(g, "novo".into()), &friends)
        .unwrap();
    assert_eq!(db.view(&calls, 2, &friends).groups[0].channels.len(), 2);
    db.apply(&mut calls, 1, Send(room, "Olá".into()), &friends)
        .unwrap();
    db.apply(&mut calls, 2, Read(room), &friends).unwrap();
    assert_eq!(db.view(&calls, 2, &friends).messages[0].text, "Olá");
    for id in 1..=3 {
        db.apply(&mut calls, id, Join(room), &friends).unwrap();
    }
    let old = db.view(&calls, 1, &friends).test_packet(1);
    assert!(calls.recipients(1, &old[..12]).is_empty());
    assert_eq!(calls.recipients(1, &old), [2, 3]);
    db.apply(&mut calls, 1, RemoveMember(g, 2), &friends)
        .unwrap();
    assert_eq!(calls.recipients(1, &old), [3]);
    let removed = db.view(&calls, 2, &friends);
    assert!(removed.groups.is_empty() && removed.calls.is_empty() && removed.messages.is_empty());
    db.apply(&mut calls, 1, Join(Direct(2)), &friends).unwrap();
    db.apply(&mut calls, 2, Join(Direct(1)), &friends).unwrap();
    assert!(calls.recipients(1, &old).is_empty());
    let current = db.view(&calls, 1, &friends).test_packet(1);
    assert_eq!(calls.recipients(1, &current), [2]);
    assert!(calls.recipients(3, &current).is_empty());
    calls.leave(2);
    assert!(calls.recipients(1, &current).is_empty());
}

#[test]
fn history_is_bounded_by_conversation() {
    let (mut db, mut calls) = (Data::default(), Calls::default());
    for n in 0..HISTORY + 10 {
        db.apply(&mut calls, 1, Send(Direct(2), n.to_string()), &friends)
            .unwrap();
    }
    db.apply(&mut calls, 2, Read(Direct(1)), &friends).unwrap();
    let messages = db.view(&calls, 2, &friends).messages;
    assert_eq!(messages.len(), HISTORY);
    assert_eq!(messages[0].text, "10");
    assert_eq!(
        db.history_bytes,
        messages.iter().map(|m| m.text.len() + 64).sum::<usize>()
    );
}
