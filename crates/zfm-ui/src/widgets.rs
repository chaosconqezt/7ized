// ─────────────── ui/letter_icon.rs ───────────────
// «Иконка»-буква: заглавная латинская буква с 1px контуром вместо битмапов
// IDB_* (договорённость 2026-11-23: буквы английские, цвета — как у иконок
// оригинала; контур — как у иконок 7zFM, у них всегда тёмная обводка).

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::text as core_text;
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell, overlay};
use iced::font::{Font, Weight};
use iced::{
    Background, Color, Element, Event, Length, Padding, Point, Rectangle, Size, Vector, mouse,
};

/// Буква-иконка фиксированного размера (контент кнопок тулбара и т.п.).
pub struct LetterIcon {
    glyph: String,
    sz: f32,
    fill: Color,
}

/// Буква-иконка: `glyph` — заглавная буква, `sz` — кегль, `fill` — цвет.
pub fn letter_icon(glyph: impl Into<String>, sz: f32, fill: Color) -> LetterIcon {
    LetterIcon {
        glyph: glyph.into(),
        sz,
        fill,
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for LetterIcon
where
    Renderer: core_text::Renderer,
    Renderer::Font: From<Font>,
{
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.sz * 1.2), Length::Fixed(self.sz * 1.35))
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        _limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(Size::new(self.sz * 1.2, self.sz * 1.35))
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        draw_letter(
            renderer,
            &self.glyph,
            self.sz,
            Point::new(b.center_x(), b.center_y()),
            self.fill,
            b,
        );
    }
}

/// Рисует букву с 1px контуром в точке `center` (семантика якоря fill_text —
/// центр), `clip` — область отсечения.
pub fn draw_letter<Renderer>(
    renderer: &mut Renderer,
    glyph: &str,
    sz: f32,
    center: Point,
    fill: Color,
    clip: Rectangle,
) where
    Renderer: core_text::Renderer,
    Renderer::Font: From<Font>,
{
    let font: <Renderer as core_text::Renderer>::Font = Font {
        weight: Weight::Bold,
        ..Font::DEFAULT
    }
    .into();
    let build = |content: String| core_text::Text {
        content,
        bounds: Size::new(sz * 2.0, sz * 1.5),
        size: (sz * 0.85).into(),
        line_height: core_text::LineHeight::Absolute((sz * 1.5).into()),
        font,
        align_x: core_text::Alignment::Center,
        align_y: iced::alignment::Vertical::Center,
        shaping: core_text::Shaping::Basic,
        wrapping: core_text::Wrapping::None,
    };
    // Контур: затемнённый цвет иконки, 4 смещения на 1px (только для
    // крупных букв; на мелких контур мутит очертание).
    if sz >= theme::ICON_OUTLINE_MIN_SZ {
        let outline = theme::shade(fill, theme::ICON_OUTLINE_K);
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            renderer.fill_text(
                build(glyph.to_string()),
                Point::new(center.x + dx, center.y + dy),
                outline,
                clip,
            );
        }
    }
    renderer.fill_text(build(glyph.to_string()), center, fill, clip);
}

// ─────────────── ui/toolbar.rs ───────────────
// Тулбары: Standard + Archive (App.cpp:173-197, g_ArchiveButtons /
// g_StandardButtons:185-197). Вместо битмапов IDB_* — заглавные буквы
// в цветах иконок оригинала (эталон — скриншот 7zFM 2026-11-23).
// Large Buttons (View→Toolbars) — крупная кнопка «буква над подписью»
// (как эталон), иначе компактная строка; Show Buttons Text — подпись.

use iced::widget::{button, column, container, mouse_area, opaque, row, stack, text, text_input};

use zfm_core::menu::Cmd;
use zfm_core::model::Prefs;
use zfm_core::strings as s;

/// Кнопки тулбара: (подпись, буква-иконка, цвет иконки, команда).
const TOOLS: [(&str, &str, iced::Color, Cmd); 7] = [
    (s::BUTTON_ADD, "A", theme::ICON_ADD, Cmd::VerbCompress),
    (
        s::BUTTON_EXTRACT,
        "E",
        theme::ICON_EXTRACT,
        Cmd::VerbExtract,
    ),
    (s::BUTTON_TEST, "T", theme::ICON_TEST, Cmd::VerbTest),
    (s::BUTTON_COPY, "C", theme::ICON_COPY, Cmd::CopyTo),
    (s::BUTTON_MOVE, "M", theme::ICON_MOVE, Cmd::MoveTo),
    (s::BUTTON_DELETE, "D", theme::ICON_DELETE, Cmd::Delete),
    (s::BUTTON_INFO, "I", theme::ICON_INFO, Cmd::Properties),
];

