//! Виртуализированный список файлов: 4 режима вида
//! (kStyles[4] = LVS_ICON/LVS_SMALLICON/LVS_LIST/LVS_REPORT, Panel.cpp:46;
//! выбор — IDM_VIEW_LARGE_ICONS..DETAILS, MyLoadMenu.cpp:861-875 →
//! SetListViewMode фокусной панели, Panel.cpp:871-880).
//!
//! Details (3): колонки/ширины/выравнивание — `model::columns`
//! (PanelItems.cpp:23-82). Сортировка — `model::sort` (PanelSort.cpp);
//! ▲/▼ в заголовке; клик по заголовку = SortItemsWithPropID
//! (PanelSort.cpp:220-245). Клавиатура: ↑/↓/PgUp/PgDn/Home/End (Shift —
//! расширение), Enter — открыть; Ctrl+стрелки — фокус без выделения.
//! Опции: Full row select, Show grid lines, Single click (App.cpp:80-91).
//! Виртуализация: собираются только видимые ячейки (100k — без задержек).

use std::time::{Duration, Instant};

use iced::advanced::Clipboard;
use iced::advanced::Shell;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::text;
use iced::advanced::text::Paragraph as _;
use iced::advanced::widget::{self, Tree, Widget};
use iced::font::Font;
use iced::keyboard;
use iced::keyboard::key::Named;
use iced::mouse;
use iced::{Color, Element, Event, Length, Point, Rectangle, Size};

use crate::theme::{self, ROW_H, TEXT_SIZE};
use crate::widgets::draw_letter;
use zfm_core::fs::{self, FsEntry};
use zfm_core::model::Prefs;
use zfm_core::model::Selection;
use zfm_core::model::SortState;
use zfm_core::model::{ColAlign, ColId, FS_COLUMNS};

/// Высота строки заголовков колонок (только режим Details).
const HEADER_H: f32 = 19.0;
/// Ширина полосы прокрутки.
const BAR_W: f32 = 12.0;
/// Минимальная ширина колонки Name.
const NAME_MIN_W: f32 = 60.0;

// ——— Геометрия режимов вида ———
/// LVS_ICON: ячейка 85×72, крупная иконка 32 (иконка + подпись под ней).
const LARGE_CW: f32 = 85.0;
const LARGE_CH: f32 = 72.0;
const ICON_SZ: f32 = 32.0;
/// LVS_SMALLICON / LVS_LIST: строка 19, ячейка 170 (иконка + подпись справа).
const ITEM_CW: f32 = 170.0;
const ITEM_CH: f32 = 19.0;
const SM_ICON_SZ: f32 = 16.0;
/// Минимальная ширина колонки при ресайзе (px).
const COL_MIN_W: f32 = 30.0;

// ——— Палитра иконок (системные образцы XP/Vista) ———

#[derive(Debug, Default)]
pub struct ListState {
    /// Вертикальная прокрутка (Details/Large/Small).
    scroll_y: f32,
    /// Горизонтальная прокрутка (List: колонки вправо, LVS_LIST).
    scroll_x: f32,
    /// Прошлый режим вида — сброс прокрутки при смене.
    last_mode: u8,
    /// Модификаторы клавиатуры (Ctrl/Shift).
    shift: bool,
    ctrl: bool,
    /// Двойной клик: время и элемент прошлого клика.
    last_click: Option<(Instant, usize)>,
    /// Протяжка ЛКМ: строка нажатия (None = протяжки нет).
    drag_row: Option<usize>,
    /// Последняя строка, по которой протяжка уже опубликовала диапазон.
    drag_sent: Option<usize>,
    /// Кандидат в двойной клик (активируем на отпускании, если не было
    /// движения — Win32 ListView: двойным считается клик БЕЗ протяжки).
    pending_double: bool,
    /// Точка нажатия ЛКМ (порог протяжки против ложного double).
    press_pt: (f32, f32),
    /// Ресайз колонки: (индекс FS_COLUMNS, x старта, стартовая ширина).
    resize: Option<(usize, f32, f32)>,
    /// Элемент под курсором (hot-track).
    hover_row: Option<usize>,
    /// Фокус клавиатуры (рамка; Win32 LVIS_FOCUSED).
    focused: usize,
}

pub struct DetailsList<'a, Message>
where
    Message: Clone + 'a,
{
    entries: &'a [FsEntry],
    selection: &'a Selection,
    sort: &'a SortState,
    prefs: &'a Prefs,
    /// CListMode.index (App.cpp:316): 0=Large, 1=Small, 2=List, 3=Details.
    view_mode: u8,
    /// Видимость колонок FS_COLUMNS (ShowColumnsContextMenu).
    visible: &'a [bool; 8],
    /// Ширины колонок (PanelState.col_w): 0 = штатная; Name 0 = гибкая.
    col_w: &'a [f32; 8],
    on_click: Box<dyn Fn(usize, bool, bool) -> Message + 'a>,
    on_activate: Box<dyn Fn(usize) -> Message + 'a>,
    on_header: Box<dyn Fn(ColId) -> Message + 'a>,
    /// ПКМ по заголовку: (x, y) в координатах окна → контекстное меню колонок.
    on_header_ctx: Box<dyn Fn(f32, f32) -> Message + 'a>,
    /// Ресайз колонки: индекс FS_COLUMNS + новая ширина px.
    on_width: Box<dyn Fn(usize, f32) -> Message + 'a>,
    /// ПКМ по списку (OnContextMenu, PanelMenu.cpp:1100-1145):
    /// индекс строки (usize::MAX — пустое место) + позиция в окне.
    on_context: Box<dyn Fn(usize, f32, f32) -> Message + 'a>,
    /// Inline-редактор F2 (EditLabel): индекс строки + текст.
    rename: Option<(usize, String)>,
}

/// Геометрия раскладки режима вида (в координатах «полотна» без прокрутки).
struct Metrics {
    /// Ячеек в ряду (Details = 1).
    cols: usize,
    /// Элементов в колонке режима List.
    items_per_col: usize,
    cell_w: f32,
    cell_h: f32,
    /// List: заполнение сверху вниз (колонками).
    col_major: bool,
    header_h: f32,
    body_w: f32,
    body_h: f32,
    total_w: f32,
    total_h: f32,
}

