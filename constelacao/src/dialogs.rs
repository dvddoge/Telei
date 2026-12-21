use super::*;
use Panel::Access;
use Panel::*;

impl App {
    pub fn dialog(&mut self, ctx: &Context, panel: Panel) {
        if let Some(i) = [Source, Quality, Mixer, Preview]
            .iter()
            .position(|&v| v == panel)
            && self.m.live.is_none()
        {
            self.studio(ctx, i);
            return;
        }
        let (title, icon_name, height) = match panel {
            Source => ("O que você quer transmitir?", ic::SCREENCAST, 358.),
            Quality => ("Qualidade da transmissão", ic::SLIDERS_HORIZONTAL, 316.),
            Mixer | MixSettings => ("Mixer de áudio", ic::FADERS, 354.),
            Preview => ("Prévia da transmissão", ic::MONITOR_PLAY, 365.),
            People => (
                "Participantes",
                ic::USERS_THREE,
                60. * self.m.members().len() as f32 + 12.,
            ),
            Controls => (
                "Controle remoto",
                ic::SHIELD_CHECK,
                if self.m.live.is_none() {
                    158.
                } else if !self.m.real {
                    246.
                } else {
                    246f32.max(
                        120. + 80.
                            * self
                                .m
                                .access
                                .iter()
                                .filter(|a| **a != crate::model::Access::Outside)
                                .count() as f32,
                    )
                },
            ),
            Access(_) => ("Permissões de controle", ic::CURSOR_CLICK, 246.),
            Devices => ("Voz e áudio", ic::HEADPHONES, 216.),
            Options => ("Opções da chamada", ic::DOTS_THREE, 310.),
            Mic => ("Testar microfone local", ic::MICROPHONE, 145.),
            Help => ("Ajuda e atalhos", ic::KEYBOARD, 356.),
            Link => ("Conexão", ic::CELL_SIGNAL_FULL, 158.),
            NewGroup => ("Criar comunidade", ic::PLANET, 137.),
            Channel(voice) => (
                if voice {
                    "Novo canal de voz"
                } else {
                    "Novo canal de texto"
                },
                if voice { ic::SPEAKER_HIGH } else { ic::HASH },
                132.,
            ),
            Invite if self.m.real => ("Convite da transmissão", ic::LINK, 171.),
            Invite => (
                "Convidar amigos",
                ic::USER_PLUS,
                72. + self.m.people.iter().filter(|x| x.friend).count() as f32 * 60.,
            ),
            Join => ("Entrar com convite", ic::LINK, 183.),
            Edit => ("Editar perfil", ic::USER_CIRCLE, 311.),
            Add => ("Adicionar amigo", ic::USER_PLUS, 130.),
            Leave => ("Sair da chamada?", ic::PHONE_DISCONNECT, 94.),
            Change(_) => ("Trocar de sala?", ic::SPEAKER_HIGH, 94.),
            End => ("Encerrar transmissão?", ic::STOP_CIRCLE, 94.),
        };
        let screen = ctx.content_rect();
        let width = (screen.width() - 42.).min(574.);
        let top = if screen.height() < 620. { 106. } else { 133. };
        let height_window = (height + top + 85.).min(screen.height() - 32.);
        let id = Id::new(("modal", panel));
        let modal=Modal::new(id).area(Modal::default_area(id).fade_in(false))
            .frame(Frame::NONE).backdrop_color(Color32::from_rgba_premultiplied(5,3,14,184))
            .show(ctx,|ui|{
            let (_,anchor)=ui.allocate_space(vec2(width,height_window));
            let offset=if self.m.reduced{0.}else{self.motion.sheet_offset(self.previous)};
            let b=anchor.translate(vec2(0.,offset));
            let x=b.left()+26.;let y=b.top();let w=width-52.;let end=x+w;
            let p=ui.painter().clone();
            gradient(&p,b,22.,rgb(0x211d31),rgb(0x181622),false);
            let (theme,caption)=match panel{
                Controls|Access(_)=>(4,"PRIVACIDADE"),Edit=>(self.m.edit_avatar,"IDENTIDADE"),
                Add|Invite|Join=>(1,"AMIGOS"),People|Options|Channel(_)|NewGroup=>(0,"COMUNIDADE"),
                End|Change(_)|Leave=>(3,"CHAMADA"),Mic|Devices|MixSettings|Mixer=>(2,"ÁUDIO"),_=>(4,"TELEI")
            };
            let hero=r(b.left()+1.,y+1.,width-2.,top-9.);
            self.sky.scene(&p,hero,theme,21.,Scene::Planet,[0.93,1.68],1.28);
            gradient(&p,hero,21.,rgb(0x201832),CLEAR,true);
            gradient(&p,hero,21.,CLEAR,rgb(0x201c2f),false);
            let cy=y+top*0.45;
            let at=pos2(end-90.,cy-1.);
            let color=COLORS[theme];
            match panel{
                Controls|Access(_)=>{
                    let current=self.m.controller().and_then(|i|if let crate::model::Access::Watching(g)=self.m.access[i]{Some(g)}else{None}).unwrap_or_default();
                    devices(&p,at,if top<110.{0.71}else{0.83},if panel==Controls{current}else{self.m.rights},self.clock)
                }
                Edit|Add|People=>{
                    let id=if panel==Add{1}else{0};
                    let size=top*0.81;
                    orbit(&p,at,vec2(size*0.72,size*0.355),-0.31,self.clock*0.61,color);
                    if panel==Edit{self.sky.paint(&p,center(at.x,at.y,size,size),theme,0.,0.,[0.;4],[0.,1.,0.,2.])}
                    else{self.floating(&p,at,size,id);}
                }
                Invite|Join=>letter(&p,at,top/130.,self.clock),
                Devices|MixSettings|Mixer|Mic=>capsule(&p,at,top/136.,self.clock,self.m.mic,if self.m.mic{self.levels[0][1]}else{0.}),
                Help=>devices(&p,at,top/164.,Rights::default(),self.clock),
                _=>satellite(&p,at+vec2(0.,6.),top*1.02,self.clock,color)
            }
            card(&p,b,22,CLEAR,rgb(0x57506d));
            icon(&p,x+10.,cy-20.,icon_name,18.,color);
            eyebrow(&p,x+28.,cy-20.,caption,color);
            crate::illustration::title(&p,x,cy+16.,w-172.,title,24.,FG);
            if close(ui,end+1.,y+28.){self.act(Action::Close)}
            let view=r(x,y+top,w,height_window-top-85.);
            let mut footer=("Concluir",Action::Close,Quiet);
            let mut back=if matches!(panel,Access(_)){Some("Voltar")}else{None};
            scroll(ui,view,("body",panel),height,|u,a|{
                let y=a.top();let p=u.painter().clone();
                match panel{
                    Source|Preview|Quality=>unreachable!("etapas tratadas no estúdio"),
                    Mixer|MixSettings=>self.mixer(u,a.shrink2(vec2(3.,11.))),
                    Invite if self.m.real && self.m.live.is_none()=>{
                        paragraph(&p,x,y+18.,w-4.,"Inicie uma transmissão para gerar um convite privado. Para assistir à tela de outra pessoa, use o convite que ela enviou.",SOFT);
                        if btn(u,r(x,y+100.,186.,42.),"join-stream",ic::LINK,"Usar convite",Quiet){
                            self.act(Action::Open(Join));
                        }
                        footer=if self.m.voice.is_some() && self.m.connected() {
                            ("Transmitir tela",Action::Open(Source),Primary)
                        }else{
                            ("Abrir chamada",Action::Voice(self.m.voice.unwrap_or((0,0))),Primary)
                        };
                    }
                    Invite if self.m.real=>{
                        text(&p,x,y+17.,format!("Transmissão  ·  {}",self.bridge.link),bold(16.),MINT);
                        paragraph(&p,x,y+43.,w-4.,"Envie o convite em particular. Ele contém endereços de rede. Confira o código com a pessoa antes de aceitar.",SOFT);
                        if !self.bridge.invite_ready {
                            text(&p,x,y+126.,"Preparando convite…",normal(14.),SOFT);
                            u.ctx().request_repaint_after(Duration::from_millis(100));
                        } else if btn(u,r(x,y+105.,203.,43.),"copy",ic::COPY,"Copiar convite",Primary){
                            self.bridge.copy(u.ctx(),&mut self.m);
                        }
                        footer=("Ver espectadores",Action::Open(Controls),Quiet);
                    }
                    People|Invite=>{
                        let inviting=panel==Invite;
                        let ids:Vec<_>=if inviting{self.m.people.iter().enumerate().filter(|(_,v)|v.friend).map(|(i,_)|i).collect()}else{self.m.members()};
                        if inviting{
                            let box1=r(x,y+1.,w,49.);
                            card(&p,box1,12,rgb(0x151122),LINE);
                            text(&p,x+15.,y+25.,"Convite local  ·  Sem envio externo",normal(13.),SOFT);
                            if btn(u,r(end-134.,y+7.,128.,37.),"copy",ic::COPY,"Copiar",Quiet){
                                u.ctx().copy_text(crate::model::ROOM_CODE.into());self.m.notify("Código local copiado");
                            }
                        }
                        for (j,i) in ids.into_iter().enumerate(){
                            let cy=y+30.+j as f32*60.+if inviting{65.}else{0.};
                            let person=&self.m.people[i];
                            self.art.avatar(&p,x+24.,cy,37.,person.avatar,self.levels.get(i).map_or(0.,|v|v[1]));
                            fit(&p,x+57.,cy-10.,w-206.,&person.name,bold(15.),FG);
                            fit(&p,x+57.,cy+11.,w-206.,if i==0{"Você"}else{&person.status},normal(12.),SOFT);
                            let sent=self.m.invited.contains(&i);
                            if btn(u,r(end-125.,cy-18.,123.,36.),("participant",i),"",if inviting{if sent{"Cancelar"}else{"Convidar"}}else{"Ver perfil"},if sent&&inviting{Selected}else{Quiet}){
                                self.act(if inviting{if sent{Action::CancelInvite(i)}else{Action::Invite(i)}}else{Action::Go(Page::Profile(i))})
                            }
                        }
                        if !inviting{footer=("Convidar",Action::Open(Invite),Primary);}
                    }
                    Controls=>{
                        if self.m.live.is_none(){
                            self.art.avatar(&p,x+36.,y+36.,61.,0,0.);
                            text(&p,x+84.,y+23.,"Mouse e teclado bloqueados",bold(17.),FG);
                            text(&p,x+84.,y+49.,"Você decide quem pode controlar.",normal(14.),SOFT);
                            paragraph(&p,x+2.,y+89.,w-5.,"As permissões aparecem ao transmitir. Aceite a pessoa como espectadora antes de liberar o controle. F8 revoga os dois acessos.",SOFT);
                        }else{
                            paragraph(&p,x+2.,y,w-4.,if self.bridge.view_only {"Confira o código por voz antes de aceitar. Janelas permitem somente visualização."}else{"Confira o código por voz. Só uma pessoa pode controlar por vez. F8 revoga mouse e teclado."},SOFT);
                            let mut cy=y+90.;
                            for (i,a) in self.m.access.into_iter().enumerate(){
                                if a==crate::model::Access::Outside{continue}
                                let peer=&self.bridge.viewers[i];
                                let peer_id=peer.id;
                                if self.m.real {icon(&p,x+24.,cy,ic::USER,20.,IRIS)} else {self.art.avatar(&p,x+24.,cy,39.,self.m.people[i].avatar,0.);}
                                fit(&p,x+56.,cy-12.,w-270.,if self.m.real{&peer.name}else{self.m.name(i)},bold(15.),FG);
                                let watch=if let crate::model::Access::Watching(g)=a{g.label()}else{"Quer assistir"};
                                let info=if self.m.real {format!("{}   ·   {}",peer.fingerprint,if peer.request{"Pediu controle"}else{watch})} else {format!("{watch}   ·   {}4-2A",i+3)};
                                fit(&p,x+56.,cy+12.,w-270.,&info,normal(13.),SOFT);
                                let pending=a==crate::model::Access::Pending;
                                if self.m.real && !pending {
                                    fit(&p,x+56.,cy+31.,w-270.,&peer.route,normal(11.),DIM);
                                }
                                if (pending || !self.bridge.view_only) && btn(u,r(end-111.,cy-19.,109.,38.),("admit",i,peer.id),"",if pending{"Aceitar"}else{"Permissões"},if pending{Primary}else{Quiet}){
                                    self.act(if pending{Action::Admit(i)}else{Action::Open(Access(i))})
                                }
                                if btn(u,r(end-210.,cy-19.,94.,38.),("reject",i,peer_id),"",if pending{"Recusar"}else{"Remover"},Ghost){self.act(Action::Refuse(i))}
                                if self.m.real {line(&p,x,cy+43.,w);cy+=80.;} else {line(&p,x,cy+35.,w);cy+=74.;}
                            }
                            if cy==y+90.{mid(&p,a.center().x,y+109.,"Aguardando espectadores",bold(17.),DIM);}
                            if let Some(i)=self.m.controller(){
                                text(&p,x,y+height-18.,format!("{} tem controle",if self.m.real {&self.bridge.viewers[i].name}else{self.m.name(i)}),bold(14.),ROSE);
                                footer=("Revogar tudo  ·  F8",Action::Revoke,Danger);
                            }else{footer=("Convidar",Action::Open(Invite),Quiet)}
                        }
                    }
                    Access(i)=>{
                        let peer=&self.bridge.viewers[i];
                        if self.m.real {icon(&p,x+27.,y+26.,ic::USER,23.,IRIS)}else{self.art.avatar(&p,x+27.,y+26.,42.,self.m.people[i].avatar,0.);}
                        text(&p,x+64.,y+16.,if self.m.real {&peer.name}else{self.m.name(i)},bold(16.),FG);
                        text(&p,x+64.,y+39.,if self.m.real{format!("Espectador   ·   Código {}",peer.fingerprint)}else{format!("Espectador   ·   Código {}4-2A",i+3)},normal(13.),SOFT);
                        for (k,label) in ["Mouse","Teclado"].into_iter().enumerate(){
                            let cy=y+92.+k as f32*54.;
                            icon(&p,x+18.,cy,if k==0{ic::MOUSE}else{ic::KEYBOARD},20.,IRIS);
                            text(&p,x+43.,cy,label,bold(15.),FG);
                            let val=if k==0{self.m.rights.mouse}else{self.m.rights.keys};
                            if switch(u,end-25.,cy,label,val){self.act(if k==0{Action::Mouse}else{Action::Keyboard})}
                            line(&p,x,cy+26.,w);
                        }
                        paragraph(&p,x+2.,y+191.,w-5.,if self.m.real {"O controle é real. O teclado atua na janela em foco, inclusive em outra tela. F8 revoga o acesso."}else{"O teclado atua na janela em foco, inclusive em outra tela. Nesta demonstração, nenhum comando é enviado."},SOFT);
                        let revoking=self.m.controller()==Some(i)&&!self.m.rights.any();
                        footer=(if revoking{"Revogar controle"}else if self.m.rights.any(){"Autorizar controle"}else{"Só assistir"},Action::Apply(i),if revoking{Danger}else{Primary});
                    }
                    Options|Devices=>{
                        let buttons=if panel==Options{
                            vec![(ic::FADERS,"Voz e áudio",Action::Open(Devices)),
                                (ic::CURSOR_CLICK,"Controle remoto",Action::Open(Controls)),
                                (ic::WAVEFORM,if self.m.paused{"Retomar demonstração"}else{"Pausar demonstração"},Action::Pause),
                                (ic::CELL_SIGNAL_FULL,"Testar conexão",Action::Open(Link)),
                                (ic::GEAR_SIX,"Configurações",Action::Go(Page::Settings)),
                                (ic::KEYBOARD,"Ajuda e atalhos",Action::Open(Help))]
                        }else{
                            vec![(ic::MICROPHONE,if self.m.mic{"Desligar microfone"}else{"Testar microfone local"},Action::Mic),
                            (ic::HEADPHONES,if self.m.muted{"Ouvir demonstração"}else{"Silenciar demonstração"},Action::Mute),
                            (ic::FADERS,"Mixer da transmissão",Action::Open(MixSettings))]
                        };
                        for (i,(glyph,label,act)) in buttons.into_iter().enumerate(){
                            let row=r(x+2.,y+i as f32*51.+2.,w-4.,47.);
                            let res=hit(u,row,("option",i),label);light(&res);
                            icon(&p,x+22.,row.center().y,glyph,21.,IRIS);
                            text(&p,x+50.,row.center().y,label,bold(14.5),FG);
                            icon(&p,end-20.,row.center().y,ic::CARET_RIGHT,17.,DIM);
                            if res.clicked(){self.act(act)}
                        }
                        if panel==Devices{
                            text(&p,x+5.,y+183.,if self.sound.state.failed.load(Acquire){"Saída de áudio indisponível"}else{"Dispositivo padrão do Windows  ·  WASAPI"},normal(13.),DIM);
                        }
                    }
                    Mic=>{
                        self.art.avatar(&p,x+42.,y+37.,64.,self.m.people[0].avatar,0.8);
                        text(&p,x+94.,y+21.,"Usar a entrada padrão do Windows?",bold(16.),FG);
                        text(&p,x+94.,y+49.,"As vozes de demonstração serão pausadas.",normal(13.),SOFT);
                        paragraph(&p,x+2.,y+88.,w-5.,if self.m.real {"O teste é local. O microfone do mixer é independente e, quando ligado, envia sua voz aos espectadores."}else{"O personagem reage à sua voz neste computador. O áudio não é salvo nem enviado. Pressione Esc para desligar."},SOFT);
                        footer=("Ativar teste local",Action::Mic,Primary);back=Some("Cancelar");
                    }
                    Help=>{
                        for (i,(key,label)) in [("Ctrl + Home","Início"),("Ctrl + B","Mostrar ou ocultar canais"),("1 a 6","Focar participante"),("Espaço","Pausar ou retomar a cena"),("Ctrl + M","Teste de microfone local"),("Ctrl + D","Som da demonstração"),("F8","Revogar o controle"),("F11","Alternar tela cheia"),("Esc","Voltar ou fechar")].into_iter().enumerate(){
                            let cy=y+17.+i as f32*38.5;
                            text(&p,x+3.,cy,label,normal(14.),FG);
                            tag(&p,center(end-61.,cy,116.,27.),key,IRIS);
                        }
                    }
                    Link if self.bridge.active()=>{
                        text(&p,x,y+20.,&self.bridge.link,bold(18.),MINT);
                        fit(&p,x,y+99.,w-6.,if self.bridge.stats.is_empty() {"Aguardando vídeo…"}else{&self.bridge.stats},normal(14.),SOFT);
                        if self.m.page==Page::Watch {
                            text(&p,x,y+60.,format!("Seu código  ·  {}",self.bridge.code),bold(15.),FG);
                            text(&p,x,y+135.,if self.bridge.view_only {"Janela  ·  Somente visualização"} else {"Compare o código com o anfitrião. Esc pausa o controle."},normal(13.),SOFT);
                        }else{
                            text(&p,x,y+60.,if self.bridge.view_only {"Janela  ·  Somente visualização"}else{"Monitor inteiro"},normal(14.),FG);
                            footer=("Espectadores",Action::Open(Controls),Primary);
                        }
                    }
                    Link=>{
                        let active=matches!(self.m.page,Page::Watch)||self.m.voice.is_some();
                        let failed=!self.m.connected();
                        text(&p,x,y+20.,if !active{"Fora da sala"}else if failed{"Sem conexão"}else{"Conexão simulada"},bold(18.),if failed{ROSE}else{MINT});
                        paragraph(&p,x,y+54.,w-4.,"Teste a perda de sinal. Ao interromper, o microfone desliga e todas as permissões de controle são revogadas.",SOFT);
                        if active{
                            text(&p,x,y+128.,"Nenhum dado sai deste computador.",normal(13.),DIM);
                            footer=if failed{("Reconectar",Action::Retry,Primary)}else{("Simular falha",Action::Interrupt,Danger)};
                            back=Some("Cancelar");
                        }
                    }
                    Join if self.m.real=>{
                        text(&p,x,y+12.,"Seu nome",bold(14.),FG);
                        let name=input(u,r(x,y+27.,w,42.),"viewer-name",&mut self.bridge.name,"Como vão reconhecer você?",24);
                        text(&p,x,y+93.,"Convite da transmissão",bold(14.),FG);
                        let area=r(x,y+110.,w,44.);
                        card(&p,area,12,rgb(0x12101e),LINE);
                        let edit=u.put(area.shrink2(vec2(12.,9.)),TextEdit::singleline(&mut self.m.field)
                            .id(Id::new("field")).hint_text("telei1-…").font(normal(15.)).frame(false).password(true).char_limit(2056).desired_width(w-24.));
                        if edit.changed() || name.changed(){self.m.error.clear()}
                        if edit.lost_focus() && u.input(|i|i.key_pressed(Key::Enter)){ self.act(Action::Watch) }
                        footer=("Entrar na sala",Action::Watch,Primary);
                    }
                    NewGroup|Channel(_)|Add|Edit|Join=>{
                        let (label,hint)=match panel{
                            NewGroup=>("Nome da comunidade","Ex. Via Láctea"),
                            Channel(_)=>("Nome do canal","Ex. madrugada"),
                            Add=>("Nome no Telei","Digite o nome de um amigo"),
                            Edit=>("Seu nome","Como vão te reconhecer?"),
                            _=>("Código da sala","Cole o convite de demonstração")
                        };
                        text(&p,x+2.,y+12.,label,bold(14.),FG);
                        let edit=input(u,r(x+1.,y+34.,w-2.,47.),"field",&mut self.m.field,hint,if panel==Join{48}else{24});
                        if edit.changed(){self.m.error.clear()}
                        match panel{
                            Join=>{
                                text(&p,x+2.,y+115.,"Use o convite de Luna para assistir.",normal(13.),SOFT);
                                if btn(u,r(x+2.,y+137.,236.,38.),"fill",ic::TICKET,CODE,Quiet){self.m.field=CODE.into();self.m.error.clear()}
                                footer=("Entrar na sala",Action::Watch,Primary);
                            }
                            Edit=>{
                                text(&p,x+2.,y+111.,"Recado",bold(14.),FG);
                                input(u,r(x+1.,y+131.,w-2.,46.),"bio",&mut self.m.bio,"O que está fazendo?",64);
                                text(&p,x+2.,y+210.,"Personagem",bold(14.),FG);
                                for i in 0..6{
                                    let cx=x+(i as f32+0.5)*w/6.;
                                    let res=hit(u,center(cx,y+263.,62.,62.),("avatar",i),&format!("Personagem {}",i+1));
                                    self.art.avatar(&p,cx,y+263.,51.,i,if self.m.edit_avatar==i{1.}else{0.5*hover(&res)});
                                    if self.m.edit_avatar==i{solid(&p,cx+19.,y+281.,ic::CHECK_CIRCLE,19.,MINT);}
                                    if res.clicked(){self.m.edit_avatar=i}
                                }
                                footer=("Salvar perfil",Action::Save,Primary);
                            }
                            Add=>footer=("Enviar pedido",Action::AddFriend,Primary),
                            NewGroup=>footer=("Criar comunidade",Action::CreateGroup,Primary),
                            Channel(voice)=>footer=("Criar canal",Action::CreateChannel(voice),Primary),
                            _=>{}
                        }
                        if edit.lost_focus()&&u.input(|i|i.key_pressed(Key::Enter)){
                            self.act(match panel{NewGroup=>Action::CreateGroup,Channel(v)=>Action::CreateChannel(v),Add=>Action::AddFriend,Edit=>Action::Save,_=>Action::Watch})
                        }
                    }
                    End|Leave|Change(_)=>{
                        paragraph(&p,x+1.,y+6.,w-3.,if panel==End{"Os espectadores serão desconectados e o controle será revogado. Você continua na chamada."}else{"Sua transmissão será encerrada. O microfone será desligado e todas as permissões serão revogadas."},SOFT);
                        footer=match panel{End=>("Encerrar",Action::Stop,Danger),Change(r)=>("Trocar de sala",Action::ConfirmRoom(r),Danger),_=>("Sair da chamada",Action::Disconnect,Danger)};
                        back=Some("Cancelar");
                    }
                        }
            });
            let cy=b.bottom()-43.;
            line(&p,x,b.bottom()-78.,w);
            if !self.m.error.is_empty(){
                let g=p.layout(self.m.error.clone(),normal(13.),ROSE,w-215.);
                p.galley(pos2(x,cy-g.size().y/2.),g,ROSE);
            }else if let Some(label)=back{
                if btn(ui,center(x+58.,cy,116.,42.),"back",ic::ARROW_LEFT,label,Ghost){self.act(Action::Back)}
            }else{
                tag(&p,r(x,cy-13.,68.,26.),if self.m.real && (matches!(panel,Invite|Join|MixSettings|Controls|Access(_)|End|Mixer) || (panel==Link && self.bridge.active())) {"P2P"}else{"DEMO"},IRIS);
            }
            let width=if footer.0=="Concluir"{126.}else{196.};
            if btn(ui,r(end-width,cy-22.,width,44.),"continue","",footer.0,footer.2){self.act(footer.1)}
        });
        if modal.backdrop_response.clicked() {
            self.act(Action::Close)
        }
    }
}
fn paragraph(p: &Painter, x: f32, y: f32, w: f32, s: &str, col: Color32) {
    let g = p.layout(s.into(), normal(14.), col, w);
    p.galley(pos2(x, y), g, col);
}