/// Плоская кнопка (7zFM: без рамки, подсветка под курсором).
fn flat(_theme: &iced::Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered | button::Status::Pressed => button::Style {
            background: Some(Background::Color(theme::HOVER_BG)),
            border: theme::border1(theme::BORDER_LIGHT),
            ..Default::default()
        },
        _ => button::Style::default(),
    }
}

fn tool_button<'a, Message: Clone + 'a>(
    label: &'a str,
    glyph: &'a str,
    fill: iced::Color,
    cmd: Cmd,
    large: bool,
    show_text: bool,
    map: impl Fn(Cmd) -> Message + 'a,
) -> Element<'a, Message> {
    let icon_sz = if large {
        theme::TOOLBAR_ICON_LARGE
    } else {
        theme::TOOLBAR_ICON_SMALL
    };
    let icon = Element::new(letter_icon(glyph, icon_sz, fill));
    // Содержимое центрируется явно: iced Button сам контент не центрирует
    // (замер image-6: сдвиг влево ~24 px).
    let inner: Element<'a, Message> = if large {
        let mut col = column![icon]
            .spacing(1)
            .align_x(iced::alignment::Horizontal::Center);
        if show_text {
            col = col.push(text(label).size(theme::TEXT_SIZE).color(theme::TEXT));
        }
        col.into()
    } else {
        let mut r = row![icon]
            .spacing(3)
            .align_y(iced::alignment::Vertical::Center);
        if show_text {
            r = r.push(text(label).size(theme::TEXT_SIZE).color(theme::TEXT));
        }
        r.into()
    };
    let content = container(inner)
        .width(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center);
    button(content)
        .padding(if large {
            Padding::new(2.0).left(4.0).right(4.0)
        } else {
            Padding::new(2.0).left(5.0).right(5.0)
        })
        .width(Length::Fixed(theme::TOOLBAR_BTN_W))
        .style(flat)
        .on_press(map(cmd))
        .into()
}

/// Панель кнопок: [Add | Extract | Test | Copy | Move | Delete | Info].
pub fn toolbar<'a, Message: Clone + 'a>(
    prefs: &Prefs,
    map: impl Fn(Cmd) -> Message + Copy + 'a,
) -> Element<'a, Message> {
    let large = prefs.large_buttons;
    let show_text = prefs.show_buttons_text;
    let mut bar = row![].spacing(1).padding(2);
    for (label, glyph, fill, cmd) in TOOLS {
        bar = bar.push(tool_button(label, glyph, fill, cmd, large, show_text, map));
    }
    let bar = bar.align_y(iced::alignment::Vertical::Center);
    let h = if large {
        theme::TOOLBAR_H_LARGE
    } else {
        theme::TOOLBAR_H
    };
    container(bar)
        .width(Length::Fill)
        .height(Length::Fixed(h))
        .style(|_| iced::widget::container::Style {
            background: Some(theme::chrome_bg()),
            border: theme::border1(theme::BORDER_LIGHT),
            ..Default::default()
        })
        .into()
}

// ─────────────── ui/address_bar.rs ───────────────
// Адресная строка панели: [Up] [Root] [путь] [▾] — шапка панели
// (Panel.cpp:431-441 `_headerReBar`/`_headerComboBox`, кнопка Up —
// VIEW_PARENTFOLDER, Panel.cpp:445-450). Дропдаун — хлебные крошки
// текущего пути с нарастающим отступом (PanelFolderChange.cpp:622-760,
// CBN_DROPDOWN → ComboBoxPaths). История папок — Alt+F12 (отдельный
// диалог, §7.11).

use crate::theme::{self, TEXT_SIZE};

/// text_input внутри combo-бокса: без рамки (рамка — у контейнера combo).
fn input_flat(
    theme: &iced::Theme,
    status: iced::widget::text_input::Status,
) -> iced::widget::text_input::Style {
    let mut s = iced::widget::text_input::default(theme, status);
    s.background = iced::Background::Color(iced::Color::TRANSPARENT);
    s.border = iced::Border::default();
    s
}

