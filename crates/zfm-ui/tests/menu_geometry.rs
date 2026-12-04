//! Геометрия popup-меню: подменю НЕ наползает на родительскую панель.
//! Регрессия по скриншоту 2026-11-23 (View → дата/время): подменю открывалось
//! по панель-относительным row.x/row.y как по абсолютным — «наползало» влево
//! и вверх на родителя.

use iced::{Point, Rectangle, Size};
use zfm_ui::menu_bar::{clamp_to_viewport, submenu_origin};

// Числа из бага (скриншот): родитель rect=(6, 22, 163, h), строка j=13
// rows=(2, 249, 159, 19) (панель-относительные), подменю 188×118.
const PARENT: Rectangle = Rectangle {
    x: 6.0,
    y: 22.0,
    width: 163.0,
    height: 382.0,
};
const ROW: Rectangle = Rectangle {
    x: 2.0,
    y: 249.0,
    width: 159.0,
    height: 19.0,
};
const SUB: Size = Size {
    width: 188.0,
    height: 118.0,
};

#[test]
fn submenu_opens_right_of_parent_aligned_with_item() {
    // Широкое окно: подменю — у правого края родителя, верх — по верху пункта.
    let p = submenu_origin(PARENT, ROW, SUB, Size::new(1024.0, 768.0));
    // Не наползает: левая граница ≥ правой границы родителя − заход борта.
    assert!(
        p.x >= PARENT.x + PARENT.width - 3.0,
        "подменю наползает на родителя: x={} при правом крае {}",
        p.x,
        PARENT.x + PARENT.width
    );
    assert!((p.x - 166.0).abs() < 0.01, "x={} (ожидали 166)", p.y);
    // Верх подменю — по верху строки-родителя (панель-относительный row.y
    // обязан учитываться через parent_rect.y: 22+249-2=269, а не 247).
    assert!((p.y - 269.0).abs() < 0.01, "y={} (ожидали 269)", p.y);
}

#[test]
fn regression_2026_11_23_screenshot_numbers() {
    // Битая сборка давала (101, 247) — подменю поверх родителя. Новая — (166, 269).
    let p = submenu_origin(PARENT, ROW, SUB, Size::new(1024.0, 768.0));
    assert!(p.x > 101.0 + 40.0, "x снова как в баге: {}", p.x);
    assert!(p.y > 247.0 + 10.0, "y снова как в баге: {}", p.y);
}

#[test]
fn submenu_flips_left_when_no_room_right() {
    // Родитель прижат вправо: подменю не влезает справа → флип влево (Win32).
    let parent = Rectangle::new(Point::new(200.0, 22.0), Size::new(163.0, 382.0));
    let p = submenu_origin(parent, ROW, SUB, Size::new(500.0, 768.0));
    // Справа было бы 360+188=548 > 500 → слева от родителя: 200-188+3=15.
    assert!((p.x - 15.0).abs() < 0.01, "флип влево: x={}", p.x);
    assert!(p.x + SUB.width <= 500.0, "подменю вылезло вправо за экран");
}

#[test]
fn submenu_clamps_bottom_into_viewport() {
    let p = submenu_origin(PARENT, ROW, SUB, Size::new(1024.0, 300.0));
    assert!((p.y - (300.0 - 118.0)).abs() < 0.01, "y={}", p.y);
    assert!(p.y + SUB.height <= 300.0);
}

#[test]
fn root_popup_fits_viewport() {
    // Корневой popup (ПКМ у правого нижнего края) — вписывается в окно.
    let p = clamp_to_viewport(SUB, 280.0, 390.0, Size::new(305.0, 418.0));
    assert!((p.x - (305.0 - 188.0)).abs() < 0.01, "x={}", p.x);
    assert!((p.y - (418.0 - 118.0)).abs() < 0.01, "y={}", p.y);
    // В центре — не двигается.
    let p = clamp_to_viewport(SUB, 100.0, 100.0, Size::new(1024.0, 768.0));
    assert_eq!((p.x, p.y), (100.0, 100.0));
}
