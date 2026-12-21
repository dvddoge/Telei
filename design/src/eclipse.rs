use crate::board::*;
use egui_phosphor::regular as ic;
pub fn draw() {
    let mut b = Board::new("01-eclipse");
    b.art("eclipse", 0, 0, 1440, 900);
    b.raw(r##"<defs>
 <linearGradient id="horizon"><stop stop-color="#0b0819" stop-opacity=".98"/><stop offset=".26" stop-color="#100a21" stop-opacity=".83"/><stop offset=".54" stop-color="#120a25" stop-opacity="0"/></linearGradient>
 <linearGradient id="top" x2="0" y2="1"><stop stop-color="#090815" stop-opacity=".84"/><stop offset=".4" stop-color="#090815" stop-opacity=".12"/><stop offset="1" stop-color="#0b0618" stop-opacity="0"/></linearGradient>
 <linearGradient id="glass" x1="0" y1="0" x2=".7" y2="1"><stop stop-color="#26213b" stop-opacity=".89"/><stop offset=".57" stop-color="#1e1a32" stop-opacity=".9"/><stop offset="1" stop-color="#171424" stop-opacity=".96"/></linearGradient>
 <radialGradient id="table" cx=".65" cy="0" r=".5"><stop stop-color="#926aff" stop-opacity=".2"/><stop offset="1" stop-color="#a879ff" stop-opacity="0"/></radialGradient>
 </defs>"##);
    b.rect(0, 0, 1440, 340, 0, "url(#top)");
    b.rect(0, 0, 1440, 900, 0, "url(#horizon)");
    b.rect(0, 495, 1440, 405, 0, "url(#darken)");
    b.group("transform='translate(959 581) scale(.87)'");
    b.path("M-4 -32Q-5 -39 -1 -40Q4 -41 4 -35L4 -31L9 -27L9 -16L7 -12L5 -12L5 -2L8 1L2 1L-1 -13L-4 0L-9 0L-6 -4L-6 -14L-10 -14L-10 -23L-8 -29Z","#0f091e");
    b.path(
        "M-3 -30Q-7 -28 -7 -23L-7 -16H3V-28ZM-10 -3L-18 -1L-31 0L-50 7L41 9L28 3L17 2L13 -2Z",
        "#140c27",
    );
    b.line(-4, -35, -3, -38, "#ebbdff", 1.);
    b.line(5, -28, 8, -26, "#ffc6f1", 1.);
    b.line(-4, -23, -1, -23, "#d68fff", 1.5);
    b.end();
    b.logo(63, 61);
    b.fade(0.72);
    b.boxy(550, 32, 340, 58, 29, "#191428", "#534967");
    b.end();
    b.boxy(556, 38, 165, 46, 24, "#443267", "#8061ad");
    b.icon(588, 61, 23, ic::BROADCAST, "#e1d2ff");
    b.txt(612, 61, 16, B, "Transmitir", W);
    b.icon(759, 61, 21, ic::MONITOR_PLAY, "#c8c2db");
    b.txt(782, 61, 16, M, "Assistir", "#d9d2e7");
    b.icon(1232, 61, 23, ic::BELL_SIMPLE, W);
    b.dot(1239, 53, 5, "#2a193f");
    b.dot(1239, 53, 3, "#c39afa");
    b.icon(1287, 61, 24, ic::GEAR_SIX, W);
    b.fade(0.35);
    b.line(1320, 47, 1320, 75, DIM, 1.);
    b.end();
    b.avatar(1366, 61, 45, 0);
    b.dot(1383, 78, 7, "#131021");
    b.dot(1383, 78, 5, MINT);
    b.ellipse(86, 226, 18, 18, "url(#lit)");
    b.dot(86, 226, 4, "#dac2ff");
    b.cap(103, 226, 13, "PRÉVIA LOCAL", "#d6c2ff");
    b.label(76, 303, 88, H, "Monitor 1", W, -5., 0.);
    let x = 83;
    let y = 379;
    b.icon(x + 11, y, 22, ic::CORNERS_OUT, IRIS);
    b.txt(x + 32, y, 17, M, "1920 × 1080", "#ede8fb");
    b.dot(x + 156, y, 2, MUTED);
    b.icon(x + 187, y, 22, ic::STACK, IRIS);
    b.txt(x + 210, y, 17, M, "60 fps", "#ede8fb");
    b.dot(x + 282, y, 2, MUTED);
    b.icon(x + 311, y, 22, ic::PULSE, IRIS);
    b.txt(x + 333, y, 17, M, "18 Mb/s", "#ede8fb");
    b.fade(0.85);
    b.boxy(82, 430, 184, 52, 26, "#2a243e", "#584d73");
    b.end();
    b.icon(112, 456, 20, ic::SWAP, W);
    b.txt(136, 456, 16, B, "Trocar fonte", W);
    // A film strip that separates the standby art from a real screen preview.
    b.fade(0.85);
    b.boxy(1195, 547, 181, 46, 23, "#161027", "#6a5885");
    b.end();
    b.icon(1225, 570, 21, ic::EYE, W);
    b.txt(1249, 570, 15, M, "Ver minha tela", W);
    b.ellipse(722, 805, 770, 140, "url(#sh)");
    b.boxy(52, 623, 1336, 225, 29, "url(#glass)", "url(#border)");
    b.rect(53, 624, 1334, 223, 28, "url(#table)");
    b.fade(0.48);
    b.line(707, 624, 1057, 624, "#baa0fb", 1.1);
    b.end();
    for x in [462, 755, 1050] {
        b.fade(0.5);
        b.line(x, 657, x, 815, "#665a7d", 1.);
        b.end();
    }
    for (x, title, ico) in [
        (85, "Mixer de áudio", ic::WAVEFORM),
        (495, "Qualidade", ic::SLIDERS_HORIZONTAL),
        (787, "Controle remoto", ic::CURSOR_CLICK),
    ] {
        b.icon(x + 12, 671, 25, ico, IRIS);
        b.txt(x + 38, 671, 19, B, title, W);
    }
    b.icon(418, 671, 21, ic::FADERS_HORIZONTAL, DIM);
    for (y, name, ico, val) in [
        (735, "Sistema", ic::SPEAKER_HIGH, 84),
        (791, "Microfone", ic::MICROPHONE, 56),
    ] {
        b.icon(97, y, 21, ico, "#cbc4df");
        b.txt(123, y, 15, M, name, "#efeaff");
        for j in 0..32 {
            let p = j * 100 / 32;
            let color = if p > val {
                GRAY
            } else if p < 25 {
                "#8658fc"
            } else if p < 48 {
                "#a576ff"
            } else if p < 70 {
                "#c49bff"
            } else {
                "#edc4ff"
            };
            b.rect(221 + j * 5, y - 9, 3, 18, 1, color);
        }
        b.right(430, y, 14, M, &format!("{val}%"), "#e1d9f1");
    }
    for (y, ico, text) in [
        (735, ic::MONITOR, "1080p"),
        (791, ic::SPEEDOMETER, "60 fps"),
    ] {
        b.fade(0.65);
        b.boxy(495, y - 21, 227, 42, 11, "#312b46", "#544969");
        b.end();
        b.icon(520, y, 20, ico, "#cec0e6");
        b.txt(544, y, 16, M, text, W);
        b.icon(699, y, 17, ic::CARET_DOWN, DIM);
    }
    for (y, ico, text) in [(735, ic::MOUSE, "Mouse"), (791, ic::KEYBOARD, "Teclado")] {
        b.icon(800, y, 22, ico, "#d3cbe7");
        b.txt(825, y, 16, M, text, W);
        b.toggle(996, y, false);
    }
    b.icon(1148, 684, 19, ic::LOCK_SIMPLE, IRIS);
    b.txt(1168, 684, 15, M, "Sala privada", "#e3d9ff");
    b.icon(1279, 684, 15, ic::CARET_DOWN, IRIS);
    b.launch(1082, 729, 273, 69, 35);
    b.export();
}
