use super::*;
use crate::comms::{Command as Chat, Room};
use std::{fs, path::PathBuf, thread, time::Instant};

struct Temp(PathBuf);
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
/// video session. Only synthetic PCM travels over the voice transport.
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
    for (client, peer) in [(&host, b), (&guest, a)] {
        client
            .send(Command::Chat(Chat::Read(Room::Direct(peer))))
            .unwrap();
        client
            .send(Command::Chat(Chat::Join(Room::Direct(peer))))
            .unwrap();
    }
    let call = view(&mut host, |v| v.chat.calls.len() == 2);
    host.send(Command::Chat(Chat::Invite(Room::Direct(b), ticket)))
        .unwrap();
    let inbox = view(&mut guest, |v| {
        v.chat.messages.iter().any(|m| m.invite.is_some())
    });
    let received = inbox
        .chat
        .messages
        .into_iter()
        .find(|m| m.from == a && m.room == Room::Direct(a))
        .unwrap();
    watch(received.invite.unwrap());
    host.send(Command::Chat(Chat::RevokeInvites)).unwrap();
    let after = view(&mut guest, |v| {
        v.chat.messages.is_empty() && v.chat.calls.len() == 2
    });
    // Voice still flows in both directions after ending screen sharing.
    for (sender, receiver, id, profile) in [(&guest, &host, b, &after), (&host, &guest, a, &call)] {
        let packet = profile.chat.test_packet(id);
        let (author, bytes) = wait(|| {
            sender.audio().send(packet.clone());
            receiver.audio().recv()
        });
        assert_eq!((author, bytes), (id, packet));
    }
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
