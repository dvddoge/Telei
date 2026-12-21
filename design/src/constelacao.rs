mod call;
mod crew;
mod world;
pub use call::motion_plate as plate;
pub fn draw() {
    std::fs::create_dir_all("cache").unwrap();
    crew::render();
    world::render();
    call::paint();
    let result = resvg::tiny_skia::Pixmap::load_png("04-constelacao.png").unwrap();
    assert_eq!((result.width(), result.height()), (2880, 1800));
    crate::board::pixmap_down(&result, "cache/constelacao-small.png", 864);
    result
        .clone_rect(resvg::tiny_skia::IntRect::from_xywh(740, 160, 1050, 480).unwrap())
        .unwrap()
        .save_png("cache/constelacao-speaker.png")
        .unwrap();
}