impl<'a, Message> DetailsList<'a, Message>
where
    Message: Clone + 'a,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        entries: &'a [FsEntry],
        selection: &'a Selection,
        sort: &'a SortState,
        prefs: &'a Prefs,
        view_mode: u8,
        visible: &'a [bool; 8],
        col_w: &'a [f32; 8],
        on_click: impl Fn(usize, bool, bool) -> Message + 'a,
        on_activate: impl Fn(usize) -> Message + 'a,
        on_header: impl Fn(ColId) -> Message + 'a,
        on_header_ctx: impl Fn(f32, f32) -> Message + 'a,
        on_width: impl Fn(usize, f32) -> Message + 'a,
        on_context: impl Fn(usize, f32, f32) -> Message + 'a,
        rename: Option<(usize, String)>,
    ) -> Self {
        Self {
            entries,
            selection,
            sort,
            prefs,
            view_mode,
            visible,
            col_w,
            on_click: Box::new(on_click),
            on_activate: Box::new(on_activate),
            on_header: Box::new(on_header),
            on_header_ctx: Box::new(on_header_ctx),
            on_width: Box::new(on_width),
            on_context: Box::new(on_context),
            rename,
        }
    }

    /// Раскладка по режиму вида. `inner_w/h` — внутренняя область списка
    /// (без 1px бордера).
    fn metrics(&self, inner_w: f32, inner_h: f32) -> Metrics {
        let n = self.entries.len();
        match self.view_mode {
            0 => {
                let cols = ((inner_w / LARGE_CW).floor() as usize).max(1);
                let rows = n.div_ceil(cols).max(1);
                Metrics {
                    cols,
                    items_per_col: rows,
                    cell_w: inner_w / cols as f32,
                    cell_h: LARGE_CH,
                    col_major: false,
                    header_h: 0.0,
                    body_w: inner_w,
                    body_h: inner_h,
                    total_w: inner_w,
                    total_h: rows as f32 * LARGE_CH,
                }
            }
            1 => {
                let cols = ((inner_w / ITEM_CW).floor() as usize).max(1);
                let rows = n.div_ceil(cols).max(1);
                Metrics {
                    cols,
                    items_per_col: rows,
                    cell_w: inner_w / cols as f32,
                    cell_h: ITEM_CH,
                    col_major: false,
                    header_h: 0.0,
                    body_w: inner_w,
                    body_h: inner_h,
                    total_w: inner_w,
                    total_h: rows as f32 * ITEM_CH,
                }
            }
            2 => {
                // LVS_LIST: столбцы сверху вниз; строк в колонке — сколько
                // влезает по высоте клиента (семантика Win32).
                let items_per_col = ((inner_h / ITEM_CH).floor() as usize).max(1);
                let cols = n.div_ceil(items_per_col).max(1);
                Metrics {
                    cols,
                    items_per_col,
                    cell_w: ITEM_CW,
                    cell_h: ITEM_CH,
                    col_major: true,
                    header_h: 0.0,
                    body_w: inner_w,
                    body_h: inner_h,
                    total_w: cols as f32 * ITEM_CW,
                    total_h: inner_h,
                }
            }
            _ => {
                // Details: полотно по ширине = сумма колонок (после ресайза
                // может быть шире окна → горизонтальная прокрутка, Win32
                // ListView показывает h-scrollbar в Details).
                let cols = self.column_layout(inner_w - BAR_W);
                let total_w = cols.last().map(|(_, x, w, _, _)| x + w).unwrap_or(inner_w);
                Metrics {
                    cols: 1,
                    items_per_col: n,
                    cell_w: inner_w,
                    cell_h: ROW_H,
                    col_major: false,
                    header_h: HEADER_H,
                    body_w: inner_w,
                    body_h: inner_h - HEADER_H,
                    total_w: total_w.max(inner_w),
                    total_h: n as f32 * ROW_H,
                }
            }
        }
    }

    /// Прямоугольник элемента в координатах полотна (без прокрутки).
    fn item_rect_at(&self, m: &Metrics, i: usize) -> Rectangle {
        let (r, c) = if m.col_major {
            (i % m.items_per_col, i / m.items_per_col)
        } else {
            (i / m.cols, i % m.cols)
        };
        Rectangle::new(
            Point::new(c as f32 * m.cell_w, m.header_h + r as f32 * m.cell_h),
            Size::new(m.cell_w, m.cell_h),
        )
    }

    /// X-координаты колонок Details: Name гибкая (заполняет остаток),
    /// остальные — фиксированные (GetColumnWidth: 160/100; Name растягивается
    /// как Explorer-style колонка имён).
    fn column_layout(&self, inner_width: f32) -> Vec<(ColId, f32, f32, ColAlign, &'static str)> {
        // col_w[i] > 0 — ширина после ресайза границы; Name без ресайза —
        // гибкая (заполняет остаток), остальные без ресайза — штатные.
        let width_of = |i: usize, c: &zfm_core::model::Column| -> f32 {
            if self.col_w[i] > 0.0 {
                self.col_w[i]
            } else {
                c.width
            }
        };
        let fixed: f32 = FS_COLUMNS
            .iter()
            .enumerate()
            .filter(|(i, c)| self.visible[*i] && c.id != ColId::Name)
            .map(|(i, c)| width_of(i, c))
            .sum();
        let name_idx = FS_COLUMNS
            .iter()
            .position(|c| c.id == ColId::Name)
            .unwrap_or(0);
        let name_w = if self.col_w[name_idx] > 0.0 {
            self.col_w[name_idx]
        } else {
            (inner_width - fixed).max(NAME_MIN_W)
        };
        let mut out = Vec::with_capacity(FS_COLUMNS.len());
        let mut x = 0.0;
        for (i, c) in FS_COLUMNS.iter().enumerate() {
            if !self.visible[i] {
                continue;
            }
            let w = if c.id == ColId::Name {
                name_w
            } else {
                width_of(i, c)
            };
            out.push((c.id, x, w, c.align, c.title));
            x += w;
        }
        out
    }

    /// Граница колонки в шапке (±4px): индекс FS_COLUMNS колонки СЛЕВА от
    /// границы (HDN_BEGINTRACK — перетаскивание dividers).
    fn divider_at(
        &self,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        cols: &[(ColId, f32, f32, ColAlign, &'static str)],
        scroll_x: f32,
    ) -> Option<usize> {
        let pos = cursor.position()?;
        if pos.y < bounds.y + 1.0 || pos.y > bounds.y + 1.0 + HEADER_H {
            return None;
        }
        let x = pos.x - (bounds.x + 1.0) + scroll_x;
        for (id, col_x, w, _, _) in cols {
            let idx = FS_COLUMNS.iter().position(|c| c.id == *id)?;
            if (x - (col_x + w)).abs() <= 4.0 {
                return Some(idx);
            }
        }
        None
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for DetailsList<'a, Message>
where
    Message: Clone + 'a,
    Renderer: text::Renderer,
    Renderer::Font: From<Font>,
{
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<ListState>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(ListState::default())
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: Length::Fill,
            height: Length::Fill,
        }
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<ListState>();
        let bounds = layout.bounds();
        let font = renderer.default_font();

        // Фон списка + 1 px бордер.
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: theme::flat_border(),
                ..renderer::Quad::default()
            },
            theme::CONTENT_BG,
        );
        let inner = Rectangle::new(
            Point::new(bounds.x + 1.0, bounds.y + 1.0),
            Size::new(bounds.width - 2.0, bounds.height - 2.0),
        );

        // Режимы иконок: своя раскладка (без заголовка колонок).
        if self.view_mode != 3 {
            self.draw_icons(renderer, state, inner, font);
            return;
        }

        let cols = self.column_layout(inner.width - BAR_W);
        let body_y = inner.y + HEADER_H;
        let body_h = inner.height - HEADER_H;
        let body_w = cols.last().map(|(_, x, w, _, _)| x + w).unwrap_or(0.0);
        let m = self.metrics(inner.width, inner.height);
        // Горизонтальная прокрутка Details: смещение полотна колонок.
        let x_off = -state.scroll_x;

        renderer.with_layer(inner, |renderer| {
            // ——— Заголовки колонок ———
            let header = Rectangle::new(
                Point::new(inner.x, inner.y),
                Size::new(inner.width, HEADER_H),
            );
            renderer.fill_quad(
                renderer::Quad {
                    bounds: header,
                    border: theme::border1(theme::BORDER_LIGHT),
                    ..renderer::Quad::default()
                },
                theme::CHROME_BG,
            );
            for (id, x, w, align, title) in &cols {
                // Culling: колонка целиком за правым/левым краем окна списка.
                if x + x_off >= inner.width - BAR_W || x + x_off + *w <= 0.0 {
                    continue;
                }
                let cell = Rectangle::new(
                    Point::new(inner.x + x + x_off, inner.y),
                    Size::new(*w, HEADER_H),
                );
                let sorted = self.sort.prop == id.sort_prop();
                // Якорь fill_text = точка привязки по align (iced 0.14):
                // Left — левый край текста, Right — правый край.
                let (text_x, text_w, align_x) = match align {
                    ColAlign::Left => (cell.x + 4.0, w - 8.0, text::Alignment::Left),
                    ColAlign::Right => (cell.x + w - 4.0, w - 8.0, text::Alignment::Right),
                };
                renderer.fill_text(
                    text::Text {
                        content: (*title).into(),
                        bounds: Size::new(text_w, HEADER_H),
                        size: TEXT_SIZE.into(),
                        line_height: text::LineHeight::Absolute(HEADER_H.into()),
                        font,
                        align_x,
                        align_y: iced::alignment::Vertical::Center,
                        shaping: text::Shaping::Advanced,
                        wrapping: text::Wrapping::None,
                    },
                    Point::new(text_x, cell.y + HEADER_H / 2.0),
                    theme::TEXT,
                    cell,
                );
                if sorted {
                    // Стрелка сортировки (▲/▼) — тремя quad-полосками (без шрифта).
                    draw_sort_arrow(renderer, cell, self.sort.ascending);
                }
                // Вертикальная граница колонки.
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle::new(
                            Point::new(cell.x + cell.width - 1.0, cell.y),
                            Size::new(1.0, HEADER_H),
                        ),
                        ..renderer::Quad::default()
                    },
                    theme::BORDER_LIGHT,
                );
            }

            // ——— Видимые строки (виртуализация) ———
            let scroll = state.scroll_y;
            let first = ((scroll / ROW_H).floor() as usize).saturating_sub(1);
            let visible = (body_h / ROW_H).ceil() as usize + 2;
            let last = (first + visible).min(self.entries.len());
            let full_row = self.prefs.full_row_select;
            let grid = self.prefs.show_grid_lines;

            // Строки + сетка клиплятся к body: при прокрутке не перекрывают
            // шапку колонок (баг image-6).
            let body = Rectangle::new(Point::new(inner.x, body_y), Size::new(inner.width, body_h));
            renderer.with_layer(body, |renderer| {
                for i in first..last {
                    let y = body_y + ROW_H * i as f32 - scroll;
                    let row =
                        Rectangle::new(Point::new(inner.x + x_off, y), Size::new(body_w, ROW_H));
                    let selected = self.selection.contains(i);
                    let hovered = state.hover_row == Some(i);
                    let behind = if selected {
                        theme::HIGHLIGHT
                    } else if hovered {
                        theme::CHROME_BG
                    } else {
                        theme::CONTENT_BG
                    };
                    if selected || hovered {
                        // Без LVS_EX_FULLROWSELECT подсвечивается только колонка Name.
                        let area = if full_row {
                            row
                        } else {
                            Rectangle::new(Point::new(row.x, row.y), Size::new(cols[0].2, ROW_H))
                        };
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: area,
                                ..renderer::Quad::default()
                            },
                            behind,
                        );
                    }
                    // Рамка фокуса (LVIS_FOCUSED) вокруг ячейки Name.
                    if state.focused == i {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle::new(
                                    Point::new(row.x + 1.0, row.y + 1.0),
                                    Size::new(cols[0].2 - 2.0, ROW_H - 2.0),
                                ),
                                border: theme::border1(theme::BORDER),
                                ..renderer::Quad::default()
                            },
                            behind,
                        );
                    }
                    let entry = &self.entries[i];
                    for (id, x, w, align, _) in &cols {
                        if x + x_off >= inner.width - BAR_W || x + x_off + *w <= 0.0 {
                            continue; // колонка целиком за краем окна списка
                        }
                        let text_s = cell_text(entry, *id);
                        // В колонке Name — буква-иконка записи, текст со сдвигом.
                        let icon_off = if *id == ColId::Name { 16.0 } else { 0.0 };
                        let text_s =
                            ellipsize(renderer, &text_s, font, TEXT_SIZE, w - 8.0 - icon_off);
                        let (text_x, text_w, align_x) = match align {
                            ColAlign::Left => (
                                inner.x + x + x_off + 4.0 + icon_off,
                                w - 8.0 - icon_off,
                                text::Alignment::Left,
                            ),
                            ColAlign::Right => (
                                inner.x + x + x_off + w - 4.0,
                                w - 8.0,
                                text::Alignment::Right,
                            ),
                        };
                        let cell = Rectangle::new(
                            Point::new(inner.x + *x + x_off, y),
                            Size::new(*w, ROW_H),
                        );
                        if *id == ColId::Name {
                            let (glyph, fill) =
                                item_glyph(entry.is_dir, fs::is_archive(&entry.name));
                            draw_letter(
                                renderer,
                                glyph,
                                12.0,
                                Point::new(inner.x + x + x_off + 11.0, y + ROW_H / 2.0),
                                fill,
                                cell,
                            );
                        }
                        renderer.fill_text(
                            text::Text {
                                content: text_s,
                                bounds: Size::new(text_w, ROW_H),
                                size: TEXT_SIZE.into(),
                                line_height: text::LineHeight::Absolute(ROW_H.into()),
                                font,
                                align_x,
                                align_y: iced::alignment::Vertical::Center,
                                shaping: text::Shaping::Advanced,
                                wrapping: text::Wrapping::None,
                            },
                            Point::new(text_x, y + ROW_H / 2.0),
                            theme::TEXT,
                            cell,
                        );
                    }
                    // Inline-редактор F2 (EditLabel) поверх ячейки Name.
                    if let Some((ri, txt)) = &self.rename
                        && *ri == i
                    {
                        let box_x = inner.x + cols[0].1;
                        let box_w = cols[0].2.min(body_w - cols[0].1);
                        let rect = Rectangle::new(Point::new(box_x, y), Size::new(box_w, ROW_H));
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: rect,
                                border: theme::border1(theme::BORDER),
                                ..renderer::Quad::default()
                            },
                            theme::CONTENT_BG,
                        );
                        let shown =
                            ellipsize(renderer, &format!("{txt}_"), font, TEXT_SIZE, box_w - 8.0);
                        renderer.fill_text(
                            text::Text {
                                content: shown,
                                bounds: Size::new(box_w - 8.0, ROW_H),
                                size: TEXT_SIZE.into(),
                                line_height: text::LineHeight::Absolute(ROW_H.into()),
                                font,
                                align_x: text::Alignment::Left,
                                align_y: iced::alignment::Vertical::Center,
                                shaping: text::Shaping::Advanced,
                                wrapping: text::Wrapping::None,
                            },
                            Point::new(box_x + 4.0, y + ROW_H / 2.0),
                            theme::TEXT,
                            rect,
                        );
                    }
                    if grid {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle::new(
                                    Point::new(inner.x, y + ROW_H - 1.0),
                                    Size::new(body_w, 1.0),
                                ),
                                ..renderer::Quad::default()
                            },
                            theme::BORDER_LIGHT,
                        );
                    }
                }
                if grid {
                    // Вертикальные линии сетки (LVS_EX_GRIDLINES).
                    for (_, x, w, _, _) in &cols {
                        let gx = inner.x + x + x_off + w - 1.0;
                        if gx < inner.x || gx > inner.x + inner.width - BAR_W {
                            continue; // граница за краем окна
                        }
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle::new(
                                    Point::new(gx, body_y),
                                    Size::new(1.0, body_h),
                                ),
                                ..renderer::Quad::default()
                            },
                            theme::BORDER_LIGHT,
                        );
                    }
                }
            }); // конец body-слоя: строки не перекрывают шапку

            // ——— Полосы прокрутки: Details переполняется по обоим осям
            // (после ресайза колонок — по ширине; Win32 показывает обе) ———
            let hw = if m.total_w > m.body_w { BAR_W } else { 0.0 };
            if hw > 0.0 {
                draw_h_scrollbar(
                    renderer,
                    Rectangle::new(
                        Point::new(inner.x, inner.y + inner.height - BAR_W),
                        Size::new(inner.width - BAR_W, BAR_W),
                    ),
                    state.scroll_x,
                    m.total_w,
                );
            }
            if m.total_h > body_h {
                draw_v_scrollbar(
                    renderer,
                    Rectangle::new(
                        Point::new(inner.x + inner.width - BAR_W, body_y),
                        Size::new(BAR_W, body_h - hw),
                    ),
                    scroll,
                    m.total_h,
                );
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<ListState>();
        if state.last_mode != self.view_mode {
            // Смена режима вида — прокрутка/ховер сбрасываются.
            state.scroll_y = 0.0;
            state.scroll_x = 0.0;
            state.last_mode = self.view_mode;
            state.hover_row = None;
        }
        let bounds = layout.bounds();
        let m = self.metrics(bounds.width - 2.0, bounds.height - 2.0);
        // Прокрутка не уезжает за полотно (колонки могли сузиться при
        // ресайзе — scroll_x держим в допустимом диапазоне).
        state.scroll_x = state.scroll_x.min((m.total_w - m.body_w).max(0.0));
        state.scroll_y = state.scroll_y.min((m.total_h - m.body_h).max(0.0));
        let n = self.entries.len();
        let page = if m.col_major {
            m.items_per_col
        } else {
            ((m.body_h / m.cell_h).floor() as usize).max(1) * m.cols.max(1)
        };
        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if !cursor.is_over(bounds) {
                    return;
                }
                let d = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => y * m.cell_h * 3.0,
                    mouse::ScrollDelta::Pixels { y, .. } => *y,
                };
                if self.view_mode == 2 {
                    // LVS_LIST: вертикального переполнения нет — колесо листает
                    // колонки вбок (семантика Win32).
                    state.scroll_x =
                        (state.scroll_x - d).clamp(0.0, (m.total_w - m.body_w).max(0.0));
                } else if self.view_mode == 3 && state.shift {
                    // Details: Shift+колесо — горизонтально (Win32).
                    state.scroll_x =
                        (state.scroll_x - d).clamp(0.0, (m.total_w - m.body_w).max(0.0));
                } else {
                    state.scroll_y =
                        (state.scroll_y - d).clamp(0.0, (m.total_h - m.body_h).max(0.0));
                }
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                // Ресайз границы колонки (HDN_TRACK): ширина колонки слева.
                if let Some((idx, x0, w0)) = state.resize {
                    if let Some(p) = cursor.position() {
                        let nw = (w0 + (p.x - x0)).max(COL_MIN_W);
                        shell.publish((self.on_width)(idx, nw));
                        shell.request_redraw();
                    }
                    return;
                }
                let item = self.item_at(bounds, cursor, state, &m);
                let prev = state.hover_row;
                if item != prev {
                    state.hover_row = item;
                    shell.request_redraw();
                }
                if state.drag_row.is_some() {
                    // Смещение свыше порога снимает кандидата в двойной
                    // клик (Win32: двойным считается клик БЕЗ протяжки).
                    if state.pending_double
                        && let Some(p) = cursor.position()
                        && ((p.x - state.press_pt.0).abs() > 3.0
                            || (p.y - state.press_pt.1).abs() > 3.0)
                    {
                        state.pending_double = false;
                    }
                    // Протяжка: диапазон от якоря нажатия (select_range по
                    // anchor); drag_sent отсекает повторы строк.
                    if let Some(index) = item
                        && state.drag_sent != Some(index)
                    {
                        state.drag_sent = Some(index);
                        shell.publish((self.on_click)(index, false, true));
                        shell.request_redraw();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if !cursor.is_over(bounds) {
                    return;
                }
                // NM_RCLICK по заголовку → ShowColumnsContextMenu
                // (Panel.cpp:721, PanelItems.cpp:1396-1440).
                if self.view_mode == 3
                    && let Some(pos) = cursor.position()
                    && self.header_at(bounds, cursor, state.scroll_x).is_some()
                {
                    shell.publish((self.on_header_ctx)(pos.x, pos.y));
                    shell.capture_event();
                    return;
                }
                // ПКМ по списку → OnContextMenu (PanelMenu.cpp:1100):
                // popup с CreateFileMenu (programMenu=false).
                if let Some(pos) = cursor.position() {
                    let index = self
                        .item_at(bounds, cursor, state, &m)
                        .unwrap_or(usize::MAX);
                    shell.publish((self.on_context)(index, pos.x, pos.y));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if !cursor.is_over(bounds) {
                    return;
                }
                // Граница колонки в шапке → ресайз (HDN_BEGINTRACK).
                if self.view_mode == 3 {
                    let cols = self.column_layout(bounds.width - 2.0 - BAR_W);
                    if let Some(idx) = self.divider_at(bounds, cursor, &cols, state.scroll_x)
                        && let Some(p) = cursor.position()
                    {
                        let w0 = cols
                            .iter()
                            .find(|(id, ..)| *id == FS_COLUMNS[idx].id)
                            .map(|(_, _, w, ..)| *w)
                            .unwrap_or(100.0);
                        state.resize = Some((idx, p.x, w0));
                        shell.capture_event();
                        return;
                    }
                }
                // Клик по заголовку колонки → сортировка (OnColumnClick);
                // заголовок есть только в режиме Details.
                if self.view_mode == 3
                    && let Some(col) = self.header_at(bounds, cursor, state.scroll_x)
                {
                    shell.publish((self.on_header)(col));
                    shell.capture_event();
                    return;
                }
                let Some(index) = self.item_at(bounds, cursor, state, &m) else {
                    state.drag_row = None;
                    state.pending_double = false;
                    shell.publish((self.on_click)(usize::MAX, state.ctrl, state.shift));
                    shell.capture_event();
                    return;
                };
                state.focused = index;
                let now = Instant::now();
                let double = matches!(
                    state.last_click,
                    Some((t, i)) if i == index && now.duration_since(t) < Duration::from_millis(500)
                );
                state.last_click = Some((now, index));
                // Win32 ListView: протяжка работает и со «второго» клика —
                // double активируем на отпускании, только если мышь не
                // двигалась; иначе это drag (клик + протяжка с файла).
                state.drag_row = Some(index);
                state.drag_sent = Some(index);
                state.pending_double = double;
                if let Some(p) = cursor.position() {
                    state.press_pt = (p.x, p.y);
                }
                shell.publish((self.on_click)(index, state.ctrl, state.shift));
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let start = state.drag_row.take();
                let dbl = std::mem::take(&mut state.pending_double);
                state.drag_sent = None;
                state.resize = None;
                if let Some(start) = start
                    && let Some(end) = self.item_at(bounds, cursor, state, &m)
                    && end == start
                {
                    if dbl {
                        // Двойной клик без протяжки → активация (открыть).
                        shell.publish((self.on_activate)(end));
                    } else if self.prefs.single_click {
                        // LVS_EX_ONECLICKACTIVATE: активация по отпусканию
                        // (протяжки не было — курсор вернулся на строку).
                        shell.publish((self.on_activate)(end));
                    }
                }
                shell.request_redraw();
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                state.shift = m.shift();
                state.ctrl = m.command() || m.control();
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                if n == 0 {
                    return;
                }
                let Some(named) = named_key(key) else { return };
                let shift = modifiers.shift();
                state.shift = shift;
                state.ctrl = modifiers.command() || modifiers.control();
                // Направления: в сетках стрелки ходят по раскладке (Win32):
                // List — колонками (↑↓ = ±1, ←→ = ±строк_в_колонке),
                // Large/Small — рядами (↑↓ = ±колонок, ←→ = ±1).
                let vert = if m.col_major { 1 } else { m.cols.max(1) };
                let horiz = if m.col_major {
                    m.items_per_col.max(1)
                } else {
                    1
                };
                let (move_to, publish) = match named {
                    Named::ArrowUp => (state.focused.saturating_sub(vert), true),
                    Named::ArrowDown => ((state.focused + vert).min(n - 1), true),
                    Named::ArrowLeft if self.view_mode != 3 => {
                        (state.focused.saturating_sub(horiz), true)
                    }
                    Named::ArrowRight if self.view_mode != 3 => {
                        ((state.focused + horiz).min(n - 1), true)
                    }
                    Named::PageUp => (state.focused.saturating_sub(page), true),
                    Named::PageDown => ((state.focused + page).min(n - 1), true),
                    Named::Home => (0, true),
                    Named::End => (n - 1, true),
                    Named::Enter => {
                        shell.publish((self.on_activate)(state.focused));
                        shell.capture_event();
                        shell.request_redraw();
                        return;
                    }
                    _ => return,
                };
                state.focused = move_to;
                // Ctrl+стрелки — только фокус (LVIS_FOCUSED без LVIS_SELECTED).
                if publish && !state.ctrl {
                    shell.publish((self.on_click)(move_to, false, shift));
                }
                // EnsureVisible по оси с переполнением.
                let rect = self.item_rect_at(&m, move_to);
                if self.view_mode == 2 {
                    let x0 = rect.x;
                    if x0 < state.scroll_x {
                        state.scroll_x = x0;
                    } else if x0 + m.cell_w > state.scroll_x + m.body_w {
                        state.scroll_x = x0 + m.cell_w - m.body_w;
                    }
                } else {
                    let y0 = rect.y - m.header_h;
                    if y0 < state.scroll_y {
                        state.scroll_y = y0;
                    } else if y0 + m.cell_h > state.scroll_y + m.body_h {
                        state.scroll_y = y0 + m.cell_h - m.body_h;
                    }
                }
                shell.capture_event();
                shell.request_redraw();
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<ListState>();
        if state.resize.is_some() {
            return mouse::Interaction::ResizingColumn;
        }
        if self.view_mode == 3 {
            let bounds = layout.bounds();
            let cols = self.column_layout(bounds.width - 2.0 - BAR_W);
            if self
                .divider_at(bounds, cursor, &cols, state.scroll_x)
                .is_some()
            {
                return mouse::Interaction::ResizingColumn;
            }
        }
        mouse::Interaction::None
    }
}

impl<'a, Message> DetailsList<'a, Message>
where
    Message: Clone + 'a,
{
    /// Отрисовка режимов Large/Small/List (иконки + подписи; без заголовка).
    fn draw_icons<Renderer>(
        &self,
        renderer: &mut Renderer,
        state: &ListState,
        inner: Rectangle,
        font: <Renderer as text::Renderer>::Font,
    ) where
        Renderer: text::Renderer,
        Renderer::Font: From<Font>,
    {
        let m = self.metrics(inner.width, inner.height);
        let large = self.view_mode == 0;
        renderer.with_layer(inner, |renderer| {
            let first_row = if m.col_major {
                0
            } else {
                ((state.scroll_y / m.cell_h).floor() as usize).saturating_sub(1)
            };
            let rows_vis = if m.col_major {
                m.items_per_col
            } else {
                ((m.body_h / m.cell_h).ceil() as usize + 2).min(m.items_per_col)
            };
            let first_col = if m.col_major {
                (state.scroll_x / m.cell_w).floor() as usize
            } else {
                0
            };
            let cols_vis = if m.col_major {
                ((m.body_w / m.cell_w).ceil() as usize + 1).min(m.cols)
            } else {
                m.cols
            };

            for r in first_row..rows_vis {
                for c in first_col..cols_vis {
                    let i = if m.col_major {
                        c * m.items_per_col + r
                    } else {
                        r * m.cols + c
                    };
                    if i >= self.entries.len() {
                        break;
                    }
                    let x = inner.x + c as f32 * m.cell_w - state.scroll_x;
                    let y = inner.y + m.header_h + r as f32 * m.cell_h - state.scroll_y;
                    let cell = Rectangle::new(Point::new(x, y), Size::new(m.cell_w, m.cell_h));
                    let selected = self.selection.contains(i);
                    let hovered = state.hover_row == Some(i);
                    let behind = if selected {
                        theme::HIGHLIGHT
                    } else if hovered {
                        theme::CHROME_BG
                    } else {
                        theme::CONTENT_BG
                    };
                    if selected || hovered {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: cell,
                                ..renderer::Quad::default()
                            },
                            behind,
                        );
                    }
                    if state.focused == i {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle::new(
                                    Point::new(cell.x + 1.0, cell.y + 1.0),
                                    Size::new(cell.width - 2.0, cell.height - 2.0),
                                ),
                                border: theme::border1(theme::BORDER),
                                ..renderer::Quad::default()
                            },
                            behind,
                        );
                    }
                    let entry = &self.entries[i];
                    if large {
                        // Иконка по центру ячейки, подпись под ней.
                        let ix = x + (m.cell_w - ICON_SZ) / 2.0;
                        let iy = y + 8.0;
                        draw_item_icon(
                            renderer,
                            Point::new(ix, iy),
                            ICON_SZ,
                            entry.is_dir,
                            fs::is_archive(&entry.name),
                        );
                        let label =
                            ellipsize(renderer, &entry.name, font, TEXT_SIZE, m.cell_w - 6.0);
                        renderer.fill_text(
                            text::Text {
                                content: label,
                                bounds: Size::new(m.cell_w - 6.0, ITEM_CH),
                                size: TEXT_SIZE.into(),
                                line_height: text::LineHeight::Absolute(ITEM_CH.into()),
                                font,
                                align_x: text::Alignment::Center,
                                align_y: iced::alignment::Vertical::Top,
                                shaping: text::Shaping::Advanced,
                                wrapping: text::Wrapping::None,
                            },
                            Point::new(x + 3.0, y + ICON_SZ + 12.0),
                            theme::TEXT,
                            cell,
                        );
                    } else {
                        // Мелкая иконка слева + подпись справа.
                        let ix = x + 3.0;
                        let iy = y + (m.cell_h - SM_ICON_SZ) / 2.0;
                        draw_item_icon(
                            renderer,
                            Point::new(ix, iy),
                            SM_ICON_SZ,
                            entry.is_dir,
                            fs::is_archive(&entry.name),
                        );
                        let text_x = ix + SM_ICON_SZ + 4.0;
                        let text_w = (m.cell_w - SM_ICON_SZ - 10.0).max(10.0);
                        let label = ellipsize(renderer, &entry.name, font, TEXT_SIZE, text_w);
                        renderer.fill_text(
                            text::Text {
                                content: label,
                                bounds: Size::new(text_w, m.cell_h),
                                size: TEXT_SIZE.into(),
                                line_height: text::LineHeight::Absolute(m.cell_h.into()),
                                font,
                                align_x: text::Alignment::Left,
                                align_y: iced::alignment::Vertical::Center,
                                shaping: text::Shaping::Advanced,
                                wrapping: text::Wrapping::None,
                            },
                            Point::new(text_x, y + m.cell_h / 2.0),
                            theme::TEXT,
                            cell,
                        );
                    }
                }
            }

            // ——— Полоса прокрутки ———
            if m.col_major {
                if m.total_w > m.body_w {
                    draw_h_scrollbar(
                        renderer,
                        Rectangle::new(
                            Point::new(inner.x, inner.y + inner.height - BAR_W),
                            Size::new(m.body_w, BAR_W),
                        ),
                        state.scroll_x,
                        m.total_w,
                    );
                }
            } else if m.total_h > m.body_h {
                draw_v_scrollbar(
                    renderer,
                    Rectangle::new(
                        Point::new(inner.x + inner.width - BAR_W, inner.y),
                        Size::new(BAR_W, m.body_h),
                    ),
                    state.scroll_y,
                    m.total_h,
                );
            }
        });
    }

    /// Индекс элемента под курсором (с учётом прокрутки режима).
    fn item_at(
        &self,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        state: &ListState,
        m: &Metrics,
    ) -> Option<usize> {
        let pos = cursor.position()?;
        if !cursor.is_over(bounds) {
            return None;
        }
        let rel_x = pos.x - (bounds.x + 1.0) + state.scroll_x;
        let rel_y = pos.y - (bounds.y + 1.0) + state.scroll_y - m.header_h;
        if rel_y < 0.0 {
            return None;
        }
        let (r, c) = if m.col_major {
            ((rel_y / m.cell_h) as usize, (rel_x / m.cell_w) as usize)
        } else {
            // Кламп колонки: в Details колонка одна (строка — вся ширина
            // полотна), горизонтальная прокрутка не должна сдвигать hit-test.
            (
                (rel_y / m.cell_h) as usize,
                ((rel_x / m.cell_w).floor() as usize).min(m.cols - 1),
            )
        };
        let index = if m.col_major {
            c * m.items_per_col + r
        } else {
            r * m.cols + c
        };
        (index < self.entries.len()).then_some(index)
    }

    /// Колонка под курсором в строке заголовков (только Details).
    fn header_at(&self, bounds: Rectangle, cursor: mouse::Cursor, scroll_x: f32) -> Option<ColId> {
        let pos = cursor.position()?;
        if pos.y < bounds.y + 1.0 || pos.y >= bounds.y + 1.0 + HEADER_H {
            return None;
        }
        let cols = self.column_layout(bounds.width - 2.0 - BAR_W);
        let x = pos.x - (bounds.x + 1.0) + scroll_x;
        cols.iter()
            .find(|(_, cx, cw, _, _)| x >= *cx && x < cx + cw)
            .map(|(id, _, _, _, _)| *id)
    }
}

