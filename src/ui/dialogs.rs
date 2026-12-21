use super::*;
fn para(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).color(SOFT).size(14.));
    ui.add_space(5.);
}
fn choice(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::hover());
    let b = hit(ui, r, label, label);
    let p = ui.painter();
    card(
        p,
        r,
        9,
        if b.hovered() { FIELD } else { BG },
        if selected { AMBER } else { EDGE },
    );
    text(
        p,
        r.left() + 15.,
        r.center().y,
        label,
        face(14.),
        if selected { AMBER } else { WHITE },
    );
    if selected {
        glyph(p, r.right() - 25., r.center().y, ic::CHECK, 19., AMBER);
    }
    b.clicked()
}
fn primary(ui: &mut Ui, title: &str, ico: &str) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.), Sense::hover());
    action(ui, r, title, ico, title, true)
}
impl Studio {
    pub(super) fn dialogs(&mut self, ctx: &Context) {
        let Some(dialog) = self.dialog else {
            return;
        };
        let title = match dialog {
            Dialog::Help => "Como funciona",
            Dialog::People => "Participantes",
            Dialog::Grant(_) => "Permitir controle",
            Dialog::Screens => "Fonte de vídeo",
            Dialog::Fps => "Quadros por segundo",
            Dialog::Size => "Resolução",
            Dialog::Apps => "Áudio por aplicativo",
            Dialog::Remote => "Controle remoto",
            Dialog::Rate => "Taxa de bits",
            Dialog::Error => "Algo deu errado",
        };
        let frame = Frame::new()
            .fill(PANEL)
            .stroke(Stroke::new(1.0f32, EDGE))
            .corner_radius(18)
            .inner_margin(26);
        let resp=Modal::new(Id::new(("dialog",title))).frame(frame).show(ctx,|ui|{
            ui.set_width(424.);
            ui.horizontal(|ui|{
                ui.heading(RichText::new(title).font(face(23.)));
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if ui.button(RichText::new(ic::X).size(18.)).clicked(){self.dialog=None;}
                });
            });
            ui.add_space(6.);
            ScrollArea::vertical().max_height((ctx.content_rect().height()-160.).max(240.)).show(ui,|ui|{
                ui.set_width(424.);
                match dialog{
                    Dialog::Error=>{para(ui,&self.error);if primary(ui,"Voltar",""){self.dialog=None;}}
                    Dialog::Help=>{
                        ui.label(RichText::new("01    Prepare a tela").font(face(16.)));
                        para(ui,"Escolha um monitor inteiro e confira a prévia. O Telei tenta ocultar a própria janela da captura. Feche dados sensíveis e silencie notificações antes de transmitir.");
                        ui.label(RichText::new("02    Convide seus amigos").font(face(16.)));
                        para(ui,"Inicie a transmissão e envie o convite em particular. No outro PC, abra Assistir e cole o convite. Antes de aceitar, compare o código mostrado nos dois computadores por voz.");
                        ui.label(RichText::new("03    Fique no controle").font(face(16.)));
                        para(ui,"Autorize apenas pessoas de confiança. Mouse e teclado dão acesso a outros programas do computador. Use F8 para retirar as permissões. Encerrar a transmissão invalida o convite.");
                        para(ui,"Uma conexão pode usar relays da n0. O convite inclui endereços de rede. RTT mede ida e volta de rede, sem incluir captura, decodificação ou exibição.");
                    }
                    Dialog::Remote=>{
                        para(ui,"Todos começam como espectadores. Com a transmissão ativa, abra Participantes e escolha quem pode controlar seu computador.");
                        for (ico,name,desc) in [(ic::MOUSE,"Mouse","Mover, clicar e rolar no monitor compartilhado."),(ic::KEYBOARD,"Teclado","Digitar e usar atalhos na janela ativa do PC.")]{
                            ui.label(RichText::new(format!("{ico}   {name}")).font(face(16.)));para(ui,desc);
                        }
                        para(ui,"Apenas uma pessoa por vez. Pressione F8 para retomar o controle, mesmo com o Telei minimizado.");
                        if primary(ui,"Entendi",ic::CHECK){self.dialog=None;}
                    }
                    Dialog::People=>self.people(ui),
                    Dialog::Grant(id)=>self.authorize(ui,id),
                    Dialog::Apps=>self.apps(ui),
                    Dialog::Screens=>{
                        para(ui,"Todo o conteúdo do monitor selecionado poderá ser visto.");
                        if self.displays.is_empty(){para(ui,"Nenhuma tela disponível. Reconecte o monitor e tente novamente.");}
                        for (i,d) in self.displays.clone().iter().enumerate(){
                            if choice(ui,&format!("Monitor {}    ·    {} × {}{}",i+1,d.w,d.h,if d.x==0&&d.y==0{"    ·    Principal"}else{""}),i==self.selected){
                                self.selected=i;
                                self.quality=self.quality.min(d.w.min(d.h));
                                self.change(ctx);
                            }
                        }
                    }
                    Dialog::Size=>{
                        para(ui,"Preserva a proporção da tela e limita a saída a 2560 × 1440 ou equivalente em retrato.");
                        if let Some(&d)=self.displays.get(self.selected){
                            let mut previous=0;
                            for limit in [720,1080,1440]{
                                let (w,h)=d.dimensions(limit);
                                if w==previous{continue;}previous=w;
                                if choice(ui,&format!("{}p     ·    {w} × {h}",w.min(h)),d.dimensions(self.quality)==(w,h)){
                                    self.quality=limit;self.recommend();self.change(ctx);
                                }
                            }
                        }
                    }
                    Dialog::Fps=>{
                        para(ui,"60 fps favorece jogos e movimento. Use 30 fps para reduzir o uso de CPU e de rede.");
                        for rate in [30,60]{
                            if choice(ui,&format!("Até {rate} fps"),rate==self.fps){self.fps=rate;self.recommend();self.change(ctx);}
                        }
                    }
                    Dialog::Rate=>{
                        para(ui,"Taxa alvo do H.264 por espectador. Reserve mais 1,6 Mb/s para áudio estéreo e margem para variações da rede.");
                        if self.live(){para(ui,&format!("{} Mb/s por pessoa. Encerre a transmissão para ajustar.",self.bitrate));}
                        else{for rate in [4,8,12,18,24,36,50]{if choice(ui,&format!("{rate} Mb/s"),rate==self.bitrate){self.bitrate=rate;self.dialog=None;}}}
                    }
                }
            });
        });
        if resp.should_close() && self.dialog == Some(dialog) {
            self.dialog = None;
        }
    }
    fn recommend(&mut self) {
        self.bitrate = match (self.quality, self.fps) {
            (0..=720, 30) => 4,
            (0..=720, _) => 8,
            (721..=1080, 30) => 12,
            (721..=1080, _) => 18,
            (_, 30) => 24,
            _ => 36,
        };
    }
    fn change(&mut self, ctx: &Context) {
        if self.preview {
            self.start(ctx, true);
        }
        self.dialog = None;
    }
    fn apps(&mut self, ui: &mut Ui) {
        para(
            ui,
            "Ao ativar um aplicativo, o áudio geral é desligado. Cada seleção inclui os processos filhos. Você pode manter o microfone ligado.",
        );
        if self.programs.is_empty() {
            para(
                ui,
                "Nenhum aplicativo de áudio encontrado. Reproduza um som e clique em Atualizar.",
            );
        }
        let mut dirty = false;
        for src in &self.programs {
            let Source::App(pid, name) = src else {
                continue;
            };
            let which = self.tracks.iter().position(|t| t.source == *src);
            let mut on = which.is_some_and(|i| self.tracks[i].on);
            let (r, _) = ui.allocate_exact_size(
                vec2(ui.available_width(), if on { 74. } else { 45. }),
                Sense::hover(),
            );
            let p = ui.painter().clone();
            let y = r.top() + 22.;
            fitted(
                &p,
                r.left() + 4.,
                y,
                &format!("{name}  ·  {pid}"),
                340.,
                face(14.),
                WHITE,
            );
            if toggle(
                ui,
                center(r.right() - 25., y, 40., 22.),
                *pid,
                name,
                &mut on,
            ) {
                dirty = true;
                if on {
                    self.tracks[0].on = false;
                }
                if let Some(i) = which {
                    self.tracks[i].on = on;
                } else {
                    self.tracks.push(Track::new(src.clone(), true));
                }
            }
            if on && let Some(i) = which {
                let t = &mut self.tracks[i];
                let before = t.gain;
                gain(
                    ui,
                    rect(r.left() + 9., y + 18., r.width() - 80., 20.),
                    ("app", *pid),
                    &mut t.gain,
                    t.peak,
                    true,
                );
                dirty |= t.gain != before;
                right(
                    &p,
                    r.right() - 6.,
                    y + 28.,
                    format!("{}%", t.gain),
                    normal(13.),
                    SOFT,
                );
            }
            line(&p, r.left(), r.bottom(), r.width());
        }
        if dirty {
            self.sync_tracks();
        }
        if ui.button("Atualizar").clicked() {
            self.load_programs();
        }
        if primary(ui, "Concluir", ic::CHECK) {
            self.dialog = None;
        }
    }
    fn people(&mut self, ui: &mut Ui) {
        let Some(l) = self.session.clone() else {
            return;
        };
        let mut room = l.room.lock().unwrap();
        if room.peers.is_empty() {
            para(
                ui,
                "Aguardando amigos. Copie o convite na tela do estúdio e envie em particular.",
            );
            return;
        }
        if room.controller().is_some() {
            para(
                ui,
                "Controle remoto ativo. Pressione F8 para revogar todas as permissões.",
            );
            if primary(ui, "Revogar controle", ic::SHIELD_CHECK) {
                room.revoke();
            }
        } else {
            para(
                ui,
                "Confirme o código por voz com cada amigo. O nome é informado por quem está entrando.",
            );
        }
        let mut decision = None;
        for peer in &room.peers {
            let id = peer.id;
            ui.separator();
            ui.label(
                RichText::new(format!("{}    ·    {}", peer.name, peer.fingerprint))
                    .font(face(15.)),
            );
            match peer.status() {
                Access::Pending => {
                    para(ui, "Quer assistir à sua tela.");
                    ui.horizontal(|ui| {
                        if room.controller().is_none()
                            && ui.button(RichText::new("Aceitar").color(MINT)).clicked()
                        {
                            decision = Some((id, Access::Allowed(Grant::default())));
                        }
                        if ui.button("Recusar").clicked() {
                            decision = Some((id, Access::Denied));
                        }
                    });
                }
                Access::Allowed(g) => {
                    let label = match (g.mouse, g.keys) {
                        (true, true) => "Mouse e teclado",
                        (true, false) => "Mouse",
                        (false, true) => "Teclado",
                        _ if peer.request => "Pediu controle",
                        _ => "Assistindo",
                    };
                    para(ui, &format!("{label}   ·   {}", peer.link));
                    ui.horizontal_wrapped(|ui| {
                        if room.controller().is_none() && ui.button("Dar controle").clicked() {
                            self.grant = Default::default();
                            self.dialog = Some(Dialog::Grant(id));
                        }
                        if peer.request && ui.button("Negar pedido").clicked() {
                            decision = Some((id, Access::Allowed(g)));
                        }
                        if ui.button(RichText::new("Remover").color(DANGER)).clicked() {
                            decision = Some((id, Access::Denied));
                        }
                    });
                }
                Access::ViewOnly => {
                    para(ui, "Janela · Somente visualização");
                    if ui.button("Remover").clicked() {
                        decision = Some((id, Access::Denied));
                    }
                }
                Access::Denied => {}
            }
        }
        if let Some((id, a)) = decision {
            room.decide(id, a);
            self.dialog = None;
        }
    }
    fn authorize(&mut self, ui: &mut Ui, id: u64) {
        let Some(l) = self.session.clone() else {
            return;
        };
        let mut room = l.room.lock().unwrap();
        let Some(p) = room.peers.iter().find(|p| p.id == id) else {
            self.dialog = None;
            return;
        };
        ui.label(RichText::new(format!("{}    ·    {}", p.name, p.fingerprint)).font(face(16.)));
        para(
            ui,
            "Autorize apenas se confiar nessa pessoa. Ela poderá interagir com outros programas e dados deste PC. O teclado atua na janela em foco, inclusive em outra tela.",
        );
        if choice(ui, "Mouse", self.grant.mouse) {
            self.grant.mouse ^= true;
        }
        if choice(ui, "Teclado", self.grant.keys) {
            self.grant.keys ^= true;
        }
        para(ui, "Pressione F8 a qualquer momento para revogar.");
        if self.grant.any() && primary(ui, "Autorizar agora", ic::SHIELD_CHECK) {
            room.decide(id, Access::Allowed(self.grant));
            self.dialog = None;
        }
        if ui.button("Voltar").clicked() {
            self.dialog = Some(Dialog::People);
        }
    }
}
