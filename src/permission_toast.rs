use crate::{
    control::Grant,
    session::{Access, Live},
};
use eframe::egui::*;

#[derive(Default)]
pub struct PermissionToast {
    pending: Option<u64>,
    grant: Grant,
}

impl PermissionToast {
    pub fn show(&mut self, ctx: &Context, live: &Live) {
        let request = {
            let room = live.room.lock().unwrap();
            room.peers.iter().find(|p| p.request).map(|p| {
                (
                    p.id,
                    p.name.clone(),
                    p.fingerprint.clone(),
                    room.controller().is_some(),
                )
            })
        };
        let Some((id, name, code, busy)) = request else {
            self.pending = None;
            return;
        };
        if self.pending != Some(id) {
            self.pending = Some(id);
            self.grant = Grant::default();
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(
                UserAttentionType::Informational,
            ));
        }
        let mut answer = None;
        Area::new(Id::new(("control-request", id)))
            .anchor(Align2::RIGHT_TOP, [-18., 70.])
            .order(Order::Foreground)
            .movable(false)
            .show(ctx, |ui| {
                Frame::popup(ui.style())
                    .inner_margin(16)
                    .corner_radius(14)
                    .fill(Color32::from_rgb(35, 30, 53))
                    .stroke(Stroke::new(1.0f32, Color32::from_rgb(152, 122, 212)))
                    .show(ui, |ui| {
                        ui.set_width(322.);
                        ui.spacing_mut().item_spacing = vec2(12., 9.);
                        ui.label(
                            RichText::new(format!("{name} pediu controle"))
                                .strong()
                                .size(16.)
                                .color(Color32::WHITE),
                        );
                        ui.label(format!("Confira o código {code} por voz."));
                        if busy {
                            ui.label(
                                "Use F8 para revogar o controle atual antes de permitir outro.",
                            );
                        } else {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut self.grant.mouse, "Mouse");
                                ui.checkbox(&mut self.grant.keys, "Teclado");
                            });
                            ui.label("F8 revoga o acesso. O teclado atua na janela em foco.");
                        }
                        ui.horizontal(|ui| {
                            if ui.add_sized([150., 34.], Button::new("Recusar")).clicked() {
                                answer = Some(Grant::default());
                            }
                            ui.add_enabled_ui(!busy && self.grant.any(), |ui| {
                                if ui
                                    .add_sized(
                                        [150., 34.],
                                        Button::new("Permitir")
                                            .fill(Color32::from_rgb(104, 65, 190)),
                                    )
                                    .clicked()
                                {
                                    answer = Some(self.grant);
                                }
                            });
                        });
                    });
            });
        if let Some(grant) = answer {
            let mut room = live.room.lock().unwrap();
            if room.peers.iter().any(|p| p.id == id && p.request) {
                room.decide(id, Access::Allowed(grant));
            }
            self.pending = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Peer;

    #[test]
    fn toast_selections_never_follow_a_reused_slot() {
        let ctx = Context::default();
        let live = Live::new(&ctx, vec![]);
        let mut toast = PermissionToast::default();
        let (access, _) = tokio::sync::watch::channel(Access::Allowed(Grant::default()));
        live.room.lock().unwrap().peers.push(Peer {
            id: 1,
            name: "Lu".into(),
            fingerprint: "ABCD".into(),
            access,
            request: true,
            link: String::new(),
            report: Default::default(),
        });
        let draw = |toast: &mut PermissionToast| {
            let _ = ctx.run(RawInput::default(), |ctx| toast.show(ctx, &live));
        };
        draw(&mut toast);
        toast.grant.mouse = true;
        draw(&mut toast);
        assert!(toast.grant.mouse);
        live.room.lock().unwrap().peers[0].id = 2;
        draw(&mut toast);
        assert_eq!(toast.pending, Some(2));
        assert!(!toast.grant.any());
        live.room.lock().unwrap().remove(2);
        draw(&mut toast);
        assert_eq!(toast.pending, None);
    }
}