// ─────────────────────────── Иконки ───────────────────────────

/// Буква-иконка записи: F — папка, A — архив, D — обычный файл
/// (заглавные буквы вместо битмапов; цвета — иконок эталона).
fn item_glyph(is_dir: bool, is_archive: bool) -> (&'static str, Color) {
    if is_dir {
        ("F", theme::ICON_FOLDER)
    } else if is_archive {
        ("A", theme::ICON_ARCHIVE)
    } else {
        ("D", theme::ICON_FILE)
    }
}

/// Иконка элемента — буква с контуром (letter_icon::draw_letter).
fn draw_item_icon<Renderer>(
    renderer: &mut Renderer,
    at: Point,
    sz: f32,
    is_dir: bool,
    is_archive: bool,
) where
    Renderer: text::Renderer,
    Renderer::Font: From<Font>,
{
    let (glyph, fill) = item_glyph(is_dir, is_archive);
    draw_letter(
        renderer,
        glyph,
        sz * 0.66,
        Point::new(at.x + sz / 2.0, at.y + sz / 2.0),
        fill,
        Rectangle::new(at, Size::new(sz, sz)),
    );
}

/// Вертикальная полоса прокрутки (track + thumb).
fn draw_v_scrollbar<Renderer: renderer::Renderer>(
    renderer: &mut Renderer,
    track: Rectangle,
    scroll: f32,
    total: f32,
) {
    renderer.fill_quad(
        renderer::Quad {
            bounds: track,
            border: theme::border1(theme::BORDER_LIGHT),
            ..renderer::Quad::default()
        },
        theme::CHROME_BG,
    );
    let thumb_h = (track.height / total * track.height).max(20.0);
    let max_scroll = total - track.height;
    let thumb_y = track.y
        + if max_scroll > 0.0 {
            scroll / max_scroll * (track.height - thumb_h)
        } else {
            0.0
        };
    renderer.fill_quad(
        renderer::Quad {
            bounds: Rectangle::new(
                Point::new(track.x + 2.0, thumb_y),
                Size::new(BAR_W - 4.0, thumb_h),
            ),
            ..renderer::Quad::default()
        },
        theme::BORDER,
    );
}

