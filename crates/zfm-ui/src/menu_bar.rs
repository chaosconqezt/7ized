//! Кастомный виджет меню-бара: заголовки + выпадающие панели + подменю.
//! В iced нет нативных меню (ТЗ): `Widget::overlay` для выпадающих списков,
//! клик вне — закрытие, Esc — закрытие, hover переключает открытое меню (Win32).
//!
//! Состояние живёт в `widget::Tree` (`MenuBarState`), команды уходят
//! наверх через `on_command` (M1 — действия Noop).

use std::borrow::Cow;

use iced::advanced::Clipboard;
use iced::advanced::Shell;
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::text;
use iced::advanced::text::Paragraph as _;
use iced::advanced::widget::{self, Tree, Widget};
use iced::keyboard;
use iced::keyboard::key;
use iced::mouse;
use iced::{Event, Length, Point, Rectangle, Size, Vector};

use crate::theme::{self, MENU_H, TEXT_SIZE};
use zfm_core::menu::{Cmd, Item, Marker, MenuId, Node, TopMenu};

/// Высота пункта выпадающего меню (Win32 SM_CYMENU≈19 при 8 pt).
const ITEM_H: f32 = 19.0;
/// Ширина «жёлоба» галочек слева (Win32 gutter).
const CHECK_GUTTER: f32 = 19.0;
/// Поля заголовка меню-бара.
const TITLE_PAD_X: f32 = 7.0;
/// Поле строки слева от жёлоба.
const ITEM_TEXT_X: f32 = 4.0;
/// Отступ стрелки подменю справа.
const SUB_ARROW_W: f32 = 12.0;
/// Минимальная ширина панели.
const MIN_PANEL_W: f32 = 130.0;
/// Внутренняя рамка панели.
const PANEL_BORDER: f32 = 2.0;

// ─────────────────────────── Состояние ───────────────────────────

#[derive(Debug, Default)]
pub struct MenuBarState {
    /// Индекс открытого верхнего меню (если меню активно).
    pub open_root: Option<usize>,
    /// Цепочка индексов пунктов с открытыми подменю (внутри open_root).
    pub open_subs: Vec<usize>,
    /// ПКМ-попап списка (OnContextMenu): позиция и содержимое (File без Exit).
    pub context: Option<Point>,
    pub context_items: Vec<Node>,
    /// Наведённый пункт: [idx_level0, idx_level1, …]; пусто — заголовок/вне.
    pub hover: Vec<usize>,
    /// Геометрия заголовков (относительно виджета), заполняется в layout.
    title_rects: Vec<Rectangle>,
}

impl MenuBarState {
    fn close(&mut self) {
        self.open_root = None;
        self.open_subs.clear();
        self.hover.clear();
        self.context = None;
        self.context_items.clear();
    }
}

// ─────────────────────────── Акселераторы ───────────────────────────

