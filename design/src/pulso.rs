use crate::board::*;
use egui_phosphor::{fill as fi, regular as ic};

fn meter_ink(t: f32) -> &'static str {
    match t {
        v if v < 0.18 => "#7546fe",
        v if v < 0.37 => "#865dff",
        v if v < 0.54 => "#9d76ff",
        v if v < 0.69 => "#b798ff",
        v if v < 0.83 => "#d5adff",
        v if v < 0.93 => "#f4a0df",
        _ => "#ffd2ec",
    }
}
fn wave(b: &mut Board, x: i32, y: i32, num: i32, is_on: bool) {
    for j in 0..54 {
        let u = j as f32 / 54.;
        let i = num as f32;
        let amp = (u * 9.1 + i * 1.94).sin().abs() * (0.91 + 0.38 * (i + u * 38.).cos());
        let ripple = (u * 73. - num as f32 * 7.).cos();
        let size = (2. + (amp * 11. + 1.3) * (0.5 + 0.5 * ripple * ripple)).round() as i32;
        let tint = if !is_on {
            "#564e6a"
        } else if j < 27 {
            "#a98cff"
        } else {
            "#c6b4ff"
        };
        b.line(x + 3 * j, y - size, x + 3 * j, y + size, tint, 1.7);
    }
}
fn knob(b: &mut Board, x: i32, y: i32, on: bool) {
    b.ellipse(x, y + 10, 53, 46, "url(#sh)");
    b.boxy(x - 34, y - 22, 68, 48, 8, "#0b0a10", "#050509");
    b.boxy(
        x - 33,
        y - 23,
        66,
        44,
        7,
        if on {
            "url(#handle)"
        } else {
            "url(#offHandle)"
        },
        "#625e72",
    );
    b.line(
        x - 28,
        y - 21,
        x + 28,
        y - 21,
        if on { "#e9e6f8" } else { "#726e80" },
        1.2,
    );
    for a in [-14, -10, 8, 12] {
        b.line(x - 22, y + a, x + 22, y + a, "#383648", 1.3);
        b.line(x - 22, y + a + 1, x + 22, y + a + 1, "#89869b", 0.6);
    }
    b.rect(x - 32, y - 4, 64, 7, 1, "#15102c");
    if on {
        b.ellipse(x, y - 1, 53, 13, "url(#lit)");
        b.line(x - 28, y - 1, x + 28, y - 1, "#b398ff", 3.);
        b.line(x - 24, y - 1, x + 24, y - 1, "#f8eaff", 1.);
    }
}
fn channel(b: &mut Board, x: i32, index: i32, label: &str, ico: &str, value: i32, peak: i32) {
    let on = value > 0;
    let center = x + 101;
    b.boxy(
        x,
        199,
        202,
        535,
        18,
        if on { "url(#channel)" } else { "#15141f" },
        "url(#border)",
    );
    b.fade(0.83);
    for k in 0..4 {
        for j in 0..2 {
            b.dot(x + 158 + 7 * k, 221 + 6 * j, 2, "#0d0c14");
        }
    }
    b.end();
    b.label(
        x + 19,
        225,
        13,
        MONO,
        &format!("CH  0{index}"),
        if on { IRIS } else { MUTED },
        0.45,
        0.,
    );
    let col = match index {
        1 => "#9f7cff",
        2 => "#7ca2ff",
        3 => "#1fd686",
        _ => "#7785ef",
    };
    b.fade(if on { 0.15 } else { 0.10 });
    b.rect(x + 18, 249, 39, 39, 11, col);
    b.end();
    if index < 3 {
        b.icon(x + 38, 268, 23, ico, col);
    } else {
        b.filled(x + 38, 268, 24, ico, col);
    }
    b.txt(x + 68, 268, 17, B, label, if on { W } else { DIM });
    wave(b, x + 21, 320, index, on);
    b.line(x + 18, 353, x + 183, 353, "#393649", 1.);
    let start = 377;
    let end = 603;
    let yy = end - (end - start) * value / 100;
    b.fade(0.48);
    b.ellipse(
        center,
        yy,
        92,
        84,
        if on { "url(#lit)" } else { "url(#sh)" },
    );
    b.end();
    // Stereo LED ladders, engraved scales and recessed fader slot.
    for k in 0..2 {
        let level = peak - (index * 5 + 1) % 7 * k;
        let xx = x + 28 + k * 10;
        b.boxy(xx - 2, start - 3, 11, 233, 3, "#0a0814", "#322d41");
        for j in 0..46 {
            let lit = if j < level || j == level + 2 && level > 0 {
                meter_ink(j as f32 / 46.)
            } else {
                "#302c40"
            };
            b.rect(xx, end - j * 5, 7, 3, 1, lit);
        }
    }
    let cx = x + 103;
    b.boxy(cx - 6, start - 4, 12, 236, 6, "#080711", "#4a455b");
    b.rect(cx - 2, start, 4, 227, 2, "#262335");
    if on {
        b.rect(cx - 2, yy, 4, end - yy, 2, "#926afe");
    }
    for j in 0..=30 {
        let y = start + (end - start) * j / 30;
        let major = j % 5 == 0;
        let len = if major { 13 } else { 6 };
        let color = if major { "#858095" } else { "#4b465e" };
        b.line(cx + 16, y, cx + 16 + len, y, color, 1.);
        b.line(cx - 16, y, cx - 16 - len, y, color, 1.);
        if major {
            b.right(
                x + 177,
                y,
                13,
                MONO,
                ["+6", "0", "−6", "−12", "−24", "−48", "−∞"][(j / 5) as usize],
                if j == 5 && on { IRIS } else { MUTED },
            );
        }
    }
    knob(b, cx, yy, on);
    b.line(x + 18, 635, x + 183, 635, "#373344", 1.);
    b.label(
        x + 19,
        682,
        30,
        H,
        &format!("{value}%"),
        if on { W } else { MUTED },
        -1.35,
        0.,
    );
    let bg = if on { "url(#keys)" } else { "#382431" };
    b.boxy(
        x + 137,
        660,
        45,
        44,
        12,
        bg,
        if on { "#544c6b" } else { "#734258" },
    );
    b.icon(
        x + 160,
        682,
        22,
        if !on {
            ic::SPEAKER_SLASH
        } else if index == 2 {
            ic::MICROPHONE
        } else {
            ic::SPEAKER_HIGH
        },
        if on { IRIS } else { "#ff9cba" },
    );
}
pub fn draw() {
    let mut b = Board::new("02-pulso");
    b.raw(r##"<defs>
 <linearGradient id="handle" x2="0" y2="1"><stop stop-color="#d1ccdd"/><stop offset=".13" stop-color="#8c839b"/><stop offset=".4" stop-color="#67657e"/><stop offset=".5" stop-color="#4d4661"/><stop offset=".6" stop-color="#7a738a"/><stop offset=".91" stop-color="#a29fb5"/><stop offset="1" stop-color="#474457"/></linearGradient>
 <linearGradient id="offHandle" x2="0" y2="1"><stop stop-color="#696574"/><stop offset=".5" stop-color="#2e2a3f"/><stop offset=".93" stop-color="#4e4d5b"/><stop offset="1" stop-color="#252331"/></linearGradient>
 <linearGradient id="channel" x1=".1" y1="0" x2=".5" y2="1"><stop stop-color="#282338"/><stop offset=".4" stop-color="#1d1a2c"/><stop offset="1" stop-color="#191724"/></linearGradient>
 </defs>"##);
    b.rect(0, 0, 1440, 900, 0, "#0d0c14");
    b.fade(0.24);
    b.ellipse(288, 145, 830, 411, "url(#lit)");
    b.end();
    b.rect(0, 0, 1440, 89, 0, "#13111e");
    b.logo(45, 44);
    b.line(191, 29, 191, 60, GRAY, 1.);
    b.icon(240, 45, 22, ic::FADERS, IRIS);
    b.txt(264, 45, 16, B, "Estúdio", W);
    b.rect(220, 86, 118, 3, 1, "#b396ff");
    b.icon(389, 45, 21, ic::MONITOR_PLAY, DIM);
    b.txt(411, 45, 16, M, "Assistir", DIM);
    b.dot(1041, 45, 4, "#b599fd");
    b.txt(1056, 45, 15, M, "Prévia local", "#e3d9fa");
    b.line(1167, 31, 1167, 59, GRAY, 1.);
    b.icon(1208, 45, 23, ic::GEAR_SIX, DIM);
    b.avatar(1267, 45, 40, 0);
    b.icon(1334, 45, 17, ic::MINUS, DIM);
    b.icon(1387, 45, 18, ic::X, DIM);
    b.line(0, 89, 1440, 89, "#322e42", 1.);
    b.label(46, 147, 38, H, "Mixer de áudio", W, -1.75, 0.);
    b.boxy(313, 147 - 14, 93, 28, 7, "#2a2242", "#46365e");
    b.mid(359, 147, 13, B, "3 ativos", IRIS);
    b.boxy(717, 126, 181, 43, 11, "url(#keys)", "#4e465f");
    b.icon(741, 148, 18, ic::PLUS, W);
    b.txt(761, 148, 15, B, "Adicionar canal", W);
    for (j, (label, ico, v, peak)) in [
        ("Jogo", ic::GAME_CONTROLLER, 85, 36),
        ("Microfone", ic::MICROPHONE, 68, 23),
        ("Spotify", fi::SPOTIFY_LOGO, 40, 16),
        ("Discord", fi::DISCORD_LOGO, 0, 0),
    ]
    .into_iter()
    .enumerate()
    {
        channel(
            &mut b,
            46 + j as i32 * 217,
            j as i32 + 1,
            label,
            ico,
            v,
            peak,
        );
    }
    b.boxy(46, 751, 853, 104, 17, "url(#channel)", "#393648");
    b.icon(82, 803, 26, ic::HEADPHONES, IRIS);
    b.txt(109, 793, 17, B, "Saída principal", W);
    b.txt(109, 817, 14, R, "Estéreo • 48 kHz", DIM);
    for i in 0..2 {
        b.txt(
            286,
            792 + i * 21,
            13,
            MONO,
            if i == 0 { "L" } else { "R" },
            DIM,
        );
        for j in 0..69 {
            b.rect(
                309 + j * 6,
                786 + i * 21,
                4,
                13,
                1,
                if j < 54 - i * 4 {
                    meter_ink(j as f32 / 69.)
                } else {
                    "#3a354b"
                },
            );
        }
    }
    b.right(808, 804, 16, MONO, "−6 dB", W);
    b.icon(854, 804, 24, ic::FADERS_HORIZONTAL, DIM);
    b.line(934, 126, 934, 852, "#302c41", 1.);
    b.txt(971, 147, 27, H, "Transmissão", W);
    b.icon(1267, 147, 18, ic::SWAP, IRIS);
    b.txt(1286, 147, 15, M, "Trocar fonte", IRIS);
    b.clip("live", 970, 199, 422, 237, 18);
    b.art("velvet", 970, 199, 422, 237);
    b.rect(970, 310, 422, 126, 0, "url(#darken)");
    b.end();
    b.stroke(970, 199, 422, 237, 18, "url(#border)", 1.);
    b.fade(0.80);
    b.boxy(989, 217, 101, 29, 8, "#171129", "#706198");
    b.end();
    b.icon(1007, 232, 16, ic::EYE, W);
    b.cap(1025, 232, 10, "PRÉVIA", W);
    b.icon(1001, 402, 22, ic::MONITOR, W);
    b.txt(1024, 402, 16, B, "Monitor 1", W);
    b.icon(1359, 402, 21, ic::CORNERS_OUT, W);
    for (j, (lab, t)) in [
        ("Resolução", "1080p"),
        ("Quadros", "60 fps"),
        ("Taxa de bits", "18 Mb/s"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 970 + 145 * j as i32;
        b.txt(x, 469, 14, M, lab, DIM);
        b.boxy(x, 489, 132, 48, 11, "#201e2c", "#3d394b");
        b.txt(x + 16, 513, 16, B, t, W);
        b.icon(x + 108, 513, 16, ic::CARET_DOWN, DIM);
    }
    b.boxy(970, 561, 422, 199, 17, "#191725", "#373347");
    b.icon(1001, 597, 23, ic::CURSOR_CLICK, IRIS);
    b.txt(1025, 597, 18, B, "Controle remoto", W);
    b.icon(1357, 597, 20, ic::SHIELD_CHECK, DIM);
    b.line(993, 626, 1369, 626, "#3a354c", 1.);
    for (j, (t, ico)) in [("Mouse", ic::MOUSE), ("Teclado", ic::KEYBOARD)]
        .into_iter()
        .enumerate()
    {
        let y = 664 + 56 * j as i32;
        b.icon(1003, y, 22, ico, DIM);
        b.txt(1031, y, 16, M, t, W);
        b.toggle(1345, y, false);
    }
    b.launch(970, 785, 422, 70, 16);
    b.export();
}
