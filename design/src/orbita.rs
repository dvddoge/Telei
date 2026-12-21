use crate::board::*;
use egui_phosphor::{fill as fi, regular as ic};
fn presence(b: &mut Board, x: i32, y: i32, id: usize) {
    b.avatar(x, y, 45, id);
    b.dot(x + 17, y + 17, 7, DEEP);
    b.dot(x + 17, y + 17, 5, MINT);
}
fn rail(b: &mut Board) {
    b.rect(0, 0, 282, 900, 0, "#151321");
    b.fade(0.19);
    b.ellipse(5, 0, 387, 316, "url(#lit)");
    b.end();
    b.line(282, 0, 282, 900, "#302b44", 1.);
    b.logo(33, 56);
    b.icon(237, 56, 23, ic::SIDEBAR_SIMPLE, DIM);
    b.boxy(21, 119, 240, 54, 13, "#30234e", "#513c79");
    b.icon(49, 146, 24, ic::BROADCAST, "#c2a7ff");
    b.txt(80, 146, 16, B, "Meu estúdio", W);
    b.icon(49, 206, 23, ic::MONITOR_PLAY, DIM);
    b.txt(80, 206, 16, M, "Assistir", DIM);
    b.line(32, 258, 249, 258, GRAY, 1.);
    b.cap(34, 298, 12, "NA SALA", DIM);
    b.rect(123, 286, 25, 24, 8, "#31284a");
    b.mid(135, 298, 13, B, "4", IRIS);
    b.icon(233, 298, 22, ic::USER_PLUS, IRIS);
    for (i, (name, role)) in [
        ("Davi", "Anfitrião"),
        ("Luna", "Convidada"),
        ("Nico", "Convidado"),
        ("Maya", "Convidada"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 357 + 73 * i as i32;
        if i == 1 {
            b.dot(55, y, 27, "#231938");
            b.raw(&format!(
                "<circle cx='55' cy='{y}' r='26.4' fill='none' stroke='#a487ff' stroke-width='2'/>"
            ));
        }
        b.avatar(55, y, 44, i);
        b.txt(91, y - 8, 16, B, name, W);
        if i == 0 {
            b.filled(145, y - 8, 16, fi::CROWN_SIMPLE, "#dcc3ff");
        }
        b.txt(91, y + 14, 13, R, role, if i == 0 { IRIS } else { DIM });
        match i {
            1 => {
                for (k, h) in [4, 8, 14, 9, 6, 11, 4].into_iter().enumerate() {
                    b.line(
                        219 + k as i32 * 4,
                        y - h,
                        219 + k as i32 * 4,
                        y + h,
                        IRIS,
                        2.3,
                    );
                }
            }
            0 => b.icon(233, y, 20, ic::MICROPHONE, DIM),
            _ => b.icon(233, y, 20, ic::MICROPHONE_SLASH, MUTED),
        }
    }
    b.boxy(31, 627, 220, 47, 12, "#211e32", "#403955");
    b.icon(63, 650, 19, ic::LINK_SIMPLE, IRIS);
    b.txt(85, 650, 15, B, "Copiar convite", "#e4d9ff");
    b.line(31, 798, 249, 798, GRAY, 1.);
    presence(b, 54, 847, 0);
    b.txt(89, 838, 16, B, "Davi", W);
    b.txt(89, 860, 13, R, "Disponível", DIM);
    b.icon(235, 846, 23, ic::GEAR_SIX, DIM);
}
fn sources(b: &mut Board) {
    b.ellipse(861, 448, 570, 422, "url(#lit)");
    b.ellipse(862, 537, 540, 95, "url(#lit)");
    b.group("transform='translate(0 -24)'");
    for n in 0..5 {
        let rx = 300 + 60 * n;
        let ry = 46 + 15 * n;
        b.raw(&format!("<ellipse cx='862' cy='529' rx='{rx}' ry='{ry}' stroke='#a583ff' stroke-width='1' stroke-opacity='{}' fill='none'/>",0.26-n as f32*0.037));
    }
    for (x, y) in [
        (1279, 539),
        (531, 553),
        (669, 607),
        (1117, 588),
        (374, 512),
        (987, 630),
    ] {
        b.ellipse(x, y, 15, 11, "url(#lit)");
        b.dot(x, y, 2, "#d8c5ff");
    }
    b.end();
    b.group("transform='matrix(1 -.115 0 1 381 297)'");
    b.boxy(-6, -6, 410, 234, 17, "#332850", "#8475ac");
    b.clip("leftScreen", 0, 0, 398, 222, 13);
    b.art("eclipse", 0, 0, 398, 222);
    b.rect(0, 0, 398, 222, 0, "url(#leftTint)");
    b.end();
    b.icon(27, 28, 18, ic::MONITOR, "#e5daf9");
    b.txt(46, 28, 14, M, "Monitor 3", "#e5daf9");
    b.end();
    b.group("transform='matrix(1 .115 0 1 945 251)'");
    b.boxy(-6, -6, 410, 234, 17, "#332850", "#8475ac");
    b.clip("rightScreen", 0, 0, 398, 222, 13);
    b.art("velvet", 0, 0, 398, 222);
    b.rect(0, 0, 398, 222, 0, "url(#rightTint)");
    b.end();
    b.icon(283, 28, 18, ic::MONITOR, W);
    b.txt(302, 28, 14, M, "Monitor 2", W);
    b.end();
    b.ellipse(862, 539, 395, 78, "url(#sh)");
    b.ellipse(862, 560, 288, 69, "url(#lit)");
    b.boxy(574, 237, 576, 330, 23, "#33264e", "#8663cb");
    b.stroke(575, 237, 574, 330, 23, "url(#edge)", 2.);
    b.boxy(578, 241, 568, 322, 19, "#100a21", "#bc99ff");
    b.clip("screen", 581, 244, 562, 316, 17);
    b.art("chrome", 581, 244, 562, 316);
    b.end();
    b.stroke(582, 245, 560, 314, 17, "url(#border)", 1.);
    b.fade(0.82);
    b.boxy(601, 263, 120, 31, 15, "#1b1237", "#68528d");
    b.end();
    b.icon(620, 279, 17, ic::EYE, W);
    b.txt(636, 279, 13, M, "Prévia local", W);
    b.dot(1107, 279, 15, "#ede6ff");
    b.icon(1107, 279, 19, ic::CHECK, "#4c2591");
    b.icon(1107, 523, 20, ic::CORNERS_OUT, W);
    for (x, i) in [(368, ic::CARET_LEFT), (1356, ic::CARET_RIGHT)] {
        b.boxy(x - 24, 386, 48, 48, 24, "#242035", "#695888");
        b.icon(x, 410, 21, i, W);
    }
    b.mid(862, 629, 29, H, "Monitor 1", W);
    b.mid(862, 664, 15, M, "Tela principal    •    1920 × 1080", DIM);
    b.dot(840, 699, 4, "#5d5077");
    b.rect(851, 695, 22, 8, 4, "#bb9aff");
    b.dot(884, 699, 4, "#5d5077");
}
fn dock(b: &mut Board) {
    b.ellipse(841, 854, 588, 79, "url(#sh)");
    b.boxy(332, 755, 1058, 100, 26, "url(#panel)", "url(#border)");
    for x in [531, 709, 901] {
        b.line(x, 780, x, 830, "#474058", 1.);
    }
    for (x, t, sub, icon) in [
        (362, "Áudio", "3 canais", ic::WAVEFORM),
        (554, "Microfone", "Ativado", ic::MICROPHONE),
        (731, "Controle", "Bloqueado", ic::SHIELD_CHECK),
        (922, "Qualidade", "1080p • 60 fps", ic::SLIDERS_HORIZONTAL),
    ] {
        b.rect(x, 783, 44, 44, 14, "#332950");
        b.icon(x + 22, 805, 23, icon, "#c7acff");
        b.txt(x + 56, 795, 15, B, t, W);
        b.txt(x + 56, 818, 13, R, sub, DIM);
    }
    b.launch(1116, 773, 254, 64, 19);
}
pub fn draw() {
    let mut b = Board::new("03-orbita");
    b.raw(r##"<defs>
 <linearGradient id="space" x1=".4" x2=".5" y1="0" y2="1"><stop stop-color="#12101f"/><stop offset=".55" stop-color="#1b1331"/><stop offset="1" stop-color="#0c0a13"/></linearGradient>
 <linearGradient id="leftTint"><stop stop-color="#150b2e" stop-opacity=".25"/><stop offset=".54" stop-color="#130c26" stop-opacity=".81"/></linearGradient>
 <linearGradient id="rightTint"><stop offset=".36" stop-color="#11091b" stop-opacity=".85"/><stop offset="1" stop-color="#22123f" stop-opacity=".35"/></linearGradient>
 <linearGradient id="edge"><stop stop-color="#efe6ff"/><stop offset=".1" stop-color="#9168ff"/><stop offset=".6" stop-color="#e7bbff"/><stop offset="1" stop-color="#9168ff"/></linearGradient>
 <radialGradient id="mist"><stop stop-color="#593994" stop-opacity=".37"/><stop offset="1" stop-color="#452b7e" stop-opacity="0"/></radialGradient>
 </defs>"##);
    b.rect(0, 0, 1440, 900, 0, "url(#space)");
    b.ellipse(817, 335, 790, 387, "url(#mist)");
    for i in 0..51 {
        for j in 0..25 {
            let x = 302 + i * 23;
            let y = 138 + j * 24;
            let t = (1. - ((y - 402) as f32 / 305.).abs()).max(0.) * 0.19;
            b.raw(&format!(
                "<circle cx='{x}' cy='{y}' r='.88' fill='#a490e7' opacity='{t}'/>"
            ));
        }
    }
    rail(&mut b);
    b.label(337, 63, 35, H, "Sala do Davi", W, -1.75, 0.);
    b.icon(556, 64, 19, ic::CARET_DOWN, DIM);
    b.line(588, 47, 588, 79, GRAY, 1.);
    b.icon(619, 63, 17, ic::LOCK_SIMPLE, IRIS);
    b.txt(638, 63, 14, M, "Privada", DIM);
    b.boxy(1171, 41, 145, 45, 13, "#2d2346", "#544177");
    b.icon(1202, 63, 21, ic::USER_PLUS, "#ceb7ff");
    b.txt(1225, 63, 15, B, "Convidar", "#ece1ff");
    b.icon(1369, 63, 28, ic::DOTS_THREE, W);
    b.boxy(694, 141, 336, 52, 17, "#130e20", "#45355f");
    b.boxy(700, 147, 163, 40, 12, "#3c2c5d", "#755695");
    b.icon(734, 167, 20, ic::MONITOR, "#dac8ff");
    b.txt(757, 167, 15, B, "Monitores", W);
    b.icon(907, 167, 20, ic::APP_WINDOW, DIM);
    b.txt(932, 167, 15, M, "Janelas", DIM);
    sources(&mut b);
    dock(&mut b);
    b.export();
}