/// Клавиша акселератора меню (строка после «\t» в .rc).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScKey {
    Named(key::Named),
    Char(char),
    /// Клавиша цифрового блока («Grey *», «[Grey -]» — Alt+Num и др.).
    Numpad(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shortcut {
    ctrl: bool,
    alt: bool,
    shift: bool,
    key: ScKey,
}

/// Разбор акселератора дословно по строке .rc («Ctrl+F3», «Alt+F12»,
/// «Del», «\\», «Grey *», «Shift+[Grey -]», «Alt+Shift+3»).
fn parse_accel(s: &str) -> Option<Shortcut> {
    let mut sc = Shortcut {
        ctrl: false,
        alt: false,
        shift: false,
        key: ScKey::Named(key::Named::Enter),
    };
    let mut rest = s.trim();
    loop {
        let lower = rest.to_ascii_lowercase();
        if let Some(r) = lower.strip_prefix("ctrl+") {
            sc.ctrl = true;
            rest = &rest[rest.len() - r.len()..];
        } else if let Some(r) = lower.strip_prefix("alt+") {
            sc.alt = true;
            rest = &rest[rest.len() - r.len()..];
        } else if let Some(r) = lower.strip_prefix("shift+") {
            sc.shift = true;
            rest = &rest[rest.len() - r.len()..];
        } else {
            break;
        }
    }
    // Клавиша: «Grey X» / «[Grey X]» — цифровой блок.
    let token = rest.trim().trim_start_matches('[').trim_end_matches(']');
    if let Some(pos) = token.find("grey") {
        let c = token[pos + 4..].trim().chars().next()?;
        sc.key = ScKey::Numpad(c);
        return Some(sc);
    }
    let n = token.to_ascii_lowercase();
    sc.key = match n.as_str() {
        "f1" => ScKey::Named(key::Named::F1),
        "f2" => ScKey::Named(key::Named::F2),
        "f3" => ScKey::Named(key::Named::F3),
        "f4" => ScKey::Named(key::Named::F4),
        "f5" => ScKey::Named(key::Named::F5),
        "f6" => ScKey::Named(key::Named::F6),
        "f7" => ScKey::Named(key::Named::F7),
        "f8" => ScKey::Named(key::Named::F8),
        "f9" => ScKey::Named(key::Named::F9),
        "f10" => ScKey::Named(key::Named::F10),
        "f11" => ScKey::Named(key::Named::F11),
        "f12" => ScKey::Named(key::Named::F12),
        "del" => ScKey::Named(key::Named::Delete),
        "enter" => ScKey::Named(key::Named::Enter),
        "backspace" => ScKey::Named(key::Named::Backspace),
        "pgdn" => ScKey::Named(key::Named::PageDown),
        "pgup" => ScKey::Named(key::Named::PageUp),
        "ins" => ScKey::Named(key::Named::Insert),
        "tab" => ScKey::Named(key::Named::Tab),
        "space" => ScKey::Named(key::Named::Space),
        _ => {
            let c = token.chars().next()?;
            if !c.is_alphanumeric() && c != '\\' {
                return None;
            }
            ScKey::Char(c)
        }
    };
    Some(sc)
}

fn shortcut_matches(
    sc: &Shortcut,
    key: &keyboard::Key,
    location: keyboard::Location,
    modifiers: keyboard::Modifiers,
) -> bool {
    if modifiers.control() != sc.ctrl || modifiers.alt() != sc.alt || modifiers.shift() != sc.shift
    {
        return false;
    }
    match sc.key {
        ScKey::Named(n) => key == &keyboard::Key::Named(n),
        ScKey::Char(c) => match key {
            keyboard::Key::Character(s) => {
                s.chars().next().is_some_and(|k| k.eq_ignore_ascii_case(&c))
            }
            _ => false,
        },
        ScKey::Numpad(c) => {
            location == keyboard::Location::Numpad
                && match key {
                    keyboard::Key::Character(s) => s.starts_with(c),
                    _ => false,
                }
        }
    }
}

/// Поиск команды по акселератору (вызывается из app.rs для клавиш,
/// не перехваченных виджетами — так ввод в текстовые поля не блокируется).
pub fn find_shortcut(
    menus: &[TopMenu],
    key: &keyboard::Key,
    location: keyboard::Location,
    modifiers: keyboard::Modifiers,
) -> Option<Cmd> {
    let mut shortcuts = Vec::new();
    for menu in menus {
        collect_shortcuts(&menu.items, &mut shortcuts);
    }
    shortcuts
        .into_iter()
        .find(|(_, sc)| shortcut_matches(sc, key, location, modifiers))
        .map(|(cmd, _)| cmd)
}

/// Содержимое ПКМ-попапа списка = пункты File-меню БЕЗ «Exit»
/// (OnContextMenu → CreateFileMenu(programMenu=false), PanelMenu.cpp:1100-1145;
/// CFileMenu::Load:608 пропускает IDCLOSE в popup-режиме).
fn context_items(menus: &[TopMenu]) -> Vec<Node> {
    menus
        .iter()
        .find(|m| m.id == MenuId::File)
        .map(|m| {
            m.items
                .iter()
                .filter(|n| !matches!(n, Node::Item(it) if it.cmd == Cmd::Exit))
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn collect_shortcuts(nodes: &[Node], out: &mut Vec<(Cmd, Shortcut)>) {
    for node in nodes {
        let item = match node {
            Node::Item(item) => Some(item),
            Node::Sub { items, .. } => {
                collect_shortcuts(items, out);
                None
            }
            Node::Sep => None,
        };
        if let Some(item) = item
            && item.enabled
            && let Some(sc) = item.accel.as_deref().and_then(parse_accel)
        {
            out.push((item.cmd, sc));
        }
    }
}

// ─────────────────────────── Виджет ───────────────────────────

pub struct MenuBar<'a, Message>
where
    Message: Clone + 'a,
{
    menus: Vec<TopMenu>,
    on_command: Box<dyn Fn(Cmd) -> Message + 'a>,
    /// Модальность: false = меню заблокировано (открыт модальный диалог).
    enabled: bool,
    /// Позиция ПКМ-попапа списка (из состояния приложения, синхронизируется
    /// в MenuBarState при отрисовке).
    context_popup: Option<Point>,
}

impl<'a, Message> MenuBar<'a, Message>
where
    Message: Clone + 'a,
{
    pub fn new(menus: Vec<TopMenu>, on_command: impl Fn(Cmd) -> Message + 'a) -> Self {
        Self {
            menus,
            on_command: Box::new(on_command),
            enabled: true,
            context_popup: None,
        }
    }

    /// ПКМ-попап списка в позиции (x, y) окна (None — закрыт).
    pub fn context_popup(mut self, pos: Option<Point>) -> Self {
        self.context_popup = pos;
        self
    }

    /// false — «отключённое» главное меню (модальный диалог, Win32).
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for MenuBar<'a, Message>
where
    Message: Clone + 'a,
    Renderer: text::Renderer,
{
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<MenuBarState>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(MenuBarState::default())
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: Length::Fill,
            height: Length::Fixed(MENU_H),
        }
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        _limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<MenuBarState>();
        state.title_rects.clear();
        let font = renderer.default_font();
        let mut x = 0.0f32;
        let mut children = Vec::with_capacity(self.menus.len());
        for menu in self.menus.iter() {
            let text = title_text(&menu.title);
            let w = measure(renderer, &text, font, TEXT_SIZE).width + TITLE_PAD_X * 2.0;
            let rect = Rectangle::new(Point::new(x, 0.0), Size::new(w, MENU_H));
            state.title_rects.push(rect);
            children.push(layout::Node::new(Size::new(w, MENU_H)).move_to(Point::new(x, 0.0)));
            x += w;
        }
        layout::Node::with_children(Size::new(x, MENU_H), children)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<MenuBarState>();
        let font = renderer.default_font();
        for (i, (menu, node)) in self.menus.iter().zip(layout.children()).enumerate() {
            let bounds = node.bounds();
            let hovered = cursor.is_over(bounds);
            let open = state.open_root == Some(i);
            let bg = if open || hovered {
                theme::HIGHLIGHT
            } else {
                theme::CHROME_BG
            };
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    ..renderer::Quad::default()
                },
                bg,
            );
            renderer.fill_text(
                text::Text {
                    content: title_text(&menu.title).into_owned(),
                    bounds: Size::new(bounds.width, bounds.height),
                    size: TEXT_SIZE.into(),
                    line_height: text::LineHeight::Absolute(MENU_H.into()),
                    font,
                    align_x: text::Alignment::Left,
                    align_y: iced::alignment::Vertical::Center,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                },
                Point::new(bounds.x + TITLE_PAD_X, bounds.y + MENU_H / 2.0),
                theme::TEXT,
                bounds,
            );
        }
        // 1 px линия под меню-баром.
        let line = Rectangle::new(
            Point::new(layout.bounds().x, layout.bounds().y + MENU_H - 1.0),
            Size::new(layout.bounds().width, 1.0),
        );
        renderer.fill_quad(
            renderer::Quad {
                bounds: line,
                ..renderer::Quad::default()
            },
            theme::BORDER_LIGHT,
        );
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
        if !self.enabled {
            return;
        }
        let state = tree.state.downcast_mut::<MenuBarState>();
        match event {
            // Акселераторы (Win32 ACCEL) обрабатывает app.rs (keyboard::listen):
            // так виджеты с текстовым вводом получают события первыми.
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                for (i, node) in layout.children().enumerate() {
                    if cursor.is_over(node.bounds()) {
                        if state.open_root == Some(i) {
                            state.close();
                        } else {
                            state.open_root = Some(i);
                            state.open_subs.clear();
                            state.hover.clear();
                        }
                        shell.capture_event();
                        // On-demand rendering: без запроса кадр не
                        // перерисовывается до следующего события (меню
                        // «появлялось» только при движении мыши).
                        shell.request_redraw();
                        return;
                    }
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.open_root.is_some() => {
                for (i, node) in layout.children().enumerate() {
                    if cursor.is_over(node.bounds()) && state.open_root != Some(i) {
                        state.open_root = Some(i);
                        state.open_subs.clear();
                        state.hover.clear();
                        shell.request_redraw();
                    }
                }
            }
            _ => {}
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        _layout: Layout<'b>,
        _renderer: &Renderer,
        _viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let state = tree.state.downcast_mut::<MenuBarState>();
        // Модальность (Win32 EnableWindow): при выключенном меню никаких
        // оверлеев — попапы не живут поверх модального диалога/rename.
        if !self.enabled {
            state.close();
            return None;
        }
        // Синхронизация ПКМ-попапа из состояния приложения (каждый кадр).
        if let Some(pos) = self.context_popup {
            if state.context != Some(pos) {
                state.context = Some(pos);
                state.context_items = context_items(&self.menus);
                state.open_subs.clear();
                state.hover.clear();
            }
        } else if state.context.is_some() {
            state.close();
        }
        if state.context.is_none() {
            state.open_root?;
        }
        Some(overlay::Element::new(Box::new(MenuOverlay {
            menus: self.menus.as_slice(),
            state,
            on_command: self.on_command.as_ref(),
            translation,
        })))
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        mouse::Interaction::None
    }
}

// ─────────────────────────── Геометрия панелей ───────────────────────────

/// Геометрия одной выпадающей панели.
struct PanelGeom<'n> {
    nodes: &'n [Node],
    rect: Rectangle,
    /// Геометрия строк (все узлы, включая разделители).
    rows: Vec<Rectangle>,
    has_sub: Vec<bool>,
}

impl<'n> PanelGeom<'n> {
    fn item(&self, j: usize) -> Option<&Item> {
        match self.nodes.get(j) {
            Some(Node::Item(item)) => Some(item),
            _ => None,
        }
    }

    fn is_sep(&self, j: usize) -> bool {
        matches!(self.nodes.get(j), Some(Node::Sep) | None)
    }

    fn sub_nodes(&self, j: usize) -> Option<&'n [Node]> {
        match self.nodes.get(j) {
            Some(Node::Sub { items, .. }) => Some(items),
            _ => None,
        }
    }
}

/// Высота панели по числу строк.
fn panel_height(num_rows: usize) -> f32 {
    ITEM_H * num_rows as f32 + PANEL_BORDER * 2.0
}

/// Заход подменю на родительскую панель (Win32: ~3px поверх правого борта).
const SUB_OVERLAP: f32 = 3.0;

/// Позиция подменю (Win32-правила): справа от родительской панели, верх —
/// по верху пункта-родителя; если не влезает вправо — флип влево от родителя;
/// при нехватке места по вертикали — вписывание в экран. `parent_row` —
/// геометрия строки ОТНОСИТЕЛЬНО `parent_rect`.
#[doc(hidden)]
pub fn submenu_origin(
    parent_rect: Rectangle,
    parent_row: Rectangle,
    sub_size: Size,
    viewport: Size,
) -> Point {
    let mut x = parent_rect.x + parent_rect.width - SUB_OVERLAP;
    if x + sub_size.width > viewport.width {
        x = parent_rect.x - sub_size.width + SUB_OVERLAP;
    }
    let y = parent_rect.y + parent_row.y - PANEL_BORDER;
    let y = y.min((viewport.height - sub_size.height).max(0.0));
    Point::new(x.max(0.0), y)
}

/// Вписывание панели (корневой popup) в рабочую область (Win32).
#[doc(hidden)]
pub fn clamp_to_viewport(size: Size, x: f32, y: f32, viewport: Size) -> Point {
    Point::new(
        x.clamp(0.0, (viewport.width - size.width).max(0.0)),
        y.clamp(0.0, (viewport.height - size.height).max(0.0)),
    )
}

fn title_text(raw: &str) -> Cow<'_, str> {
    if raw.contains('&') {
        Cow::Owned(raw.replace('&', ""))
    } else {
        Cow::Borrowed(raw)
    }
}

