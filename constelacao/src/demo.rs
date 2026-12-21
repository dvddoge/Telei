//! Replaceable fixtures for the offline session.
use crate::model::*;
impl Model {
    pub fn demo() -> Self {
        let people = [
            ("Davi", "Online"),
            ("Luna", "Transmitindo Horizonte"),
            ("Nico", "Jogando Horizonte"),
            ("Maya", "Ouvindo Nebulosa"),
            ("Theo", "Online"),
            ("Kira", "Ausente"),
            ("Bia", "Online"),
            ("Ian", "Online"),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, status))| Person {
            name: name.into(),
            status: status.into(),
            avatar: i % 6,
            friend: (1..6).contains(&i),
        })
        .collect();
        let groups = [
            (
                "Órbita",
                "geral|clipes",
                "Black Hole|Jogando|Sala de cinema",
                0,
            ),
            ("Fantasmas", "papo|teorias", "Madrugada|RPG", 5),
            ("Horizonte", "trilhas|fotos", "Acampamento|Pôr do sol", 3),
            ("Vértice", "equipe|partidas", "Treino|Ranked", 2),
            ("Jardim", "café|arte", "Ateliê|Lo-fi", 1),
            ("Arcade", "lobby|recordes", "Cooperativo|Duelo", 4),
            ("Poeira cósmica", "apresentações|galeria", "Observatório", 0),
            ("Aurora", "geral|indicações", "Clube do livro", 2),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, text, voice, world))| Group {
            name: name.into(),
            world,
            member: i < 6,
            text: text.split('|').map(String::from).collect(),
            voice: voice.split('|').map(String::from).collect(),
        })
        .collect();
        let mut messages = std::collections::HashMap::new();
        let general = Thread::Channel((0, 0));
        for (thread, author, when, body) in [
            (general, 2, "20:04", "Vocês chegaram na parte do deserto?"),
            (
                general,
                1,
                "20:06",
                "Sim! Tem uma passagem atrás da torre. Vou abrir a tela pra mostrar.",
            ),
            (
                general,
                0,
                "20:07",
                "Entra no Black Hole, tô lá com a Maya.",
            ),
            (
                general,
                3,
                "20:08",
                "Coloca o som do jogo também. A trilha dessa parte é linda.",
            ),
            (general, 4, "20:09", "Cheguei. Quem vai pilotar?"),
            (
                Thread::Direct(1),
                1,
                "20:06",
                "Vou transmitir Horizonte. Quer assistir comigo?",
            ),
            (
                Thread::Direct(2),
                2,
                "19:48",
                "Salvei o ponto antes da ponte. Dá pra tentar de novo!",
            ),
            (
                Thread::Direct(3),
                3,
                "18:21",
                "Separei uma playlist pra hoje.",
            ),
            (
                Thread::Channel((1, 0)),
                5,
                "ontem",
                "Hoje tem sessão à meia-noite?",
            ),
        ] {
            messages
                .entry(thread)
                .or_insert_with(Vec::new)
                .push(Message {
                    author,
                    body: body.into(),
                    when: when.into(),
                    heart: false,
                    stream: (author == 1).then_some(2),
                });
        }
        Self {
            real: false,
            page: Page::Call,
            group: Some(0),
            voice: Some((0, 0)),
            panel: None,
            people,
            groups,
            messages,
            drafts: Default::default(),
            unread: [general, Thread::Direct(1), Thread::Channel((1, 0))].into(),
            pending: vec![6, 7],
            sent: vec![],
            invited: vec![],
            inbox: true,
            studio: Default::default(),
            live: None,
            access: Default::default(),
            rights: Default::default(),
            connection: Connection::Ready,
            guest: Guest::Idle,
            volume: 75,
            mic: false,
            muted: true,
            paused: false,
            reduced: false,
            focus: None,
            started: 0.,
            query: String::new(),
            field: String::new(),
            bio: String::new(),
            error: String::new(),
            toast: None,
            edit_avatar: 0,
            time: 0.,
        }
    }
}