/// Горизонтальная полоса прокрутки (режим List).
fn draw_h_scrollbar<Renderer: renderer::Renderer>(
    renderer: &mut Renderer,
    track: Rectangle,
    scroll: f32,
    total: f32,
) {
    renderer.fill_quad(
        renderer::Quad {
            bounds: track,
            border: theme::border1(theme::BORDER_LIGHT),
            ..renderer::Quad::default()
        },
        theme::CHROME_BG,
    );
    let thumb_w = (track.width / total * track.width).max(20.0);
    let max_scroll = total - track.width;
    let thumb_x = track.x
        + if max_scroll > 0.0 {
            scroll / max_scroll * (track.width - thumb_w)
        } else {
            0.0
        };
    renderer.fill_quad(
        renderer::Quad {
            bounds: Rectangle::new(
                Point::new(thumb_x, track.y + 2.0),
                Size::new(thumb_w, BAR_W - 4.0),
            ),
            ..renderer::Quad::default()
        },
        theme::BORDER,
    );
}

// ─────────────────────────── Хелперы ───────────────────────────

/// Текст ячейки. Пустые значения — как в оригинале: kpidSize для папок
/// заполняется только при FolderStat (FSFolder.cpp:557), Folders/Files —
/// только при FolderStat (:627-628), Prefix — только в flat-режиме
/// (:623-625). Эллипсис «...» по ширине ячейки (Windows LVS_EX_END
/// ellipsis). Измеряет текст через Paragraph (точно); быстрая оценка
/// пропускает заведомо влезающие строки без измерения.
fn ellipsize<Renderer: text::Renderer>(
    _renderer: &Renderer,
    s: &str,
    font: <Renderer as text::Renderer>::Font,
    size: f32,
    max_w: f32,
) -> String {
    const ELL: &str = "...";
    if s.is_empty() || s.len() as f32 * size * 0.55 < max_w {
        return s.to_string();
    }
    let measure = |t: &str| -> f32 {
        let p = <Renderer as text::Renderer>::Paragraph::with_text(text::Text {
            content: t,
            bounds: Size::INFINITE,
            size: size.into(),
            line_height: text::LineHeight::Absolute(size.into()),
            font,
            align_x: text::Alignment::Left,
            align_y: iced::alignment::Vertical::Top,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::None,
        });
        p.min_bounds().width
    };
    if measure(s) <= max_w {
        return s.to_string();
    }
    let n = s.chars().count();
    let mut lo = 0usize;
    let mut hi = n;
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let mut t: String = s.chars().take(mid).collect();
        t.push_str(ELL);
        if measure(&t) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = s.chars().take(lo).collect();
    out.push_str(ELL);
    out
}

