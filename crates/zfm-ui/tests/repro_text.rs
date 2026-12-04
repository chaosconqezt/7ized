//! Headless-воспроизведение порезки текста ячеек (uploads/image-3.png).
//! Рисует те же fill_text, что details_list.rs, через iced_tiny_skia напрямую
//! и печатает ASCII-арт полос, чтобы увидеть срезы без дисплея.

use iced_tiny_skia::Renderer;
use iced_tiny_skia::core::text::{Alignment, LineHeight, Renderer as _, Shaping, Text, Wrapping};
use iced_tiny_skia::core::{Color, Font, Pixels, Point, Rectangle, Size, alignment};
use iced_tiny_skia::graphics::Viewport;

const ROW_H: f32 = 17.0;
const TEXT_SIZE: f32 = 11.0;

fn cell_text(
    content: &str,
    x: f32,
    y: f32,
    w: f32,
    clip_w: f32,
) -> (Text<String>, Point, Rectangle) {
    (
        Text {
            content: content.to_string(),
            bounds: Size::new(w - 8.0, ROW_H),
            size: Pixels(TEXT_SIZE),
            line_height: LineHeight::Absolute(Pixels(ROW_H)),
            font: Font::DEFAULT,
            align_x: Alignment::Left,
            align_y: alignment::Vertical::Center,
            shaping: Shaping::Advanced,
            wrapping: Wrapping::None,
        },
        Point::new(x + 4.0, y),
        Rectangle::new(Point::new(x, y), Size::new(clip_w, ROW_H)),
    )
}

fn draw_rows(renderer: &mut Renderer) {
    // 12 строк как в списке: Name (175) + Modified (100) + Created (100)
    for i in 0..12 {
        let y = 20.0 + i as f32 * ROW_H;
        let (t, p, c) = cell_text(&format!("file-name-{i}"), 0.0, y, 175.0, 175.0);
        renderer.fill_text(t, p, Color::BLACK, c);
        let (t, p, c) = cell_text("2026-07-02 21:57", 175.0, y, 100.0, 100.0);
        renderer.fill_text(t, p, Color::BLACK, c);
        let (t, p, c) = cell_text("2026-07-02 21:57", 275.0, y, 100.0, 100.0);
        renderer.fill_text(t, p, Color::BLACK, c);
    }
}

fn art(buf: &[u8], w: usize, x0: usize, x1: usize, y0: usize, y1: usize, label: &str) {
    println!("--- {label}");
    for y in y0..y1 {
        let mut line = String::new();
        for x in x0..x1 {
            let i = (y * w + x) * 4;
            let b = (buf[i] as u32 + buf[i + 1] as u32 + buf[i + 2] as u32) / 3;
            line.push(if b < 120 {
                '#'
            } else if b < 230 {
                '.'
            } else {
                ' '
            });
        }
        println!("{y:3} |{line}|");
    }
}

fn analyze(buf: &[u8], w: usize, x0: usize, x1: usize, y0: usize, y1: usize, label: &str) {
    // кластеры тёмных пикселей по строкам — как в анализе скрина
    let mut clusters: Vec<(usize, usize, usize)> = vec![];
    let mut cur: Option<(usize, usize, usize)> = None;
    for y in y0..y1 {
        let c = (x0..x1)
            .filter(|&x| {
                let i = (y * w + x) * 4;
                (buf[i] as u32 + buf[i + 1] as u32 + buf[i + 2] as u32) / 3 < 120
            })
            .count();
        if c > 0 {
            match &mut cur {
                Some(k) => {
                    k.1 = y;
                    k.2 += c;
                }
                None => cur = Some((y, y, c)),
            }
        } else if let Some(k) = cur.take() {
            clusters.push(k);
        }
    }
    if let Some(k) = cur.take() {
        clusters.push(k);
    }
    println!("--- {label}");
    for (a, b, s) in clusters {
        println!("  y {a}-{b} h={} dark={s}", b - a + 1);
    }
}

#[test]
fn repro_full_damage() {
    let mut renderer = Renderer::new(Font::DEFAULT, Pixels(TEXT_SIZE));
    draw_rows(&mut renderer);
    let viewport = Viewport::with_physical_size(Size::new(400, 250), 1.0);
    let buf =
        iced_tiny_skia::window::compositor::screenshot(&mut renderer, &viewport, Color::WHITE);
    let w = 400;
    // Name (x 4..170), Modified (x 179..370), Created (x 279..370)
    analyze(&buf, w, 4, 170, 20, 224, "Name (full damage)");
    analyze(&buf, w, 179, 270, 20, 224, "Modified (full damage)");
    analyze(&buf, w, 279, 370, 20, 224, "Created (full damage)");
    art(
        &buf,
        w,
        179,
        264,
        20 + 17,
        20 + 2 * 17,
        "Modified row1 art (full damage)",
    );
}

#[test]
fn repro_partial_damage() {
    let mut renderer = Renderer::new(Font::DEFAULT, Pixels(TEXT_SIZE));
    draw_rows(&mut renderer);
    let viewport = Viewport::with_physical_size(Size::new(400, 250), 1.0);

    // Кадр 1: полный ущерб — всё нарисовано
    let mut pixmap = tiny_skia::Pixmap::new(400, 250).unwrap();
    let mut mask = tiny_skia::Mask::new(400, 250).unwrap();
    renderer.draw(
        &mut pixmap.as_mut(),
        &mut mask,
        &viewport,
        &[Rectangle::with_size(Size::new(400.0, 250.0))],
        Color::WHITE,
    );

    // Кадр 2: частичный ущерб — полоса через середину текста строки 1
    // (как при damage::diff после частичного изменения)
    let damage = Rectangle::new(Point::new(0.0, 20.0 + ROW_H + 9.0), Size::new(400.0, 60.0));
    renderer.draw(
        &mut pixmap.as_mut(),
        &mut mask,
        &viewport,
        &[damage],
        Color::WHITE,
    );

    let buf = pixmap.data().to_vec();
    analyze(
        &buf,
        400,
        179,
        270,
        20,
        224,
        "Modified (после частичного damage +9)",
    );
    art(
        &buf,
        400,
        179,
        264,
        20,
        20 + 3 * 17,
        "Modified rows 0..2 art (partial damage)",
    );
}
