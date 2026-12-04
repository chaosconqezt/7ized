//! Токены оформления zfm-ui: палитра, метрики, производные стили.
//!
//! Одна тема, без анимаций/теней/блюра (ТЗ): плоские бордеры 1 px.
//! Контраст приглушён (запрос 2026-11-24): без чистого чёрного и белого —
//! текст тёмно-серый, белый мягкий, лёгкий холодный подтон.
//! Цвета букв-иконок — по эталону 7zFM (скриншот 2026-11-23).
use iced::{Background, Border, Color};

// ── Палитра ──────────────────────────────────────────────────────
/// Фон «хрома»: меню-бар, тулбары, адресная строка, статус-бар, попапы.
pub const CHROME_BG: Color = Color::from_rgb(0.937, 0.937, 0.949); // #EFEFF2
/// Фон рабочей области (список, поля ввода).
pub const CONTENT_BG: Color = Color::from_rgb(0.980, 0.980, 0.988); // #FAFAFC
/// Текст (не чистый чёрный).
pub const TEXT: Color = Color::from_rgb(0.184, 0.184, 0.208); // #2F2F35
/// Приглушённый текст (акселераторы меню).
pub const ACCEL_TEXT: Color = Color::from_rgb(0.357, 0.357, 0.388); // #5B5B63
/// Серый (disabled) текст.
pub const TEXT_DISABLED: Color = Color::from_rgb(0.639, 0.639, 0.667); // #A3A3AA
/// Выделение, наведение, открытый заголовок меню.
pub const HIGHLIGHT: Color = Color::from_rgb(0.812, 0.878, 0.957); // #CFE0F4
/// Рамка выделения.
pub const HIGHLIGHT_BORDER: Color = Color::from_rgb(0.659, 0.769, 0.894); // #A8C4E4
/// Наведение на плоскую кнопку.
pub const HOVER_BG: Color = Color::from_rgb(0.886, 0.910, 0.945); // #E2E8F1
/// Обычная рамка 1 px.
pub const BORDER: Color = Color::from_rgb(0.706, 0.706, 0.737); // #B4B4BC
/// Светлая рамка/линия (границы колонок, сетка, разделители).
pub const BORDER_LIGHT: Color = Color::from_rgb(0.855, 0.855, 0.875); // #DADADF
/// Текст ошибки валидации.
pub const ERROR: Color = Color::from_rgb(0.698, 0.227, 0.184); // #B23A2F

// ── «Иконки»-буквы: цвета иконок эталона (7zFM) ─────────────────
pub const ICON_ADD: Color = Color::from_rgb(0.0, 1.0, 0.0); // #00FF00 «+»
pub const ICON_EXTRACT: Color = Color::from_rgb(0.0, 0.0, 1.0); // #0000FF «−»
pub const ICON_TEST: Color = Color::from_rgb(0.0, 1.0, 1.0); // #00FFFF «V»
pub const ICON_COPY: Color = Color::from_rgb(0.0, 0.5, 0.5); // #008080 «→»
pub const ICON_MOVE: Color = Color::from_rgb(0.0, 0.0, 0.5); // #000080 «→»
pub const ICON_DELETE: Color = Color::from_rgb(1.0, 0.0, 0.0); // #FF0000 «✕»
pub const ICON_INFO: Color = Color::from_rgb(1.0, 1.0, 0.0); // #FFFF00 «i»
pub const ICON_UP: Color = Color::from_rgb(0.0, 0.63, 0.0); // #00A000 «↑»
pub const ICON_FOLDER: Color = Color::from_rgb(0.85, 0.63, 0.16); // #D9A028
pub const ICON_ARCHIVE: Color = Color::from_rgb(0.75, 0.54, 0.09); // #C08A18
pub const ICON_FILE: Color = Color::from_rgb(0.48, 0.47, 0.45); // #7A7872
/// Затемнение для контура буквы-иконки (только для крупных, sz ≥ 14).
pub const ICON_OUTLINE_K: f32 = 0.3;
/// Контур только для букв крупнее этого размера (мелкие мутят).
pub const ICON_OUTLINE_MIN_SZ: f32 = 14.0;

// ── Метрики (logical px) ────────────────────────────────────────
/// Единый шрифт UI («13 pt весь», запрос 2026-11-24): 8 pt MS Shell Dlg
/// (GuiCommon.rc:47 MY_FONT) + масштаб пользователя. Всё, включая подписи
/// тулбара (исключение из «+1 pt» снято тем же запросом).
pub const TEXT_SIZE: f32 = 13.0;
/// Высота строки списка: 17 px (Win32 listview item при 8 pt).
pub const ROW_H: f32 = 17.0;
/// Высота меню-бара.
pub const MENU_H: f32 = 21.0;
/// Высота тулбара (маленькие кнопки 24 + 1 px бордер).
pub const TOOLBAR_H: f32 = 26.0;
/// Тулбар с крупными кнопками (иконка над подписью, эталон 2026-11-23).
pub const TOOLBAR_H_LARGE: f32 = 58.0;
/// Ширина кнопки тулбара (обе раскладки; 92→84 — «чуть уменьшить», 2026-11-24).
pub const TOOLBAR_BTN_W: f32 = 84.0;
/// Буква-иконка крупной кнопки тулбара (24→21 — «чуть уменьшить», 2026-11-24).
pub const TOOLBAR_ICON_LARGE: f32 = 21.0;
/// Буква-иконка компактной кнопки тулбара.
pub const TOOLBAR_ICON_SMALL: f32 = 12.0;
/// Высота адресной строки.
pub const ADDRESS_H: f32 = 25.0;
/// Высота статус-бара.
pub const STATUS_H: f32 = 21.0;

// ── Производные стили ───────────────────────────────────────────

pub fn chrome_bg() -> Background {
    Background::Color(CHROME_BG)
}

pub fn content_bg() -> Background {
    Background::Color(CONTENT_BG)
}

/// Полупрозрачный затемняющий слой модальных оверлеев (скрим).
pub fn scrim() -> Background {
    Background::Color(Color {
        a: 0.4,
        ..CHROME_BG
    })
}

/// Затемнение цвета: k ∈ [0; 1] (контур буквы-иконки).
pub fn shade(c: Color, k: f32) -> Color {
    Color {
        r: c.r * k,
        g: c.g * k,
        b: c.b * k,
        a: c.a,
    }
}

/// Плоский бордер 1 px.
pub fn border1(color: Color) -> Border {
    Border {
        color,
        width: 1.0,
        radius: 0.0.into(),
    }
}

pub fn flat_border() -> Border {
    border1(BORDER)
}