fn cell_text(entry: &FsEntry, id: ColId) -> String {
    match id {
        ColId::Name => entry.name.clone(),
        ColId::Size => entry.size_text(),
        ColId::Modified => entry.modified_text(),
        ColId::Created => entry.created_text(),
        ColId::Comment => entry.comment.clone(),
        ColId::Folders | ColId::Files | ColId::PathPrefix => String::new(),
    }
}

fn named_key(key: &keyboard::Key) -> Option<Named> {
    if let keyboard::Key::Named(n) = key {
        Some(*n)
    } else {
        None
    }
}

/// ▲/▼ из трёх quad-полос (не зависит от шрифта).
fn draw_sort_arrow<Renderer: renderer::Renderer>(
    renderer: &mut Renderer,
    cell: Rectangle,
    ascending: bool,
) {
    let cx = cell.x + cell.width - 10.0;
    let cy = cell.y + HEADER_H / 2.0;
    for i in 0..3 {
        let w = 7.0 - 2.0 * i as f32;
        let y = if ascending {
            cy - 4.0 + i as f32 * 2.0
        } else {
            cy + 4.0 - i as f32 * 2.0
        };
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle::new(Point::new(cx - w / 2.0, y), Size::new(w, 1.6)),
                ..renderer::Quad::default()
            },
            theme::TEXT,
        );
    }
}

