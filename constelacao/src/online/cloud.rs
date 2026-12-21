use super::{Online, field, heading, primary, soft};
use crate::{
    hub,
    local::Preferences,
    model::{Model, Page},
};
use anyhow::{Result, ensure};
use eframe::egui::{self, Ui};
use std::{
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    time::Duration,
};
use telei::supabase::{Account, Supabase, SyncTable};
use windows::Data::Json::{JsonObject, JsonValue};

#[cfg(test)]
mod tests;

#[derive(Debug, PartialEq)]
enum Snapshot {
    Profile {
        name: String,
        bio: String,
        avatar: usize,
    },
    Preferences(Preferences),
}

fn number(row: &JsonObject, field: &str) -> Result<u32> {
    let n = row.GetNamedNumber(&field.into())?;
    ensure!(
        n.fract() == 0. && (0.0..=u32::MAX as f64).contains(&n),
        "Número inválido"
    );
    Ok(n as u32)
}

impl Snapshot {
    fn table(&self) -> SyncTable {
        match self {
            Self::Profile { .. } => SyncTable::Profile,
            Self::Preferences(_) => SyncTable::Preferences,
        }
    }

    fn validate(&self) -> Result<()> {
        match self {
            Self::Profile { name, bio, avatar } => hub::validate_profile(name, bio, *avatar)?,
            Self::Preferences(p) => ensure!(p.valid(), "Preferências inválidas"),
        }
        Ok(())
    }

    fn encode(&self) -> Result<JsonObject> {
        self.validate()?;
        let row = JsonObject::new()?;
        match self {
            Self::Profile { name, bio, avatar } => {
                for (key, value) in [("name", name.trim()), ("bio", bio.as_str())] {
                    row.SetNamedValue(&key.into(), &JsonValue::CreateStringValue(&value.into())?)?;
                }
                row.SetNamedValue(
                    &"avatar".into(),
                    &JsonValue::CreateNumberValue(*avatar as f64)?,
                )?;
            }
            Self::Preferences(p) => {
                for (key, value) in [
                    ("resolution", p.resolution),
                    ("fps", p.fps),
                    ("mbps", p.mbps),
                    ("volume", p.volume.into()),
                    ("system_gain", p.gains[0].into()),
                    ("mic_gain", p.gains[1].into()),
                ] {
                    row.SetNamedValue(&key.into(), &JsonValue::CreateNumberValue(value.into())?)?;
                }
                row.SetNamedValue(
                    &"reduced".into(),
                    &JsonValue::CreateBooleanValue(p.reduced)?,
                )?;
            }
        }
        Ok(row)
    }

    fn decode(table: SyncTable, row: &JsonObject) -> Result<Self> {
        let value = match table {
            SyncTable::Profile => Self::Profile {
                name: row.GetNamedString(&"name".into())?.to_string(),
                bio: row.GetNamedString(&"bio".into())?.to_string(),
                avatar: number(row, "avatar")? as usize,
            },
            SyncTable::Preferences => Self::Preferences(Preferences {
                resolution: number(row, "resolution")?,
                fps: number(row, "fps")?,
                mbps: number(row, "mbps")?,
                volume: number(row, "volume")?.try_into()?,
                gains: [
                    number(row, "system_gain")?.try_into()?,
                    number(row, "mic_gain")?.try_into()?,
                ],
                reduced: row.GetNamedBoolean(&"reduced".into())?,
            }),
        };
        value.validate()?;
        Ok(value)
    }
}