#[allow(clippy::too_many_arguments)]
pub fn address_bar<'a, Message: Clone + 'a>(
    input: &str,
    crumbs: Vec<(usize, String)>,
    history_open: bool,
    map: impl Fn(Cmd) -> Message + Copy + 'a,
    on_input: impl Fn(String) -> Message + Copy + 'a,
    on_submit: impl Fn() -> Message + Copy + 'a,
    on_history_toggle: impl Fn() -> Message + Copy + 'a,
    on_history_pick: impl Fn(usize) -> Message + Copy + 'a,
) -> Element<'a, Message> {
    // [U] — «Up One Level» буквой-иконкой (эталон: зелёная стрелка).
    let up = button(Element::new(letter_icon("U", 11.0, theme::ICON_UP)))
        .padding(Padding::new(2.0).left(7.0).right(7.0))
        .style(button::secondary)
        .on_press(map(Cmd::OpenParentFolder));
    // Вертикальные падинги = 0: высота строки 13pt (17px) должна помещаться
    // в бокс целиком — иначе iced центрирует текст в сжатом пространстве и
    // он «уезжает» вверх/обрезается (баг «шрифт увеличился — съехал текст»).
    let input = text_input("", input)
        .on_input(on_input)
        .on_submit(on_submit())
        .padding(Padding::new(4.0).top(0.0).bottom(0.0))
        .size(TEXT_SIZE)
        .line_height(core_text::LineHeight::Absolute(17.0.into()))
        .style(input_flat);
    let hist = button(text("▾").size(TEXT_SIZE))
        .padding(Padding::new(2.0).left(3.0).right(3.0))
        .style(button::text)
        .on_press(on_history_toggle());
    // Combo-бокс пути: [F — буква вместо иконки папки] [путь] [▾]
    // (эталон: один белый бокс с рамкой).
    let combo = container(
        row![
            Element::new(letter_icon("F", 11.0, theme::ICON_FOLDER)),
            input,
            hist,
        ]
        .spacing(3)
        .align_y(iced::alignment::Vertical::Center)
        .padding(Padding::new(2.0).left(3.0)),
    )
    .width(Length::Fill)
    .style(|_| container::Style {
        background: Some(theme::content_bg()),
        border: theme::border1(theme::BORDER),
        ..Default::default()
    });

    let bar = row![up, combo]
        .spacing(2)
        .padding(Padding::new(2.0))
        .align_y(iced::alignment::Vertical::Center)
        .height(Length::Fixed(theme::ADDRESS_H));

    let bar = container(bar)
        .width(Length::Fill)
        .height(Length::Fixed(theme::ADDRESS_H))
        .style(|_| container::Style {
            background: Some(theme::chrome_bg()),
            border: theme::border1(theme::BORDER_LIGHT),
            ..Default::default()
        });

    if !history_open {
        return bar.into();
    }

    // Хлебные крошки пути — под строкой (stack + «клик вне — закрыть»).
    let items: Vec<Element<'a, Message>> = crumbs
        .into_iter()
        .enumerate()
        .map(|(i, (indent, label))| {
            let label = text(label).size(TEXT_SIZE).color(theme::TEXT);
            let item = container(label)
                .width(Length::Fill)
                .padding(Padding::new(3.0).left(6.0 + indent as f32 * 12.0))
                .style(|_| container::Style {
                    border: theme::border1(theme::BORDER_LIGHT),
                    ..Default::default()
                });
            mouse_area(item).on_press(on_history_pick(i)).into()
        })
        .collect();
    let list = container(iced::widget::column(items).spacing(0))
        .width(Length::Fixed(420.0))
        .style(|_| container::Style {
            background: Some(theme::chrome_bg()),
            border: theme::flat_border(),
            ..Default::default()
        });

    stack![
        bar,
        opaque(
            mouse_area(
                container(list)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Left)
                    .align_y(iced::alignment::Vertical::Top)
                    .padding(Padding::new(theme::ADDRESS_H + 2.0).left(40.0).top(0.0)),
            )
            .on_press(on_history_toggle())
        )
    ]
    .into()
}

// ─────────────── ui/status_bar.rs ───────────────
// Статус-бар панели: 4 части {220, 320, 420, -1} (Panel.cpp:582;
// содержимое — PanelListNotify.cpp:759-817):
// 0 — «{N} / {M} object(s) selected» (IDS_N_SELECTED_ITEMS, resource.rc:192,
// аргумент = "N / M"); 1 — суммарный размер выделенных; 2 — размер записи
// с фокусом; 3 — дата записи с фокусом (kpidMTime). Размеры — десятичные
// цифры с пробелами-разделителями (ConvertSizeToString,
// PanelListNotify.cpp:38-85). Пустая часть = пустая строка.