/// Вспомогательный конструктор элемента (для type-erasure в app view).
#[allow(clippy::too_many_arguments)]
pub fn details_list<'a, Message>(
    entries: &'a [FsEntry],
    selection: &'a Selection,
    sort: &'a SortState,
    prefs: &'a Prefs,
    view_mode: u8,
    visible: &'a [bool; 8],
    col_w: &'a [f32; 8],
    on_click: impl Fn(usize, bool, bool) -> Message + 'a,
    on_activate: impl Fn(usize) -> Message + 'a,
    on_header: impl Fn(ColId) -> Message + 'a,
    on_header_ctx: impl Fn(f32, f32) -> Message + 'a,
    on_width: impl Fn(usize, f32) -> Message + 'a,
    on_context: impl Fn(usize, f32, f32) -> Message + 'a,
    rename: Option<(usize, String)>,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    Element::new(DetailsList::new(
        entries,
        selection,
        sort,
        prefs,
        view_mode,
        visible,
        col_w,
        on_click,
        on_activate,
        on_header,
        on_header_ctx,
        on_width,
        on_context,
        rename,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zfm_core::model::{Prefs, Selection, SortState};

    fn make<'a>(entries: &'a [FsEntry], col_w: &'a [f32; 8]) -> DetailsList<'a, ()> {
        // Заглушки-константы статичны → живут 'static → под 'a.
        static SEL: std::sync::OnceLock<Selection> = std::sync::OnceLock::new();
        static SORT: std::sync::OnceLock<SortState> = std::sync::OnceLock::new();
        static PREFS: std::sync::OnceLock<Prefs> = std::sync::OnceLock::new();
        let sel = SEL.get_or_init(Selection::default);
        let sort = SORT.get_or_init(SortState::default);
        let prefs = PREFS.get_or_init(Prefs::default);
        static VISIBLE: [bool; 8] = [true; 8];
        DetailsList::new(
            entries,
            sel,
            sort,
            prefs,
            3,
            &VISIBLE,
            col_w,
            |_, _, _| (),
            |_| (),
            |_| (),
            |_, _| (),
            |_, _| (),
            |_, _, _| (),
            None,
        )
    }

    #[test]
    fn details_total_widens_with_resized_columns() {
        // Ресайз колонок вправо → полотно шире окна (h-прокрутка), а не клип.
        let entries: Vec<FsEntry> = Vec::new();
        let base = [0.0; 8];
        let m = make(&entries, &base).metrics(300.0, 200.0);
        let wide = [0.0, 500.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let mw = make(&entries, &wide).metrics(300.0, 200.0);
        assert!(
            mw.total_w > m.total_w + 300.0,
            "широкая колонка не расширила полотно: {} vs {}",
            mw.total_w,
            m.total_w
        );
        assert!(
            mw.total_w > mw.body_w,
            "переполнение не видно полосе прокрутки"
        );
    }

    #[test]
    fn column_layout_uses_resized_width_and_keeps_name_flexible() {
        let entries: Vec<FsEntry> = Vec::new();
        let get = |cols: &[(ColId, f32, f32, ColAlign, &'static str)], id: ColId| {
            cols.iter().find(|(i, ..)| *i == id).unwrap().2
        };
        // Широкое полотно: Name вне минимума и реально гибкий.
        let cols0 = make(&entries, &[0.0; 8]).column_layout(1200.0);
        let size0 = get(&cols0, ColId::Size);
        let name0 = get(&cols0, ColId::Name);
        assert!(name0 > 200.0, "Name должен быть гибким: {name0}");

        let col_w = [0.0, 220.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let cols = make(&entries, &col_w).column_layout(1200.0);
        assert_eq!(get(&cols, ColId::Size), 220.0, "ширина берётся из col_w");
        // Name гибкая: компенсирует разницу ширины колонки Size.
        assert_eq!(get(&cols, ColId::Name), name0 - (220.0 - size0));
    }
}
