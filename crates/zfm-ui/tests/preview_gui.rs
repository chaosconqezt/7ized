//! Визуальная проверка «буквенных иконок» (тулбар/список/адрес) без дисплея:
//! рисует макет как в эталоне 2026-11-23 и сохраняет RGBA-дамп (см. shell).
//! Якорь fill_text = точка привязки по align: Left — левый край текста,
//! Center — центр, Right — правый край.

use iced_tiny_skia::Renderer;
use iced_tiny_skia::core::Font;
use iced_tiny_skia::core::Pixels;
use iced_tiny_skia::core::Point;
use iced_tiny_skia::core::Rectangle;
use iced_tiny_skia::core::Size;
use iced_tiny_skia::core::alignment;
use iced_tiny_skia::core::renderer::Renderer as _;
use iced_tiny_skia::core::text::{Alignment, LineHeight, Renderer as _, Shaping, Text, Wrapping};

use zfm_ui::theme;
use zfm_ui::widgets::draw_letter;

const W: f32 = 858.0;
const H: f32 = 497.0;

/// Подпись: anchor — точка привязки по align_x/align_y, size — bounds текста.
fn label(renderer: &mut Renderer, s: &str, anchor: Point, size: Size, sz: f32, align_x: Alignment) {
    renderer.fill_text(
        Text {
            content: s.to_string(),
            bounds: size,
            size: Pixels(sz),
            line_height: LineHeight::Absolute(Pixels(size.height)),
            font: Font::DEFAULT,
            align_x,
            align_y: alignment::Vertical::Center,
            shaping: Shaping::Advanced,
            wrapping: Wrapping::None,
        },
        anchor,
        theme::TEXT,
        Rectangle::new(
            Point::new(anchor.x - size.width, anchor.y - size.height),
            Size::new(size.width * 3.0, size.height * 3.0),
        ),
    );
}