/// ConvertSizeToString (PanelListNotify.cpp:38-85): группы по 3 через пробел.
fn size_spaced(v: u64) -> String {
    let digits = v.to_string();
    let b = digits.as_bytes();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, d) in b.iter().enumerate() {
        if i > 0 && (b.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(*d as char);
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn panel_status<'a, Message: Clone + 'a>(
    selected: usize,
    total: usize,
    selected_size: u64,
    focus_size: Option<u64>,
    focus_date: Option<String>,
    op_status: &str,
) -> Element<'a, Message> {
    // Часть 0: при активной операции — её текст (решение 2026-11-22:
    // «Compressing to … (UI only)» в статус-бар), иначе штатный счётчик.
    let p0 = if !op_status.is_empty() {
        op_status.to_string()
    } else {
        s::N_SELECTED_ITEMS.replace("{0}", &format!("{selected} / {total}"))
    };
    let p1 = if selected > 0 {
        size_spaced(selected_size)
    } else {
        String::new()
    };
    let p2 = focus_size.map(size_spaced).unwrap_or_default();
    let p3 = focus_date.unwrap_or_default();

    let part = |t: String, w: f32| -> Element<'a, Message> {
        container(
            text(t)
                .size(TEXT_SIZE)
                .color(theme::TEXT)
                .wrapping(core_text::Wrapping::None),
        )
        .width(Length::Fixed(w))
        .height(Length::Fill)
        .padding(Padding::new(2.0).left(6.0))
        .clip(true)
        .into()
    };
    let tail = |t: String| -> Element<'a, Message> {
        container(
            text(t)
                .size(TEXT_SIZE)
                .color(theme::TEXT)
                .wrapping(core_text::Wrapping::None),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding::new(2.0).left(6.0))
        .clip(true)
        .into()
    };

    container(
        row![
            part(p0, 220.0),
            part(p1, 320.0 - 220.0),
            part(p2, 420.0 - 320.0),
            tail(p3),
        ]
        .spacing(0)
        .align_y(iced::alignment::Vertical::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(theme::STATUS_H))
    .style(|_| container::Style {
        background: Some(theme::chrome_bg()),
        border: theme::border1(theme::BORDER_LIGHT),
        ..Default::default()
    })
    .into()
}

// ─────────────── ui/splitter.rs ───────────────
// Сплиттер между панелями (FM.cpp:130 `kSplitterWidth = 4`,
// FM.cpp:135-185 `CSplitterPos`): min ширина панели `kPanelSizeMin = 120`,
// при ресайзе окна сохраняется ratio (`SetPosFromRatio`). Перетаскивание
// мышью — сообщением `on_move(новая позиция)`.

/// kSplitterWidth (FM.cpp:130).
pub const SPLITTER_W: f32 = 4.0;
/// kPanelSizeMin (FM.cpp:133).
pub const PANEL_MIN_W: f32 = 120.0;

#[derive(Debug, Default, Clone)]
pub struct SplitterState {
    dragging: bool,
    start_x: f32,
    start_pos: f32,
    /// _ratio: (pos + kSplitterWidth / 2) / full_width (FM.cpp:140-142).
    ratio: f32,
    last_full_w: f32,
}

pub struct Splitter<'a, Message> {
    pos: f32,
    on_move: Box<dyn Fn(f32) -> Message + 'a>,
}