/// Измерение текста (через Paragraph — точно).
fn measure<Renderer: text::Renderer>(
    _renderer: &Renderer,
    content: &str,
    font: <Renderer as text::Renderer>::Font,
    size: f32,
) -> Size {
    let p = <Renderer as text::Renderer>::Paragraph::with_text(text::Text {
        content,
        bounds: Size::INFINITE,
        size: size.into(),
        line_height: text::LineHeight::Absolute(size.into()),
        font,
        align_x: text::Alignment::Left,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    });
    p.min_bounds()
}

// ─────────────────────────── Overlay ───────────────────────────

struct MenuOverlay<'a, Message>
where
    Message: Clone + 'a,
{
    menus: &'a [TopMenu],
    state: &'a mut MenuBarState,
    on_command: &'a (dyn Fn(Cmd) -> Message + 'a),
    translation: Vector,
}

impl<'a, Message> MenuOverlay<'a, Message>
where
    Message: Clone + 'a,
{
    /// Абсолютный прямоугольник заголовка i.
    fn title_rect(&self, i: usize) -> Option<Rectangle> {
        self.state
            .title_rects
            .get(i)
            .map(|r| Rectangle::new(r.position() + self.translation, r.size()))
    }

    /// Путь строки: [row_level0] или [sub0, row_level1] и т.д.
    fn row_path(&self, level: usize, j: usize) -> Vec<usize> {
        let mut path = Vec::with_capacity(level + 1);
        path.extend_from_slice(&self.state.open_subs[..level.min(self.state.open_subs.len())]);
        path.push(j);
        path
    }

    fn is_row_hovered(&self, level: usize, j: usize) -> bool {
        self.state.hover == self.row_path(level, j)
    }

    /// Вся цепочка открытых панелей: корневая + подменю open_subs.
    fn panels<Renderer: text::Renderer>(
        &self,
        renderer: &Renderer,
        font: <Renderer as text::Renderer>::Font,
        viewport: Size,
    ) -> Vec<PanelGeom<'_>> {
        let mut out = Vec::new();
        // Корневая панель: ПКМ-попап в позиции курсора или пункт заголовка.
        let (nodes, x, y): (&[Node], f32, f32) = if let Some(pos) = self.state.context {
            (self.state.context_items.as_slice(), pos.x, pos.y)
        } else {
            let Some(root) = self.state.open_root else {
                return out;
            };
            let Some(nodes) = self.menus.get(root).map(|m| m.items.as_slice()) else {
                return out;
            };
            let title = self
                .title_rect(root)
                .unwrap_or(Rectangle::new(Point::ORIGIN, Size::ZERO));
            (nodes, title.x, title.y + title.height)
        };
        let mut geom = Self::build_panel(nodes, renderer, font);
        let p = clamp_to_viewport(geom.rect.size(), x, y, viewport);
        geom.rect.x = p.x;
        geom.rect.y = p.y;
        out.push(geom);

        // Подменю — вдоль цепочки open_subs.
        for level in 0..self.state.open_subs.len() {
            let parent = out.get(level).and_then(|g| {
                let j = *self.state.open_subs.get(level)?;
                let row = *g.rows.get(j)?;
                Some((g.sub_nodes(j)?, g.rect, row))
            });
            let Some((sub_nodes, parent_rect, parent_row)) = parent else {
                break;
            };
            let mut geom = Self::build_panel(sub_nodes, renderer, font);
            // parent_row — относительно родительской панели; позиция считается
            // от АБСОЛЮТНОЙ панели-родителя (раньше row.x/row.y брались как
            // абсолютные — подменю «наползало» на родителя).
            let p = submenu_origin(parent_rect, parent_row, geom.rect.size(), viewport);
            geom.rect.x = p.x;
            geom.rect.y = p.y;
            out.push(geom);
        }
        out
    }

    fn build_panel<'n, Renderer: text::Renderer>(
        nodes: &'n [Node],
        renderer: &Renderer,
        font: <Renderer as text::Renderer>::Font,
    ) -> PanelGeom<'n> {
        let mut max_w = MIN_PANEL_W;
        for node in nodes {
            let w = match node {
                Node::Item(item) => {
                    let text_w = measure(renderer, &item.text, font, TEXT_SIZE).width;
                    // +28: зазор между подписью и ярлыком (при +12 строки вроде
                    // «Open Outside  Shift+Enter» слипались на 13pt).
                    let accel_w = item
                        .accel
                        .as_deref()
                        .map(|a| measure(renderer, a, font, TEXT_SIZE).width + 28.0)
                        .unwrap_or(0.0);
                    CHECK_GUTTER + ITEM_TEXT_X + text_w + accel_w + ITEM_TEXT_X + 6.0
                }
                Node::Sub { title, .. } => {
                    let text_w = measure(renderer, title, font, TEXT_SIZE).width;
                    CHECK_GUTTER + ITEM_TEXT_X + text_w + SUB_ARROW_W + 6.0
                }
                Node::Sep => 0.0,
            };
            max_w = max_w.max(w);
        }
        let rows: Vec<Rectangle> = (0..nodes.len())
            .map(|j| {
                Rectangle::new(
                    Point::new(PANEL_BORDER, PANEL_BORDER + ITEM_H * j as f32),
                    Size::new(max_w - PANEL_BORDER * 2.0, ITEM_H),
                )
            })
            .collect();
        let has_sub = nodes
            .iter()
            .map(|n| matches!(n, Node::Sub { .. }))
            .collect();
        PanelGeom {
            nodes,
            rect: Rectangle::new(Point::ORIGIN, Size::new(max_w, panel_height(nodes.len()))),
            rows,
            has_sub,
        }
    }
}

