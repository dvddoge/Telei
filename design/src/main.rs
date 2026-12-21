mod art;
mod board;
mod chrome;
mod constelacao;
mod eclipse;
mod orbita;
mod pulso;
fn main() {
    if std::env::args().nth(1).as_deref() == Some("plate") {
        constelacao::plate();
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("constelacao") {
        constelacao::draw();
        return;
    }
    art::prepare();
    chrome::render();
    eclipse::draw();
    pulso::draw();
    orbita::draw();
    review();
}
fn review() {
    use resvg::tiny_skia::*;
    let mut proof = Pixmap::new(1480, 640).unwrap();
    proof.fill(Color::from_rgba8(6, 5, 13, 255));
    for (n, (id, x, y)) in [
        ("01-eclipse", 1057, 666),
        ("02-pulso", 41, 334),
        ("03-orbita", 13, 316),
    ]
    .into_iter()
    .enumerate()
    {
        let full = Pixmap::load_png(format!("{id}.png")).unwrap();
        let left = n as i32 * 500;
        let crop = full
            .clone_rect(IntRect::from_xywh(x * 2, y * 2, 480, 320).unwrap())
            .unwrap();
        proof.draw_pixmap(
            left,
            320,
            crop.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        let small = Pixmap::load_png(format!("cache/{id}.png")).unwrap();
        proof.draw_pixmap(
            0,
            0,
            small.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bicubic,
                ..Default::default()
            },
            Transform::from_scale(1. / 3., 1. / 3.).post_translate(left as f32, 0.),
            None,
        );
    }
    proof.save_png("cache/proof.png").unwrap();
}