impl<'a, Message: Clone + 'a> Splitter<'a, Message> {
    pub fn new(pos: f32, on_move: impl Fn(f32) -> Message + 'a) -> Self {
        Self {
            pos,
            on_move: Box::new(on_move),
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Splitter<'a, Message>
where
    Message: Clone + 'a,
    Renderer: renderer::Renderer,
{
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<SplitterState>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(SplitterState::default())
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: Length::Fixed(SPLITTER_W),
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
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                ..renderer::Quad::default()
            },
            theme::CHROME_BG,
        );
        for x in [bounds.x, bounds.x + bounds.width - 1.0] {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle::new(Point::new(x, bounds.y), Size::new(1.0, bounds.height)),
                    ..renderer::Quad::default()
                },
                theme::BORDER_LIGHT,
            );
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<SplitterState>();
        let bounds = layout.bounds();
        let full_w = viewport.width;
        let max_pos = (full_w - SPLITTER_W - PANEL_MIN_W).max(PANEL_MIN_W);

        // Ресайз окна: восстановление позиции по ratio (SetPosFromRatio).
        if full_w > 0.0 && full_w != state.last_full_w {
            if state.last_full_w > 0.0 && !state.dragging {
                let pos = (state.ratio * full_w - SPLITTER_W / 2.0).clamp(PANEL_MIN_W, max_pos);
                shell.publish((self.on_move)(pos));
            }
            state.last_full_w = full_w;
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if cursor.is_over(bounds) =>
            {
                if let Some(p) = cursor.position() {
                    state.dragging = true;
                    state.start_x = p.x;
                    state.start_pos = self.pos;
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.dragging = false;
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                if let Some(p) = cursor.position() {
                    let pos = (state.start_pos + (p.x - state.start_x)).clamp(PANEL_MIN_W, max_pos);
                    if full_w > 0.0 {
                        state.ratio = (pos + SPLITTER_W / 2.0) / full_w;
                    }
                    shell.publish((self.on_move)(pos));
                }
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
        let state = tree.state.downcast_ref::<SplitterState>();
        if state.dragging || cursor.is_over(layout.bounds()) {
            mouse::Interaction::ResizingColumn
        } else {
            mouse::Interaction::None
        }
    }
}

impl<'a, Message, Theme, Renderer> From<Splitter<'a, Message>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: 'a,
    Renderer: renderer::Renderer + 'a,
{
    fn from(w: Splitter<'a, Message>) -> Self {
        Element::new(w)
    }
}

// ─────────────── ui/cols_menu.rs ───────────────
// Контекстное меню заголовков колонок — `ShowColumnsContextMenu`
// (PanelItems.cpp:1396-1440; вызов — NM_RCLICK по заголовку, Panel.cpp:721).
//
// Пункты — все колонки `_columns` (prop.Name), ✓ — видимая (MF_CHECKED),
// Name — MF_GRAYED (не скрывается). Выбор пункта (id 100+i) → toggle:
// показ — AddColumn в конец порядка, скрытие — DeleteColumn; скрытие
// сортируемой колонки сбрасывает сортировку на kpidName asc.

use zfm_core::model::{ColId, FS_COLUMNS};

const ROW_H: f32 = 19.0;
const CHECK_W: f32 = 22.0;

pub fn view<'a, Message: Clone + 'a>(
    visible: &[bool; 8],
    pos: (f32, f32),
    map: impl Fn(ColId) -> Message + Copy + 'a,
    on_close: Message,
) -> Element<'a, Message> {
    let rows: Vec<Element<'a, Message>> = FS_COLUMNS
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let checked = visible[i];
            let grayed = c.id == ColId::Name;
            let mark = if checked { "✓" } else { "" };
            let fg = if grayed {
                theme::TEXT_DISABLED
            } else {
                theme::TEXT
            };
            let line = container(
                row![
                    text(mark)
                        .size(TEXT_SIZE)
                        .color(theme::TEXT)
                        .wrapping(core_text::Wrapping::None),
                    text(c.title)
                        .size(TEXT_SIZE)
                        .color(fg)
                        .wrapping(core_text::Wrapping::None),
                ]
                .spacing(4)
                .align_y(iced::alignment::Vertical::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(ROW_H))
            .padding(Padding::new(2.0).left(6.0));
            // Name — MF_GRAYED: пункт не срабатывает.
            if grayed {
                line.into()
            } else {
                mouse_area(line).on_press(map(c.id)).into()
            }
        })
        .collect();

    let menu = container(column(rows).width(Length::Fixed(170.0)))
        .width(Length::Fixed(170.0 + CHECK_W))
        .padding(Padding::new(2.0))
        .style(|_| container::Style {
            background: Some(theme::CHROME_BG.into()),
            border: theme::border1(theme::BORDER),
            ..Default::default()
        });

    // Клик вне меню — закрытие (TrackPopupMenu: клик не проходит дальше).
    let layer = container(menu)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding::new(0.0).top(pos.1).left(pos.0));
    mouse_area(layer)
        .on_press(on_close)
        .interaction(mouse::Interaction::None)
        .into()
}

/// Курсор-стрелка поверх содержимого: десктопный UI не показывает «палец»
/// (браузерный интерактив). Делегирует всё, кроме mouse_interaction.
pub fn no_hand<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    Element::new(NoHand(content.into()))
}

struct NoHand<'a, Message>(Element<'a, Message>);

impl<'a, Message: Clone + 'a> Widget<Message, iced::Theme, iced::Renderer> for NoHand<'a, Message> {
    fn size(&self) -> Size<Length> {
        self.0.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.0
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.0.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.0.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        mouse::Interaction::None
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        self.0.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(self.0.as_widget())]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.children[0].diff(self.0.as_widget());
    }
}