impl<'a, Message, Theme, Renderer> overlay::Overlay<Message, Theme, Renderer>
    for MenuOverlay<'a, Message>
where
    Message: Clone + 'a,
    Renderer: text::Renderer,
{
    fn layout(&mut self, _renderer: &Renderer, bounds: Size) -> layout::Node {
        // Полноэкранное окно: панели рисуются вручную по абсолютным координатам.
        layout::Node::new(bounds)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
    ) {
        if self.state.open_root.is_none() && self.state.context.is_none() {
            return;
        }
        let font = renderer.default_font();
        for (level, geom) in self
            .panels(renderer, font, layout.bounds().size())
            .into_iter()
            .enumerate()
        {
            // Плоская панель + 1 px бордер (ТЗ: без теней).
            renderer.fill_quad(
                renderer::Quad {
                    bounds: geom.rect,
                    border: theme::flat_border(),
                    ..renderer::Quad::default()
                },
                theme::CHROME_BG,
            );
            for (j, row) in geom.rows.iter().enumerate() {
                // row — относительно панели; в абсолют:
                let row_abs = Rectangle::new(
                    Point::new(row.x + geom.rect.x, row.y + geom.rect.y),
                    row.size(),
                );
                if geom.is_sep(j) {
                    let y = row_abs.y + ITEM_H / 2.0;
                    let line = Rectangle::new(
                        Point::new(geom.rect.x + 3.0, y),
                        Size::new(geom.rect.width - 6.0, 1.0),
                    );
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: line,
                            ..renderer::Quad::default()
                        },
                        theme::BORDER_LIGHT,
                    );
                    continue;
                }
                if self.is_row_hovered(level, j) {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: row_abs,
                            ..renderer::Quad::default()
                        },
                        theme::HIGHLIGHT,
                    );
                }
                match &geom.nodes[j] {
                    Node::Item(item) => {
                        let color = if item.enabled {
                            theme::TEXT
                        } else {
                            theme::TEXT_DISABLED
                        };
                        // Пометки портирования (столбец галочек): «✗» — фейк,
                        // «•» — нет на этой платформе (2026-11-24).
                        let port_mark = match item.marker {
                            Marker::None => None,
                            Marker::Fake => Some(("\u{2717}", theme::ERROR)),
                            Marker::NoPlatform => Some(("\u{2022}", theme::TEXT_DISABLED)),
                        };
                        if let Some((mark, mark_color)) = port_mark {
                            renderer.fill_text(
                                text::Text {
                                    content: mark.into(),
                                    bounds: Size::new(CHECK_GUTTER, ITEM_H),
                                    size: TEXT_SIZE.into(),
                                    line_height: text::LineHeight::Absolute(ITEM_H.into()),
                                    font,
                                    align_x: text::Alignment::Center,
                                    align_y: iced::alignment::Vertical::Center,
                                    shaping: text::Shaping::Basic,
                                    wrapping: text::Wrapping::None,
                                },
                                Point::new(
                                    row_abs.x + CHECK_GUTTER / 2.0,
                                    row_abs.y + ITEM_H / 2.0,
                                ),
                                mark_color,
                                row_abs,
                            );
                        } else if item.checked {
                            let mark = if item.radio { "\u{2022}" } else { "\u{2713}" };
                            renderer.fill_text(
                                text::Text {
                                    content: mark.into(),
                                    bounds: Size::new(CHECK_GUTTER, ITEM_H),
                                    size: TEXT_SIZE.into(),
                                    line_height: text::LineHeight::Absolute(ITEM_H.into()),
                                    font,
                                    align_x: text::Alignment::Center,
                                    align_y: iced::alignment::Vertical::Center,
                                    shaping: text::Shaping::Basic,
                                    wrapping: text::Wrapping::None,
                                },
                                Point::new(
                                    row_abs.x + CHECK_GUTTER / 2.0,
                                    row_abs.y + ITEM_H / 2.0,
                                ),
                                color,
                                row_abs,
                            );
                        }
                        renderer.fill_text(
                            text::Text {
                                content: item.text.clone(),
                                bounds: Size::new(row_abs.width, ITEM_H),
                                size: TEXT_SIZE.into(),
                                line_height: text::LineHeight::Absolute(ITEM_H.into()),
                                font,
                                align_x: text::Alignment::Left,
                                align_y: iced::alignment::Vertical::Center,
                                shaping: text::Shaping::Advanced,
                                wrapping: text::Wrapping::None,
                            },
                            Point::new(
                                row_abs.x + CHECK_GUTTER + ITEM_TEXT_X,
                                row_abs.y + ITEM_H / 2.0,
                            ),
                            color,
                            row_abs,
                        );
                        if let Some(accel) = &item.accel {
                            renderer.fill_text(
                                text::Text {
                                    content: accel.clone(),
                                    bounds: Size::new(row_abs.width - CHECK_GUTTER, ITEM_H),
                                    size: TEXT_SIZE.into(),
                                    line_height: text::LineHeight::Absolute(ITEM_H.into()),
                                    font,
                                    align_x: text::Alignment::Right,
                                    align_y: iced::alignment::Vertical::Center,
                                    shaping: text::Shaping::Advanced,
                                    wrapping: text::Wrapping::None,
                                },
                                Point::new(
                                    row_abs.x + row_abs.width - CHECK_GUTTER,
                                    row_abs.y + ITEM_H / 2.0,
                                ),
                                if item.enabled {
                                    theme::ACCEL_TEXT
                                } else {
                                    theme::TEXT_DISABLED
                                },
                                row_abs,
                            );
                        }
                    }
                    Node::Sub { title, .. } => {
                        // Строка-подменю: текст + ▸ (всегда активна).
                        renderer.fill_text(
                            text::Text {
                                content: title.clone(),
                                bounds: Size::new(row_abs.width, ITEM_H),
                                size: TEXT_SIZE.into(),
                                line_height: text::LineHeight::Absolute(ITEM_H.into()),
                                font,
                                align_x: text::Alignment::Left,
                                align_y: iced::alignment::Vertical::Center,
                                shaping: text::Shaping::Advanced,
                                wrapping: text::Wrapping::None,
                            },
                            Point::new(
                                row_abs.x + CHECK_GUTTER + ITEM_TEXT_X,
                                row_abs.y + ITEM_H / 2.0,
                            ),
                            theme::TEXT,
                            row_abs,
                        );
                    }
                    Node::Sep => {}
                }
                // Стрелка ▸ — у строк-подменю.
                if geom.has_sub[j] {
                    renderer.fill_text(
                        text::Text {
                            content: "\u{25B6}".into(),
                            bounds: Size::new(SUB_ARROW_W, ITEM_H),
                            size: TEXT_SIZE.into(),
                            line_height: text::LineHeight::Absolute(ITEM_H.into()),
                            font,
                            align_x: text::Alignment::Center,
                            align_y: iced::alignment::Vertical::Center,
                            shaping: text::Shaping::Basic,
                            wrapping: text::Wrapping::None,
                        },
                        Point::new(
                            row_abs.x + row_abs.width - SUB_ARROW_W / 2.0,
                            row_abs.y + ITEM_H / 2.0,
                        ),
                        theme::TEXT,
                        row_abs,
                    );
                }
            }
        }
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let font = renderer.default_font();
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                // Hover по заголовкам главного меню переключает открытое
                // меню (Win32 menu tracking; оверлей перекрывает заголовки,
                // поэтому обрабатывается здесь, а не в Widget::update).
                if self.state.context.is_none() {
                    for i in 0..self.menus.len() {
                        if let Some(rect) = self.title_rect(i)
                            && cursor.is_over(rect)
                        {
                            if self.state.open_root != Some(i) {
                                self.state.open_root = Some(i);
                                self.state.open_subs.clear();
                                self.state.hover.clear();
                                shell.capture_event();
                                shell.request_redraw();
                            }
                            return;
                        }
                    }
                }
                // (hover, hit=(level, j, has_sub)) считаем при живых geoms,
                // мутируем state после их drop (borrowck).
                let mut hover: Vec<usize> = Vec::new();
                let mut hit: Option<(usize, usize, bool)> = None;
                {
                    let geoms = self.panels(renderer, font, layout.bounds().size());
                    for (level, geom) in geoms.iter().enumerate() {
                        for (j, row) in geom.rows.iter().enumerate() {
                            if geom.is_sep(j) {
                                continue;
                            }
                            let row_abs = Rectangle::new(
                                Point::new(row.x + geom.rect.x, row.y + geom.rect.y),
                                row.size(),
                            );
                            if cursor.is_over(row_abs) {
                                hover = self.row_path(level, j);
                                hit = Some((level, j, geom.has_sub[j]));
                            }
                        }
                    }
                }
                if hit.is_none() {
                    hover.clear();
                }
                if hover != self.state.hover {
                    self.state.hover = hover.clone();
                    // Открытие/закрытие подменю при наведении (Win32).
                    if let Some((level, j, has_sub)) = hit {
                        self.state.open_subs.truncate(level);
                        if has_sub {
                            self.state.open_subs.push(j);
                        }
                    }
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                // Клик по заголовкам (оверлей перекрывает и их).
                if self.state.context.is_none() {
                    for i in 0..self.menus.len() {
                        if let Some(rect) = self.title_rect(i)
                            && cursor.is_over(rect)
                        {
                            {
                                if self.state.open_root == Some(i) {
                                    self.state.close();
                                } else {
                                    self.state.open_root = Some(i);
                                    self.state.open_subs.clear();
                                    self.state.hover.clear();
                                }
                                shell.capture_event();
                                shell.request_redraw();
                                return;
                            }
                        }
                    }
                }
                enum Act {
                    Sub(usize, usize),
                    Run(Cmd),
                    Grayed,
                    Hit,
                    Miss,
                }
                let mut act = Act::Miss;
                {
                    let geoms = self.panels(renderer, font, layout.bounds().size());
                    'scan: for (level, geom) in geoms.iter().enumerate() {
                        for (j, row) in geom.rows.iter().enumerate() {
                            if geom.is_sep(j) {
                                continue;
                            }
                            let row_abs = Rectangle::new(
                                Point::new(row.x + geom.rect.x, row.y + geom.rect.y),
                                row.size(),
                            );
                            if !cursor.is_over(row_abs) {
                                continue;
                            }
                            if geom.has_sub[j] {
                                act = Act::Sub(level, j);
                                break 'scan;
                            }
                            act = match geom.item(j) {
                                // MF_GRAYED: клик по серому пункту не закрывает
                                // меню и не выполняется (Win32).
                                Some(item) if !item.enabled => Act::Grayed,
                                Some(item) => Act::Run(item.cmd),
                                None => Act::Hit,
                            };
                            break 'scan;
                        }
                    }
                }
                match act {
                    Act::Sub(level, j) => {
                        self.state.open_subs.truncate(level);
                        self.state.open_subs.push(j);
                        self.state.hover = self.row_path(level, j);
                        shell.request_redraw();
                    }
                    Act::Run(cmd) => {
                        shell.publish((self.on_command)(cmd));
                        if self.state.context.is_some() {
                            shell.publish((self.on_command)(Cmd::Dismiss));
                        }
                        self.state.close();
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Act::Grayed => {
                        shell.capture_event();
                    }
                    Act::Hit => {}
                    // Клик вне панелей — закрытие (модальность Win32-меню).
                    Act::Miss => {
                        if self.state.context.is_some() {
                            shell.publish((self.on_command)(Cmd::Dismiss));
                        }
                        self.state.close();
                        shell.capture_event();
                        shell.request_redraw();
                    }
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(key::Named::Escape),
                ..
            }) => {
                if self.state.context.is_some() {
                    shell.publish((self.on_command)(Cmd::Dismiss));
                }
                self.state.close();
                shell.capture_event();
                shell.request_redraw();
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        mouse::Interaction::None
    }
}
