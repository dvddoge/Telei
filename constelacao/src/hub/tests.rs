use super::*;
use crate::comms::{Command as Chat, Room};
use std::{fs, path::PathBuf, thread, time::Instant};

struct Temp(PathBuf);

#[test]
fn remembered_session_is_private_rotates_and_cannot_return_after_logout() {
    let tmp = Temp::create();
    let path = tmp.0.join("session.dat");
    let open = || storage::SessionFile::open(path.clone(), "https://test.invalid/");
    let file = open().unwrap();
    assert!(open().is_err());
    file.save("first-fake-token").unwrap();
    let raw = fs::read(&path).unwrap();
    assert!(!raw.windows(16).any(|v| v == b"first-fake-token"));
    assert_eq!(file.read().unwrap(), "first-fake-token");
    file.save("rotated").unwrap();
    drop(file);
    assert!(
        storage::SessionFile::open(path.clone(), "https://other.invalid/")
            .unwrap()
            .read()
            .is_err()
    );
    let pending = open().unwrap();
    pending.cancel_login().unwrap();
    assert!(pending.save("cancelled").is_err());
    drop(pending);
    let file = open().unwrap();
    assert_eq!(file.read().unwrap(), "rotated");
    file.forget().unwrap();
    assert!(file.save("late-refresh").is_err());
    assert!(!path.exists());
    drop(file);
    fs::write(&path, b"corrupt").unwrap();
    assert!(open().unwrap().read().is_err());
}
impl Temp {
    fn create() -> Self {
        let path =
            std::env::temp_dir().join(format!("telei-test-{:032x}", getrandom::u64().unwrap()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        for _ in 0..100 {
            if fs::remove_dir_all(&self.0).is_ok() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}

fn wait<T>(mut f: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(t) = f() {
            return t;
        }
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "tempo excedido no servidor local"
        );
        thread::sleep(Duration::from_millis(20));
    }
}
fn view(c: &mut Client, predicate: impl Fn(&View) -> bool) -> View {
    wait(|| c.poll().map(Result::unwrap).filter(|v| predicate(v)))
}

/// Keep the social call active while the bridge establishes an independent
/// video session. Only scoped screen availability and synthetic PCM travel over the call.
pub(crate) fn during_call(ticket: String, watch: impl FnOnce(String)) {
    let dir = Temp::create();
    let mut server = Server::open(dir.0.clone()).unwrap();
    let code = wait(|| server.poll()).unwrap();
    let open = |name: &str| {
        Client::open(
            dir.0.clone(),
            code.clone(),
            name.into(),
            Some((name.into(), 1)),
        )
        .unwrap()
    };
    let mut host = open("Host");
    let a = view(&mut host, |_| true).me;
    let mut guest = open("Guest");
    let b = view(&mut guest, |_| true).me;
    host.send(Command::Request(b)).unwrap();
    view(&mut guest, |v| v.incoming == [a]);
    guest.send(Command::Accept(a)).unwrap();
    view(&mut host, |v| v.friends == [b]);
    host.send(Command::Chat(Chat::CreateGroup("Órbita".into())))
        .unwrap();
    let g = view(&mut host, |v| !v.chat.groups.is_empty())
        .chat
        .groups
        .remove(0);
    let room = Room::Channel(g.channels[0].0);
    host.send(Command::Chat(Chat::AddMember(g.id, b))).unwrap();
    view(&mut guest, |v| !v.chat.groups.is_empty());
    for client in [&host, &guest] {
        client.send(Command::Chat(Chat::Join(room))).unwrap();
    }
    let call = view(&mut host, |v| v.chat.calls.len() == 2);
    let after = view(&mut guest, |v| v.chat.calls.len() == 2);
    assert!(after.chat.messages.is_empty());
    let generation = call.chat.speakers[&a];
    let bus = guest.audio();
    let announce = |s| {
        host.audio()
            .send(comms::stage::packet(generation, false, s).unwrap())
    };
    let received = wait(|| {
        announce(Some(ticket.as_str()));
        bus.stage.snapshot(a, generation).1
    });
    assert_eq!(ticket, received);
    watch(received);
    wait(|| {
        announce(None);
        bus.stage.snapshot(a, generation).1.is_none().then_some(())
    });
    host.audio().discard_pending();
    guest.audio().discard_pending();
    // Voice still flows in both directions after ending screen sharing.
    for (sender, receiver, id, profile) in [(&guest, &host, b, &after), (&host, &guest, a, &call)] {
        let packet = profile.chat.test_packet(id);
        let (author, bytes) = wait(|| {
            sender.audio().send(packet.clone());
            receiver
                .audio()
                .recv()
                .filter(|(_, p)| p.len() == packet.len())
        });
        assert_eq!((author, bytes), (id, packet));
    }
}

#[test]
fn group_removal_stops_messages_and_audio_on_the_wire() {
    let dir = Temp::create();
    let mut server = Server::open(dir.0.clone()).unwrap();
    let code = wait(|| server.poll()).unwrap();
    let open = |name: &str| {
        let mut c = Client::open(
            dir.0.clone(),
            code.clone(),
            name.into(),
            Some((name.into(), 0)),
        )
        .unwrap();
        let id = view(&mut c, |_| true).me;
        (c, id)
    };
    let (mut host, a) = open("Ana");
    let (mut remaining, b) = open("Bruno");
    let (mut removed, c) = open("Caio");
    for (user, id) in [(&mut remaining, b), (&mut removed, c)] {
        host.send(Command::Request(id)).unwrap();
        view(user, |v| v.incoming.contains(&a));
        user.send(Command::Accept(a)).unwrap();
        view(&mut host, |v| v.friends.contains(&id));
    }
    let chat = |user: &Client, cmd| user.send(Command::Chat(cmd)).unwrap();
    chat(&host, Chat::CreateGroup("Teste".into()));
    let group = view(&mut host, |v| !v.chat.groups.is_empty())
        .chat
        .groups
        .remove(0);
    let room = Room::Channel(group.channels[0].0);
    for id in [b, c] {
        chat(&host, Chat::AddMember(group.id, id));
    }
    for client in [&mut remaining, &mut removed] {
        view(client, |v| !v.chat.groups.is_empty());
    }
    for client in [&host, &remaining, &removed] {
        chat(client, Chat::Read(room));
        chat(client, Chat::Join(room));
    }
    chat(&host, Chat::Send(room, "antes".into()));
    let full = |v: &View| v.chat.calls.len() == 3 && v.chat.messages.len() == 1;
    let packet = view(&mut host, full).chat.test_packet(a);
    let old = view(&mut removed, full).chat.test_packet(c);
    view(&mut remaining, full);
    for client in [&remaining, &removed] {
        let received = wait(|| {
            host.audio().send(packet.clone());
            client.audio().recv()
        });
        assert_eq!(received, (a, packet.clone()));
    }
    chat(&host, Chat::RemoveMember(group.id, c));
    let after = view(&mut removed, |v| v.chat.groups.is_empty());
    assert!(after.chat.calls.is_empty() && after.chat.messages.is_empty());
    let mut fresh = packet;
    fresh[8] = 42;
    chat(&host, Chat::Send(room, "depois".into()));
    view(&mut remaining, |v| {
        v.chat.calls.len() == 2 && v.chat.messages.iter().any(|m| m.text == "depois")
    });
    // Force a new snapshot, independent of whether the removed user's chat changed.
    host.send(Command::Away(true)).unwrap();
    let after = view(&mut removed, |v| {
        v.users
            .iter()
            .any(|u| u.id == a && u.presence == Presence::Away)
    });
    assert!(after.chat.unread.is_empty() && after.chat.messages.is_empty());
    let mut delivered = false;
    for _ in 0..20 {
        host.audio().send(fresh.clone());
        removed.audio().send(old.clone());
        thread::sleep(Duration::from_millis(20));
        while let Some((sender, bytes)) = remaining.audio().recv() {
            assert_eq!(sender, a);
            delivered |= bytes == fresh;
        }
        while let Some((_, bytes)) = removed.audio().recv() {
            assert_ne!(bytes, fresh);
        }
        assert!(host.audio().recv().is_none());
    }
    assert!(delivered);
}

#[test]
fn accounts_and_requests_only_change_with_authorization() {
    let dir = Temp::create();
    let path = dir.0.join("social.db");
    let mut state = state::State::open(path.clone()).unwrap();
    let k = |seed| SecretKey::from_bytes(&[seed; 32]).public();
    assert!(state.login(k(1), None).is_err());
    let a = state.login(k(1), Some(("Alfa".into(), 0))).unwrap();
    assert!(state.login(k(2), Some(("alfa".into(), 1))).is_err());
    let b = state.login(k(2), Some(("Beta".into(), 1))).unwrap();
    assert!(state.apply(a, Command::Request(a)).is_err());
    assert!(state.apply(a, Command::Request(99)).is_err());
    assert!(
        state
            .apply(a, Command::Profile("Alfa".into(), String::new(), 6))
            .is_err()
    );
    state.apply(a, Command::Request(b)).unwrap();
    assert!(state.apply(a, Command::Accept(b)).is_err());
    assert!(state.apply(b, Command::Cancel(a)).is_err());
    let mut state = state::State::open(path).unwrap();
    assert_eq!(state.view(a).outgoing, [b]);
    state.apply(b, Command::Decline(a)).unwrap();
    state.apply(b, Command::Request(a)).unwrap();
    state.apply(b, Command::Cancel(a)).unwrap();
    assert!(state.view(a).incoming.is_empty());
    assert!(state.view(b).outgoing.is_empty());
    assert!(state.apply(a, Command::Accept(b)).is_err());
}

#[test]
fn social_loopback_restores_profiles_friends_and_chat() {
    let dir = Temp::create();
    let mut server = Server::open(dir.0.clone()).unwrap();
    assert!(Server::open(dir.0.clone()).is_err());
    let code = wait(|| server.poll()).unwrap();
    let open = |ticket: &str, user: &str, register: bool| {
        Client::open(
            dir.0.clone(),
            ticket.to_owned(),
            user.to_owned(),
            register.then(|| (user.to_owned(), 1)),
        )
        .unwrap()
    };
    let mut alice = open(&code, "Alice", true);
    let a = view(&mut alice, |_| true).me;
    let mut bob = open(&code, "Bob", true);
    let b = view(&mut bob, |_| true).me;
    let mut outsider = open(&code, "Carlos", true);
    view(&mut outsider, |_| true);
    assert_ne!(a, b);
    alice.send(Command::Request(b)).unwrap();
    view(&mut bob, |v| v.incoming == [a]);
    bob.send(Command::Accept(a)).unwrap();
    view(&mut alice, |v| v.friends == [b]);
    alice
        .send(Command::Profile("Aline".into(), "Olá".into(), 5))
        .unwrap();
    alice.send(Command::Away(true)).unwrap();
    view(&mut bob, |v| {
        v.users
            .iter()
            .any(|u| u.id == a && u.presence == Presence::Away)
    });

    bob.send(Command::Chat(Chat::Read(Room::Direct(a))))
        .unwrap();
    alice
        .send(Command::Chat(Chat::Send(Room::Direct(b), "Oi".into())))
        .unwrap();
    view(&mut bob, |v| v.chat.messages.iter().any(|m| m.text == "Oi"));
    bob.send(Command::Chat(Chat::Join(Room::Direct(a))))
        .unwrap();
    alice
        .send(Command::Chat(Chat::Join(Room::Direct(b))))
        .unwrap();
    let call = view(&mut alice, |v| v.chat.calls.len() == 2);
    let voice = alice.audio();
    let packet = call.chat.test_packet(a);
    let received = wait(|| {
        voice.send(packet.clone());
        bob.audio().recv()
    });
    assert_eq!(received, (a, packet));
    assert!(outsider.audio().recv().is_none());
    drop(outsider);
    drop(alice);
    view(&mut bob, |v| {
        v.users
            .iter()
            .any(|u| u.id == a && u.presence == Presence::Offline)
    });
    drop(bob);
    drop(server);

    let mut server = wait(|| Server::open(dir.0.clone()).ok());
    let code = wait(|| server.poll()).unwrap();
    let mut alice = open(&code, "Alice", false);
    let profile = view(&mut alice, |_| true);
    assert_eq!(profile.me, a);
    assert_eq!(profile.friends, [b]);
    assert!(profile.chat.calls.is_empty());
    let u = profile.users.iter().find(|u| u.id == a).unwrap();
    assert_eq!(
        (&*u.name, &*u.status, u.avatar, u.presence),
        ("Aline", "Olá", 5, Presence::Online)
    );
    let mut bob = open(&code, "Bob", false);
    let profile = view(&mut bob, |_| true);
    assert_eq!(profile.me, b);
    assert_eq!(profile.friends, [a]);
    bob.send(Command::Chat(Chat::Read(Room::Direct(a))))
        .unwrap();
    view(&mut bob, |v| v.chat.messages.iter().any(|m| m.text == "Oi"));
}