#[test]
fn preview_letters_layout() {
    let mut r = Renderer::new(Font::DEFAULT, Pixels(theme::TEXT_SIZE));
    let tb_h = theme::TOOLBAR_H_LARGE + theme::MENU_H;
    let addr_y = tb_h + theme::ADDRESS_H / 2.0;
    let list_y = tb_h + theme::ADDRESS_H;

    // Фон: тулбар-серый сверху, список белый, статус серый.
    r.fill_quad(
        iced_tiny_skia::core::renderer::Quad {
            bounds: Rectangle::new(Point::ORIGIN, Size::new(W, tb_h + theme::MENU_H)),
            ..Default::default()
        },
        theme::CHROME_BG,
    );
    r.fill_quad(
        iced_tiny_skia::core::renderer::Quad {
            bounds: Rectangle::new(Point::new(0.0, list_y), Size::new(W, H - list_y)),
            ..Default::default()
        },
        theme::CONTENT_BG,
    );
    r.fill_quad(
        iced_tiny_skia::core::renderer::Quad {
            bounds: Rectangle::new(
                Point::new(0.0, H - theme::STATUS_H),
                Size::new(W, theme::STATUS_H),
            ),
            ..Default::default()
        },
        theme::CHROME_BG,
    );

    // Тулбар: 7 кнопок «буква + подпись», содержимое по центру кнопки.
    let tools = [
        ("Add", "A", theme::ICON_ADD),
        ("Extract", "E", theme::ICON_EXTRACT),
        ("Test", "T", theme::ICON_TEST),
        ("Copy", "C", theme::ICON_COPY),
        ("Move", "M", theme::ICON_MOVE),
        ("Delete", "D", theme::ICON_DELETE),
        ("Info", "I", theme::ICON_INFO),
    ];
    let pad = 2.0;
    for (i, (name, glyph, color)) in tools.iter().enumerate() {
        let cx = pad + theme::TOOLBAR_BTN_W / 2.0 + i as f32 * (theme::TOOLBAR_BTN_W + 1.0);
        let cy = tb_h / 2.0;
        draw_letter(
            &mut r,
            glyph,
            theme::TOOLBAR_ICON_LARGE,
            Point::new(cx, cy - 8.0),
            *color,
            Rectangle::new(Point::new(0.0, 0.0), Size::new(W, tb_h)),
        );
        label(
            &mut r,
            name,
            Point::new(cx, cy + 12.0),
            Size::new(theme::TOOLBAR_BTN_W, 14.0),
            theme::TEXT_SIZE,
            Alignment::Center,
        );
    }

    // Панель пути: [U] [F][путь][▾].
    let addr_clip = Rectangle::new(Point::new(0.0, tb_h), Size::new(W, theme::ADDRESS_H));
    draw_letter(
        &mut r,
        "U",
        11.0,
        Point::new(16.0, addr_y),
        theme::ICON_UP,
        addr_clip,
    );
    r.fill_quad(
        iced_tiny_skia::core::renderer::Quad {
            bounds: Rectangle::new(
                Point::new(34.0, tb_h + 4.0),
                Size::new(W - 40.0, theme::ADDRESS_H - 8.0),
            ),
            border: theme::border1(theme::BORDER),
            ..Default::default()
        },
        theme::CONTENT_BG,
    );
    draw_letter(
        &mut r,
        "F",
        11.0,
        Point::new(46.0, addr_y),
        theme::ICON_FOLDER,
        addr_clip,
    );
    label(
        &mut r,
        "C:\\vibecode\\7ized",
        Point::new(58.0, addr_y),
        Size::new(300.0, 18.0),
        theme::TEXT_SIZE,
        Alignment::Left,
    );

    // Панели: 2 списка с шапками колонок, разделённые сплиттером.
    let panel_w = (W - 7.0) / 2.0;
    let header_y = list_y;
    let body_y = list_y + theme::ROW_H + 2.0;
    for (px, rows) in [
        (
            0.0,
            [
                ("2026-11-23", "F", theme::ICON_FOLDER, "Folder", ""),
                ("7rutz.zip", "D", theme::ICON_FILE, "ZIP", "2 KB"),
                ("crates.7z", "A", theme::ICON_ARCHIVE, "7z", "8 KB"),
                ("zfm.exe", "D", theme::ICON_FILE, "App", "2 MB"),
            ],
        ),
        (
            panel_w + 7.0,
            [
                ("Local Disk (C:)", "F", theme::ICON_FOLDER, "Disk", ""),
                ("Data (D:)", "F", theme::ICON_FOLDER, "Disk", ""),
                ("DVD RW (E:)", "F", theme::ICON_FOLDER, "Drive", ""),
                ("ref", "F", theme::ICON_FOLDER, "Folder", ""),
            ],
        ),
    ] {
        // Шапка колонок.
        r.fill_quad(
            iced_tiny_skia::core::renderer::Quad {
                bounds: Rectangle::new(
                    Point::new(px, header_y),
                    Size::new(panel_w, theme::ROW_H + 2.0),
                ),
                border: theme::border1(theme::BORDER),
                ..Default::default()
            },
            theme::CHROME_BG,
        );
        for (cx, cw, name) in [
            (px + 22.0, panel_w * 0.45, "Name"),
            (px + panel_w * 0.55, panel_w * 0.16, "Size"),
            (px + panel_w * 0.72, panel_w * 0.14, "Type"),
            (px + panel_w * 0.82, panel_w * 0.18, "Modified"),
        ] {
            label(
                &mut r,
                name,
                Point::new(cx, header_y + theme::ROW_H / 2.0 + 1.0),
                Size::new(cw, theme::ROW_H),
                theme::TEXT_SIZE,
                Alignment::Left,
            );
        }
        // Строки: F — папка, D — файл, A — архив.
        for (i, (name, glyph, color, ty, size)) in rows.iter().enumerate() {
            let y = body_y + theme::ROW_H * (i as f32 + 0.5) + 2.0;
            draw_letter(
                &mut r,
                glyph,
                12.0,
                Point::new(px + 11.0, y),
                *color,
                Rectangle::new(Point::new(px, y - 8.5), Size::new(20.0, theme::ROW_H)),
            );
            label(
                &mut r,
                name,
                Point::new(px + 22.0, y),
                Size::new(panel_w * 0.45, theme::ROW_H),
                theme::TEXT_SIZE,
                Alignment::Left,
            );
            label(
                &mut r,
                size,
                Point::new(px + panel_w * 0.55, y),
                Size::new(panel_w * 0.16, theme::ROW_H),
                theme::TEXT_SIZE,
                Alignment::Right,
            );
            label(
                &mut r,
                ty,
                Point::new(px + panel_w * 0.72, y),
                Size::new(panel_w * 0.14, theme::ROW_H),
                theme::TEXT_SIZE,
                Alignment::Left,
            );
        }
    }
    // Сплиттер.
    r.fill_quad(
        iced_tiny_skia::core::renderer::Quad {
            bounds: Rectangle::new(
                Point::new(panel_w, list_y),
                Size::new(7.0, H - list_y - theme::STATUS_H),
            ),
            border: theme::border1(theme::BORDER_LIGHT),
            ..Default::default()
        },
        theme::CHROME_BG,
    );

    // Меню-бар (M1: рисованное на всех платформах).
    let mut mx = 8.0;
    for (name, hot) in [
        ("File", true),
        ("Edit", false),
        ("View", false),
        ("Favorites", false),
        ("Tools", false),
        ("Help", false),
    ] {
        let w = name.len() as f32 * 8.0 + 18.0;
        if hot {
            r.fill_quad(
                iced_tiny_skia::core::renderer::Quad {
                    bounds: Rectangle::new(
                        Point::new(mx - 4.0, 1.0),
                        Size::new(w, theme::MENU_H - 2.0),
                    ),
                    ..Default::default()
                },
                theme::HOVER_BG,
            );
        }
        label(
            &mut r,
            name,
            Point::new(mx + w / 2.0 - 4.0, theme::MENU_H / 2.0 + 1.0),
            Size::new(w, theme::MENU_H),
            theme::TEXT_SIZE,
            Alignment::Left,
        );
        mx += w;
    }

    // Статус.
    label(
        &mut r,
        "0 / 5 object(s) selected",
        Point::new(8.0, H - theme::STATUS_H / 2.0),
        Size::new(220.0, theme::STATUS_H),
        theme::TEXT_SIZE,
        Alignment::Left,
    );
    label(
        &mut r,
        "524 288 bytes",
        Point::new(W - 180.0, H - theme::STATUS_H / 2.0),
        Size::new(172.0, theme::STATUS_H),
        theme::TEXT_SIZE,
        Alignment::Right,
    );

    let viewport =
        iced_tiny_skia::graphics::Viewport::with_physical_size(Size::new(W as u32, H as u32), 1.0);
    let buf = iced_tiny_skia::window::compositor::screenshot(&mut r, &viewport, theme::CONTENT_BG);
    std::fs::write(std::env::temp_dir().join("zfm_preview_letters.rgba"), &buf).unwrap();
    std::fs::write(
        std::env::temp_dir().join("zfm_preview_letters.size"),
        format!("{W}x{H}"),
    )
    .unwrap();
}
