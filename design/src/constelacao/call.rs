use crate::board::*;
use egui_phosphor::{fill as fi, regular as ic};

const NAMES: [&str; 6] = ["Davi", "Luna", "Nico", "Maya", "Theo", "Kira"];
const COLS: [&str; 6] = [
    "#53448e", "#753352", "#235467", "#954133", "#2a4686", "#5c3374",
];
const SOFT: &str = "#bab6d0";
const LINE: &str = "#302b42";

fn pilot(b: &mut Board, i: usize, x: i32, y: i32, size: i32) {
    b.art(&format!("crew-{i}"), x - size / 2, y - size / 2, size, size);
}
fn bars(b: &mut Board, x: i32, y: i32, scale: f32, c: &str) {
    b.group(&format!("transform='translate({x} {y}) scale({scale})'"));
    for (i, len) in [3, 6, 9, 4, 7, 3].into_iter().enumerate() {
        b.line(i as i32 * 4 - 10, -len, i as i32 * 4 - 10, len, c, 2.3);
    }
    b.end();
}
fn defs(b: &mut Board) {
    b.raw(r##"<defs>
 <linearGradient id="inset" x1="0" y1="0" x2=".7" y2="1"><stop stop-color="#2b273f"/><stop offset="1" stop-color="#1c1929"/></linearGradient>
 <linearGradient id="activevoice" x1="0" y1="0" x2="1" y2=".6"><stop stop-color="#a579ff"/><stop offset=".48" stop-color="#e1ccff"/><stop offset="1" stop-color="#8f54ff"/></linearGradient>
 <linearGradient id="call" x2=".1" y2="1"><stop stop-color="#161221"/><stop offset=".45" stop-color="#100e19"/><stop offset="1" stop-color="#0d0b14"/></linearGradient>
 <linearGradient id="callbtn" x2=".45" y2="1"><stop stop-color="#996eff"/><stop offset=".49" stop-color="#8653ff"/><stop offset="1" stop-color="#723aea"/></linearGradient>
 <linearGradient id="mast"><stop stop-color="#100e24" stop-opacity=".95"/><stop offset=".4" stop-color="#160f2b" stop-opacity=".72"/><stop offset="1" stop-color="#43246c" stop-opacity=".08"/></linearGradient>
 <radialGradient id="portraitGlass"><stop stop-color="#0e0a22" stop-opacity=".14"/><stop offset="1" stop-color="#0e0a22" stop-opacity=".63"/></radialGradient>
 <linearGradient id="frost"><stop stop-color="#dabaff" stop-opacity=".1"/><stop offset="1" stop-color="#ffffff" stop-opacity=".47"/></linearGradient>
 <linearGradient id="flame" x2=".6" y2="1"><stop stop-color="#ffb180"/><stop offset="1" stop-color="#eb3c71"/></linearGradient>
 <linearGradient id="ocean" x2=".25" y2="1"><stop stop-color="#6cdcb6"/><stop offset="1" stop-color="#134458"/></linearGradient>
 <linearGradient id="sunset" x2="0" y2="1"><stop stop-color="#47346f"/><stop offset=".64" stop-color="#fc8f71"/><stop offset="1" stop-color="#f5bb6c"/></linearGradient>
 <linearGradient id="petal" x2=".5" y2="1"><stop stop-color="#ff99cd"/><stop offset="1" stop-color="#be5593"/></linearGradient>
 <linearGradient id="badge" x2=".2" y2="1"><stop stop-color="#4c3786"/><stop offset="1" stop-color="#221446"/></linearGradient>
 <linearGradient id="disconnect" x2="0" y2="1"><stop stop-color="#f05e7c"/><stop offset="1" stop-color="#d64261"/></linearGradient>
 <linearGradient id="edgefade" x2="0" y2="1"><stop stop-color="#020110" stop-opacity=".24"/><stop offset=".5" stop-color="#030019" stop-opacity="0"/><stop offset="1" stop-color="#030113" stop-opacity=".47"/></linearGradient>
 </defs>"##);
}
fn communities(b: &mut Board) {
    b.rect(0, 0, 78, 900, 0, "#0e0c16");
    b.rect(78, 0, 270, 900, 0, "#181624");
    b.rect(0, 0, 348, 70, 0, "#151221");
    b.line(78, 71, 78, 900, "#292538", 1.);
    b.line(348, 0, 348, 900, LINE, 1.);
    b.logo(20, 35);
    b.icon(313, 35, 21, ic::SIDEBAR_SIMPLE, DIM);
    b.line(0, 70, 348, 70, LINE, 1.);
    for i in 0..6 {
        let y = 119 + 63 * i;
        let bg = [
            "url(#cta)",
            "#221941",
            "url(#sunset)",
            "#122e31",
            "#3e2341",
            "#202341",
        ][i as usize];
        b.group(&format!("transform='translate(39 {y})'"));
        b.boxy(
            -23,
            -23,
            46,
            46,
            if i == 0 { 15 } else { 20 },
            bg,
            "url(#border)",
        );
        match i {
            0 => {
                b.filled(0, 0, 31, fi::PLANET, W);
                b.filled(-11, -12, 7, fi::SPARKLE, "#faf5ff");
                b.dot(12, 9, 1, W);
            }
            1 => {
                b.filled(0, 1, 29, fi::GHOST, "#b599ff");
                b.dot(10, -8, 4, "#8f54ff");
                b.dot(12, -10, 2, "#ebdfff");
            }
            2 => {
                b.clip("mount", -23, -23, 46, 46, 20);
                b.dot(8, -2, 8, "#ffdda3");
                b.path(
                    "M-27 12L-18 -1L-13 0L-7 -7L3 6L12 0L25 9V30H-26Z",
                    "#572e54",
                );
                b.path("M-25 9L-9 14L4 4L9 6L18 0L26 4L26 30H-24Z", "#241634");
                b.end();
            }
            3 => {
                b.path(
                    "M-16 10L-2 -14H4L-10 10ZM-7 10L5 -10L16 10H9L5 3L1 10Z",
                    "#65e8bb",
                );
            }
            4 => {
                for a in 0..6 {
                    b.group(&format!("transform='rotate({})'", a * 60));
                    b.ellipse(0, -8, 6, 8, "url(#petal)");
                    b.end();
                }
                b.dot(0, 0, 5, "#ffc58f");
            }
            _ => {
                b.filled(0, 0, 32, fi::GAME_CONTROLLER, "#8cafff");
            }
        }
        b.end();
        if i == 0 {
            b.rect(0, y - 17, 4, 34, 2, "#b591ff");
        }
        if i == 1 || i == 4 {
            b.dot(1, y, 4, "#ebe8ff");
        }
        if i == 1 {
            b.dot(57, y + 16, 12, "#100e19");
            b.dot(57, y + 16, 10, "#ec557b");
            b.mid(57, y + 16, 12, B, "3", W);
        }
    }
    b.line(21, 480, 57, 480, LINE, 1.);
    for (y, k) in [(525, ic::PLUS), (586, ic::COMPASS)] {
        b.boxy(16, y - 23, 46, 46, 17, "#1c192b", "#332d47");
        b.icon(39, y, 24, k, IRIS);
    }
    b.icon(39, 852, 24, ic::QUESTION, DIM);
    // The banner echoes the selected planet rather than showing a second navigation title.
    b.clip("community", 78, 70, 270, 102, 0);
    b.group("transform='translate(442 0) scale(-1 1)'");
    b.art("sky-0", 68, 68, 306, 133);
    b.end();
    b.rect(78, 70, 270, 102, 0, "url(#mast)");
    b.end();
    b.label(100, 106, 26, H, "Órbita", W, -0.98, 0.);
    b.icon(191, 106, 16, ic::CARET_DOWN, W);
    b.dot(106, 142, 4, MINT);
    b.txt(119, 142, 13, M, "12 online", "#e8e5ff");
    b.line(78, 172, 348, 172, "#3c305a", 1.);
}
fn section(b: &mut Board, y: i32, t: &str) {
    b.icon(106, y, 13, ic::CARET_DOWN, MUTED);
    b.label(123, y, 11, B, t, DIM, 1.36, 0.);
    b.icon(315, y, 16, ic::PLUS, DIM);
}
fn channels(b: &mut Board, motion: bool) {
    section(b, 206, "CANAIS DE TEXTO");
    for (y, t) in [(245, "geral"), (283, "clipes")] {
        b.icon(113, y, 20, ic::HASH, MUTED);
        b.txt(139, y, 15, M, t, if y == 245 { W } else { SOFT });
    }
    b.rect(299, 235, 25, 20, 10, "#8857ef");
    b.mid(311, 245, 12, B, "3", W);
    section(b, 335, "CANAIS DE VOZ");
    b.boxy(91, 358, 244, 43, 12, "#38285c", "#5f478e");
    b.filled(113, 380, 21, fi::SPEAKER_HIGH, "#ccafff");
    b.txt(139, 380, 15, B, "Black Hole", W);
    b.icon(284, 380, 17, ic::USER_PLUS, "#c9b5ed");
    b.icon(313, 380, 18, ic::GEAR_SIX, "#c9b5ed");
    for (i, name) in NAMES.iter().enumerate() {
        let y = 425 + i as i32 * 36;
        let muted = matches!(i, 2 | 4 | 5);
        if i == 0 && !motion {
            b.dot(141, y, 15, "#c2a3ff");
            b.dot(141, y, 14, "#211539");
        }
        b.dot(141, y, 12, COLS[i]);
        pilot(b, i, 141, y, 25);
        b.txt(
            164,
            y,
            14,
            if i == 0 { B } else { M },
            name,
            if i == 0 { W } else { SOFT },
        );
        if i == 0 {
            b.filled(208, y, 14, fi::CROWN_SIMPLE, "#f6c995");
            if !motion {
                bars(b, 311, y, 0.76, IRIS);
            }
        }
        if muted && !motion {
            b.icon(312, y, 16, ic::MICROPHONE_SLASH, MUTED);
        }
    }
    for (y, t) in [(654, "Jogando"), (696, "Sala de cinema")] {
        b.icon(113, y, 20, ic::SPEAKER_HIGH, DIM);
        b.txt(139, y, 15, M, t, SOFT);
    }
    b.line(97, 735, 329, 735, LINE, 1.);
    b.icon(113, 769, 24, ic::CELL_SIGNAL_FULL, MINT);
    b.txt(
        137,
        769,
        15,
        B,
        if motion {
            "Prévia local"
        } else {
            "Voz conectada"
        },
        MINT,
    );
    b.txt(137, 794, 13, R, "Black Hole  /  Órbita", DIM);
    b.icon(310, 776, 23, ic::PHONE_DISCONNECT, SOFT);
    b.rect(78, 818, 270, 82, 0, "#12111d");
    b.line(78, 818, 348, 818, LINE, 1.);
    b.dot(117, 858, 20, "#5a449b");
    pilot(b, 0, 117, 858, 42);
    b.dot(132, 872, 7, "#12111d");
    b.dot(132, 872, 5, MINT);
    b.txt(149, 850, 15, B, "Davi", W);
    b.txt(149, 870, 12, R, "Online", DIM);
    for (x, k) in [
        (236, ic::MICROPHONE),
        (274, ic::HEADPHONES),
        (313, ic::GEAR_SIX),
    ] {
        b.icon(x, 859, 20, k, SOFT);
    }
}
fn header(b: &mut Board, motion: bool) {
    b.line(348, 70, 1440, 70, LINE, 1.);
    b.filled(394, 35, 26, fi::SPEAKER_HIGH, IRIS);
    b.label(421, 35, 20, B, "Black Hole", W, -0.56, 0.);
    b.line(549, 24, 549, 46, GRAY, 1.);
    b.icon(577, 35, 20, ic::USERS, SOFT);
    b.txt(597, 35, 14, M, "6", SOFT);
    b.dot(627, 35, 2, "#777088");
    if motion {
        b.txt(645, 35, 14, M, "Constelação", SOFT);
    } else {
        b.txt(645, 35, 14, MONO, "00:24:18", SOFT);
    }
    b.boxy(1123, 16, 128, 38, 11, "#282238", "#4a405e");
    b.icon(1146, 35, 19, ic::USER_PLUS, "#dbcaff");
    b.txt(1166, 35, 14, B, "Convidar", "#f1eaff");
    b.icon(1284, 35, 21, ic::CHAT_CIRCLE_TEXT, SOFT);
    b.dot(1292, 27, 5, "#120e1f");
    b.dot(1292, 27, 3, "#b185ff");
    b.line(1313, 24, 1313, 46, GRAY, 1.);
    b.icon(1344, 35, 22, ic::SQUARES_FOUR, IRIS);
    b.icon(1394, 35, 22, ic::CORNERS_OUT, SOFT);
}
fn participant(b: &mut Board, i: usize) {
    let x = 382 + 518 * (i as i32 % 2);
    let y = 94 + 230 * (i as i32 / 2);
    let cx = x + 252;
    let cy = y + 103;
    let muted = matches!(i, 2 | 4 | 5);
    let speaking = i == 0;
    b.group(&format!("id='participant-{i}'"));
    if speaking {
        b.fade(0.7);
        b.stroke(x - 2, y - 2, 508, 220, 21, "#6746a7", 5.);
        b.end();
    }
    b.clip(&format!("panel-{i}"), x, y, 504, 216, 18);
    b.art(&format!("sky-{i}"), x, y, 504, 216);
    b.rect(x, y, 504, 216, 0, "url(#edgefade)");
    b.ellipse(cx, cy + 49, 88, 24, "url(#sh)");
    if speaking {
        for (r, a) in [(71, 0.52), (78, 0.22), (86, 0.13)] {
            b.raw(&format!("<circle cx='{cx}' cy='{cy}' r='{r}' fill='none' stroke='#ede3ff' stroke-opacity='{a}' stroke-width='1.15'/>"));
        }
        b.ellipse(cx, cy, 70, 70, "url(#portraitGlass)");
        b.dot(cx + 58, cy - 40, 3, "#f4e7ff");
        b.dot(cx - 63, cy + 32, 2, "#e5daff");
    }
    pilot(b, i, cx, cy, if i == 2 { 149 } else { 140 });
    b.end();
    if speaking {
        b.stroke(x, y, 504, 216, 18, "url(#activevoice)", 2.5);
    } else {
        b.stroke(x, y, 504, 216, 18, "url(#border)", 1.);
    }
    let name = if i == 0 { "Davi (você)" } else { NAMES[i] };
    let w = [123, 84, 83, 87, 83, 80][i];
    b.fade(0.8);
    b.boxy(x + 15, y + 170, w, 31, 10, "#0d0a1a", "url(#border)");
    b.end();
    if speaking {
        bars(b, x + 34, y + 186, 0.77, "#c7a7ff");
    } else {
        b.icon(
            x + 33,
            y + 186,
            16,
            if muted {
                ic::MICROPHONE_SLASH
            } else {
                ic::MICROPHONE
            },
            if muted { "#ff9db0" } else { "#e4def6" },
        );
    }
    b.txt(x + 49, y + 186, 13, B, name, W);
    b.end();
}
fn console(b: &mut Board) {
    b.ellipse(892, 874, 399, 53, "url(#sh)");
    b.fade(0.5);
    b.ellipse(821, 864, 312, 55, "url(#lit)");
    b.end();
    b.boxy(563, 798, 660, 78, 26, "url(#inset)", "url(#border)");
    b.boxy(578, 812, 79, 50, 17, "#353046", "#4a435f");
    b.icon(604, 837, 24, ic::MICROPHONE, W);
    b.icon(637, 837, 14, ic::CARET_DOWN, SOFT);
    b.boxy(667, 812, 52, 50, 17, "#353046", "#4a435f");
    b.icon(693, 837, 24, ic::VIDEO_CAMERA_SLASH, "#d3cde5");
    b.line(735, 820, 735, 853, "#4b445f", 1.);
    b.fade(0.6);
    b.ellipse(861, 856, 145, 36, "url(#lit)");
    b.end();
    b.boxy(752, 811, 214, 52, 17, "url(#callbtn)", "#af91ff");
    b.icon(779, 837, 24, ic::SCREENCAST, W);
    b.txt(802, 837, 15, B, "Transmitir tela", W);
    b.line(924, 824, 924, 850, "#bca0fd", 0.8);
    b.icon(944, 837, 15, ic::CARET_DOWN, W);
    for (x, k) in [
        (999, ic::FADERS_HORIZONTAL),
        (1052, ic::CURSOR_CLICK),
        (1105, ic::DOTS_THREE),
    ] {
        b.icon(x, 837, if x == 1105 { 28 } else { 23 }, k, "#eae5f8");
    }
    b.line(1133, 820, 1133, 853, "#4b445f", 1.);
    b.boxy(1147, 812, 61, 50, 17, "url(#disconnect)", "#fc7288");
    b.filled(1178, 837, 27, fi::PHONE_DISCONNECT, W);
}
pub fn paint() {
    let mut b = Board::new("04-constelacao");
    defs(&mut b);
    b.rect(0, 0, 1440, 900, 0, "url(#call)");
    b.fade(0.21);
    b.ellipse(768, 184, 718, 607, "url(#lit)");
    b.end();
    communities(&mut b);
    channels(&mut b, false);
    header(&mut b, false);
    for i in 0..6 {
        participant(&mut b, i);
    }
    console(&mut b);
    b.export();
}

/// Atlas for the motion study. The GPU replaces the six blank viewports.
pub fn motion_plate() {
    let mut b = Board::new("atlas");
    defs(&mut b);
    b.rect(0, 0, 1440, 900, 0, "url(#call)");
    b.fade(0.21);
    b.ellipse(768, 184, 718, 607, "url(#lit)");
    b.end();
    communities(&mut b);
    channels(&mut b, true);
    header(&mut b, true);
    for (i, name) in NAMES.iter().enumerate() {
        let x = 382 + 518 * (i as i32 % 2);
        let y = 94 + 230 * (i as i32 / 2);
        b.rect(x + 13, y + 168, 130, 35, 0, "#100c1c");
        b.icon(x + 33, y + 186, 16, ic::MICROPHONE, "#e4def6");
        b.txt(
            x + 49,
            y + 186,
            13,
            B,
            if i == 0 { "Davi (você)" } else { name },
            W,
        );
    }
    b.ellipse(892, 874, 399, 53, "url(#sh)");
    b.fade(0.5);
    b.ellipse(821, 864, 312, 55, "url(#lit)");
    b.end();
    b.boxy(577, 798, 634, 78, 26, "url(#inset)", "url(#border)");
    for (x, g) in [(618, fi::PAUSE), (680, fi::SPEAKER_HIGH)] {
        b.boxy(x - 26, 812, 52, 50, 17, "#353046", "#4a435f");
        b.filled(x, 837, 22, g, W);
    }
    b.line(722, 820, 722, 853, "#4b445f", 1.);
    b.boxy(738, 811, 200, 52, 17, "url(#callbtn)", "#af91ff");
    b.icon(766, 837, 23, ic::MICROPHONE, W);
    b.txt(787, 837, 15, B, "Testar microfone", W);
    b.icon(968, 837, 22, ic::CURSOR_CLICK, IRIS);
    b.txt(990, 837, 14, M, "Escolher avatar", W);
    b.line(1127, 820, 1127, 853, "#4b445f", 1.);
    b.boxy(1143, 812, 52, 50, 17, "#353046", "#4a435f");
    b.icon(1169, 837, 22, ic::CORNERS_OUT, W);
    // Alternative states are stored under the first two viewports.
    b.rect(430, 125, 140, 48, 0, "#353046");
    b.filled(456, 149, 22, fi::PLAY, W);
    b.filled(518, 149, 22, fi::SPEAKER_SLASH, "#ff92ac");
    b.boxy(590, 123, 200, 52, 17, "url(#disconnect)", "#fba3b2");
    b.icon(618, 149, 23, ic::MICROPHONE_SLASH, W);
    b.txt(639, 149, 15, B, "Desligar micro", W);
    b.rect(430, 184, 416, 56, 0, "#282238");
    b.txt(442, 212, 14, B, "Microfone indisponível", "#ff9db0");
    b.txt(636, 212, 14, B, "Áudio indisponível", "#ff9db0");
    b.rect(944, 135, 390, 50, 0, "#161221");
    for (j, s) in ["Vozes de demonstração", "Microfone local"]
        .iter()
        .enumerate()
    {
        let x = 962 + j as i32 * 196;
        bars(&mut b, x, 160, 0.84, if j == 0 { IRIS } else { MINT });
        b.txt(x + 19, 160, 13, B, s, if j == 0 { "#ccbcf1" } else { MINT });
    }
    b.rect(970, 201, 85, 31, 0, "#241636");
    b.icon(987, 216, 17, ic::MICROPHONE, MINT);
    b.txt(1001, 216, 12, B, "Local", MINT);
    b.raw("</svg>");
    let tree = resvg::usvg::Tree::from_str(&b.s, &resvg::usvg::Options::default()).unwrap();
    let mut pix = resvg::tiny_skia::Pixmap::new(2880, 1800).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(2., 2.),
        &mut pix.as_mut(),
    );
    std::fs::create_dir_all("movimento/assets").unwrap();
    pix.save_png("movimento/assets/ui.png").unwrap();
}