enum Action {
    Save(Snapshot),
    Fetch(SyncTable),
}
enum Event {
    Ready(String),
    Saved,
    Received(Option<Snapshot>),
    Failed(&'static str),
    End(&'static str),
}

async fn perform(account: &Account, action: Action) -> Result<Event> {
    match action {
        Action::Save(data) => {
            account.save(data.table(), data.encode()?).await?;
            Ok(Event::Saved)
        }
        Action::Fetch(table) => {
            let row = account.fetch(table).await?;
            Ok(Event::Received(
                row.as_ref()
                    .map(|r| Snapshot::decode(table, r))
                    .transpose()?,
            ))
        }
    }
}

// The worker exclusively owns the session. Only explicit button clicks queue requests.
fn worker(
    email: String,
    password: String,
    commands: Receiver<Action>,
    events: &Sender<Event>,
) -> Result<()> {
    let Ok(Some(api)) = Supabase::load() else {
        events
            .send(Event::End(
                "Confira a URL e a chave publicável na configuração local do Supabase.",
            ))
            .ok();
        return Ok(());
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let result = rt.block_on(Account::login(api, &email, &password));
    drop(password);
    drop(email);
    let Ok(account) = result else {
        events
            .send(Event::End(
                "Falha ao entrar. Confira conexão, projeto, e-mail e senha.",
            ))
            .ok();
        return Ok(());
    };
    if events
        .send(Event::Ready(account.email().to_owned()))
        .is_err()
    {
        return Ok(());
    }
    loop {
        if account.expired() {
            events
                .send(Event::End("Sessão expirada. Entre novamente."))
                .ok();
            break;
        }
        match commands.recv_timeout(Duration::from_secs(1)) {
            Ok(action) => {
                let result = match rt.block_on(perform(&account, action)) {
                    Ok(event) => event,
                    Err(err) if Account::unauthorized(&err) => {
                        let _ = events.send(Event::End("Sessão não autorizada. Entre novamente."));
                        break;
                    }
                    Err(_) => Event::Failed(
                        "Não foi possível sincronizar. Confira a conexão e o acesso às tabelas.",
                    ),
                };
                if events.send(result).is_err() {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    Ok(())
}

struct Connection {
    commands: Sender<Action>,
    events: Receiver<Event>,
}

#[derive(Default)]
pub(super) struct Cloud {
    email: String,
    password: String,
    connection: Option<Connection>,
    ready: bool,
    busy: bool,
    preview: Option<Snapshot>,
    message: &'static str,
}

impl Cloud {
    fn login(&mut self) {
        let (commands, rx) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        let password = std::mem::take(&mut self.password);
        let email = self.email.trim().to_owned();
        if email.is_empty() || password.is_empty() {
            self.message = "Informe e-mail e senha.";
            return;
        }
        if std::thread::Builder::new()
            .name("telei-sync".into())
            .spawn(move || {
                if worker(email, password, rx, &tx).is_err() {
                    let _ = tx.send(Event::End("Falha ao iniciar a sincronização."));
                }
            })
            .is_err()
        {
            self.message = "Falha ao iniciar a sincronização.";
            return;
        }
        self.connection = Some(Connection { commands, events });
        self.busy = true;
        self.message = "";
    }

    fn queue(&mut self, action: Action) {
        if !self.ready || self.busy {
            return;
        }
        if let Action::Save(data) = &action
            && data.validate().is_err()
        {
            self.message = "Confira os campos antes de enviar.";
            return;
        }
        if self
            .connection
            .as_ref()
            .is_some_and(|c| c.commands.send(action).is_ok())
        {
            self.busy = true;
            self.message = "";
            self.preview = None;
        }
    }

    pub(super) fn poll(&mut self, settings: bool) {
        if !settings {
            self.password.clear();
        }
        let Some(connection) = &self.connection else {
            return;
        };
        let event = match connection.events.try_recv() {
            Ok(e) => e,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Event::End("Sessão encerrada."),
        };
        self.busy = false;
        self.message = match event {
            Event::Ready(email) => {
                self.email = email;
                self.ready = true;
                "Conta conectada. Escolha o que sincronizar."
            }
            Event::Saved => "Cópia salva no Supabase.",
            Event::Received(None) => "Nenhuma cópia disponível para esta conta.",
            Event::Received(Some(data)) => {
                self.preview = Some(data);
                "Confira a cópia antes de aplicar."
            }
            Event::Failed(message) => message,
            Event::End(message) => {
                *self = Self::default();
                message
            }
        }
    }
}

impl Online {
    fn apply_preview(&mut self, m: &mut Model, ctx: &egui::Context) {
        let Some(data) = self.cloud.preview.take() else {
            return;
        };
        self.cloud.message = match data {
            Snapshot::Profile { name, bio, avatar } if self.view.is_some() => {
                self.name = name;
                self.bio = bio;
                self.avatar = avatar;
                "Rascunho preenchido. Use “Salvar perfil” para atualizar sua conta."
            }
            Snapshot::Preferences(p) if m.live.is_none() && m.page == Page::Settings => {
                if p.apply(m) {
                    ctx.style_mut(|s| s.animation_time = if m.reduced { 0. } else { 0.15 });
                    "Preferências aplicadas neste PC."
                } else {
                    "Preferências inválidas."
                }
            }
            _ => "O contexto mudou. Consulte a cópia novamente.",
        }
    }

    pub(super) fn cloud_settings(&mut self, ui: &mut Ui, m: &mut Model) {
        ui.separator();
        heading(ui, "Sincronização opcional");
        ui.label(soft("Entre separadamente para consultar ou salvar uma cópia. Suas mensagens e amizades já ficam na conta Telei."));
        let cloud = &mut self.cloud;
        if cloud.connection.is_none() {
            field(ui, &mut cloud.email, "E-mail da conta Supabase", 254, false);
            field(ui, &mut cloud.password, "Senha", 512, true);
            if primary(ui, "Entrar no Supabase") {
                cloud.login();
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                if cloud.ready {
                    ui.label(format!("Conta Supabase ativa · {}", cloud.email));
                } else {
                    ui.label("Entrando…");
                }
                if ui.button("Sair do Supabase neste PC").clicked() {
                    *cloud = Cloud::default();
                }
            });
        }
        if cloud.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Aguarde…");
            });
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if cloud.ready && !cloud.busy && cloud.preview.is_none() {
            ui.label(soft(
                "Enviar substitui a cópia desta conta. Consultar permite revisar antes de aplicar.",
            ));
            ui.label("Preferências · vídeo, volume, ganhos e movimento");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Enviar preferências").clicked() {
                    cloud.queue(Action::Save(Snapshot::Preferences(
                        Preferences::from_model(m),
                    )));
                }
                if ui.button("Consultar preferências").clicked() {
                    cloud.queue(Action::Fetch(SyncTable::Preferences));
                }
            });
            if self.view.is_some() {
                ui.label("Perfil em edição · nome, avatar e Sobre mim");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Enviar perfil").clicked() {
                        cloud.queue(Action::Save(Snapshot::Profile {
                            name: self.name.clone(),
                            bio: self.bio.clone(),
                            avatar: self.avatar,
                        }));
                    }
                    if ui.button("Consultar perfil").clicked() {
                        cloud.queue(Action::Fetch(SyncTable::Profile));
                    }
                });
            } else {
                ui.label(soft(
                    "Entre em uma conta Telei para sincronizar o perfil.",
                ));
            }
        }
        if !cloud.message.is_empty() {
            ui.label(soft(cloud.message));
        }
        if let Some(data) = &cloud.preview {
            let (label, allowed) = match data {
                Snapshot::Profile { name, bio, avatar } => {
                    ui.label(format!("{name} · Avatar {} · {bio}", avatar + 1));
                    ("Preencher perfil em edição", self.view.is_some())
                }
                Snapshot::Preferences(p) => {
                    ui.label(format!(
                        "{}p · {} fps · {} Mbps · Volume {}% · Sistema {}% · Microfone {}% · Movimento reduzido {}",
                        p.resolution, p.fps, p.mbps, p.volume, p.gains[0], p.gains[1],
                        if p.reduced { "sim" } else { "não" }
                    ));
                    if m.live.is_some() {
                        ui.label("Encerre a transmissão para aplicar.");
                    }
                    ("Aplicar neste PC", m.live.is_none())
                }
            };
            let apply = ui.add_enabled(allowed, egui::Button::new(label)).clicked();
            if ui.button("Descartar cópia recebida").clicked() {
                cloud.preview = None;
                cloud.message = "";
            }
            if apply {
                self.apply_preview(m, ui.ctx());
            }
        }
    }
}
