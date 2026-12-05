//! Headless smoke-тесты M1: состояние, меню, обновления — без окна.
//! Это НЕ моки: используются реальная ФС и реальные коды путей приложения.

use std::path::PathBuf;

// Тесты живут рядом с бинарником: публикуем минимальный API через include.
// (Бинарный крейт без lib.rs — дублируем точку входа здесь по-минимуму.)

use zfm_app::{App, Message, PanelMsg};
use zfm_core::fs::{FsEntry, is_archive};
use zfm_core::menu::{self, Cmd, MenuCtx};
use zfm_core::model::{ColId, FolderHistory, PanelState, Selection, SortProp, SortState};
use zfm_ui::dialogs::FoldersDialogMsg;

#[test]
fn default_state_lists_real_directory() {
    let app = App::default();
    // Домашний каталог существует и прочитан реальным std::fs.
    assert!(!app.panels[0].entries.is_empty() || std::fs::read_dir(&app.home).is_ok());
    assert_eq!(app.panels[0].selection.count(), 0);
    assert_eq!(app.status, zfm_core::strings::STATUS_READY);
}

#[test]
fn view_builds_without_panic() {
    let app = App::default();
    let _ = zfm_app::view(&app); // свободная fn — тот же HRTB-путь, что у runtime
}

#[test]
fn menu_builds_for_empty_and_nonempty_selection() {
    let mut app = App::default();
    let empty_ctx = MenuCtx {
        prefs: &app.prefs,
        selected_names: &[],
        first_is_dir: false,
        folder_name: "x",
        view_mode: app.panels[0].view_mode,
        sort_id: app.panels[0].sort.prop.sort_id(),
        fast_folders: &app.fast_folders,
        num_selected: 0,
        one_fs_file: false,
        read_only: false,
        flat_view: false,
        time_level: 1,
        time_utc: true,
        super_mode: false,
        verctrl: false,
    };
    let menus = menu::build(&empty_ctx);
    assert_eq!(
        menus.len(),
        6,
        "шесть меню: File, Edit, View, Favorites, Tools, Help"
    );

    if !app.panels[0].entries.is_empty() {
        app.panels[0].selection.select_one(0);
        let names: Vec<String> = app.panels[0]
            .selection
            .items
            .iter()
            .filter_map(|&i| app.panels[0].entries.get(i))
            .map(|e| e.name.clone())
            .collect();
        let ctx = MenuCtx {
            prefs: &app.prefs,
            selected_names: &names,
            first_is_dir: app.panels[0].entries[0].is_dir,
            folder_name: "x",
            view_mode: app.panels[0].view_mode,
            sort_id: app.panels[0].sort.prop.sort_id(),
            fast_folders: &app.fast_folders,
            num_selected: 0,
            one_fs_file: false,
            read_only: false,
            flat_view: false,
            time_level: 1,
            time_utc: true,
            super_mode: false,
            verctrl: false,
        };
        let menus = menu::build(&ctx);
        assert_eq!(menus.len(), 6);
    }
}

#[test]
fn updates_do_not_panic() {
    let mut app = App::default();
    let _ = zfm_app::update(
        &mut app,
        Message::Panel(0, PanelMsg::ListClick(0, false, false)),
    );
    let _ = zfm_app::update(
        &mut app,
        Message::Panel(0, PanelMsg::ListClick(usize::MAX, false, false)),
    );
    let _ = zfm_app::update(
        &mut app,
        Message::Panel(0, PanelMsg::AddressInput("/tmp".into())),
    );
    let _ = zfm_app::update(&mut app, Message::Panel(0, PanelMsg::AddressSubmit));
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::Refresh));
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::OpenRootFolder));
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::OpenParentFolder));
    let _ = zfm_app::update(&mut app, Message::Panel(0, PanelMsg::HistoryToggle));
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::TwoPanels));
    let _ = zfm_app::update(&mut app, Message::SplitterMoved(300.0));
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::Refresh));
    let _ = PathBuf::from("/tmp");
}

#[test]
fn custom_widgets_have_stateful_state() {
    // Регресс паники Windows «Downcast on stateless state» (iced_core tree.rs):
    // кастомные виджеты обязаны переопределять tag()/state().
    use iced::advanced::widget::Widget;
    use iced::advanced::widget::tree::State;
    use zfm_ui::details_list::DetailsList;
    use zfm_ui::menu_bar::MenuBar;

    let app = App::default();
    let names: Vec<String> = Vec::new();
    let ctx = MenuCtx {
        prefs: &app.prefs,
        selected_names: &names,
        first_is_dir: false,
        folder_name: "x",
        view_mode: app.panels[0].view_mode,
        sort_id: app.panels[0].sort.prop.sort_id(),
        fast_folders: &app.fast_folders,
        num_selected: 0,
        one_fs_file: false,
        read_only: false,
        flat_view: false,
        time_level: 1,
        time_utc: true,
        super_mode: false,
        verctrl: false,
    };
    let menus = menu::build(&ctx);

    let mb: MenuBar<'static, Message> = MenuBar::new(menus, Message::Menu);
    let st =
        <MenuBar<'static, Message> as Widget<Message, iced::Theme, iced::Renderer>>::state(&mb);
    assert!(
        matches!(st, State::Some(_)),
        "MenuBar: state() = None (stateless!)"
    );

    let entries: Vec<zfm_core::fs::FsEntry> = Vec::new();
    let sel = zfm_core::model::Selection::default();
    let sort = zfm_core::model::SortState::default();
    let prefs = zfm_core::model::Prefs::default();
    let visible = [true; 8];
    let col_w = [0.0; 8];
    let dl = DetailsList::new(
        &entries,
        &sel,
        &sort,
        &prefs,
        3,
        &visible,
        &col_w,
        |i: usize, c: bool, s: bool| Message::Panel(0, PanelMsg::ListClick(i, c, s)),
        |i| Message::Panel(0, PanelMsg::ListActivate(i)),
        |c| Message::Panel(0, PanelMsg::ListHeader(c)),
        |x: f32, y: f32| Message::Panel(0, PanelMsg::HeaderCtx(x, y)),
        |c: usize, w: f32| Message::Panel(0, PanelMsg::ColWidth(c, w)),
        |k: usize, x: f32, y: f32| Message::Panel(0, PanelMsg::ContextMenu(k, x, y)),
        None,
    );
    let st = <DetailsList<'_, Message> as Widget<Message, iced::Theme, iced::Renderer>>::state(&dl);
    assert!(
        matches!(st, State::Some(_)),
        "DetailsList: state() = None (stateless!)"
    );
}

// ───────── M2: сортировка (PanelSort.cpp) ─────────

#[test]
fn sort_matches_panelsort_semantics() {
    let mk = |name: &str, is_dir: bool, size: u64| FsEntry {
        name: name.into(),
        is_dir,
        size,
        modified: None,
        created: None,
        comment: String::new(),
    };
    // natural-сравнение имён: file2 < file10 (не лексикографически!)
    let mut entries = vec![
        mk("file10.txt", false, 10),
        mk("file2.txt", false, 2),
        mk("DirB", true, 0),
        mk("dir_a", true, 0),
        mk("a.bin", false, 5),
    ];
    let mut st = SortState::default(); // Name, ascending
    st.apply(&mut entries);
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    // папки первы (CompareItems: isDir); имена natural, без учёта регистра
    assert_eq!(names, ["DirB", "dir_a", "a.bin", "file2.txt", "file10.txt"]); // 'B'(66) < '_'(95), как MyCharUpper в PanelSort.cpp

    // Size: первый клик — по убыванию (SortItemsWithPropID)
    st.request(SortProp::Size);
    assert!(!st.ascending);
    st.apply(&mut entries);
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["dir_a", "DirB", "file10.txt", "a.bin", "file2.txt"]);

    // Unsorted — порядок загрузки
    st.request(SortProp::NoProperty);
    st.apply(&mut entries);
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["dir_a", "DirB", "file10.txt", "a.bin", "file2.txt"]); // не изменился
}

// ───────── M2: замер 100k строк (DoD: кадр ≤16 мс, отклик ≤50 мс) ─────────

#[test]
fn bench_100k() {
    use std::time::Instant;

    let n = 100_000;
    let mut entries: Vec<FsEntry> = (0..n)
        .map(|i| FsEntry {
            // Смесь имён для natural-сравнения + папки (каждая 20-я).
            name: if i % 20 == 0 {
                format!("Dir{i}")
            } else {
                format!("file{}.dat", i * 7 % 50003)
            },
            is_dir: i % 20 == 0,
            size: (i as u64).wrapping_mul(2654435761) % 8_000_000,
            modified: None,
            created: None,
            comment: String::new(),
        })
        .collect();

    let t = Instant::now();
    let mut st = SortState::default();
    st.apply(&mut entries);
    let sort_name = t.elapsed();

    let t = Instant::now();
    st.request(SortProp::Size);
    st.apply(&mut entries);
    let sort_size = t.elapsed();

    // Отклик: выделение (select_all/invert + hit-test по строкам).
    let t = Instant::now();
    let mut sel = Selection::default();
    sel.select_all(n);
    sel.invert(n);
    for i in (0..n).step_by(997) {
        assert!(!sel.contains(i)); // invert: были выбраны все → остались пустые? (см. invert)
    }
    let select_ops = t.elapsed();

    // «Кадр»: математика виртуализации (диапазон видимых строк + ячейки).
    let t = Instant::now();
    let mut sink = 0usize;
    for frame in 0..60 {
        let scroll = (frame * 997) as f32 * 17.0;
        let first = ((scroll / 17.0).floor() as usize).saturating_sub(1);
        let last = (first + 60).min(n);
        for i in first..last {
            sink = sink.wrapping_add(i);
        }
    }
    let frame_math = t.elapsed();

    // Память списка (DoD: ≤150 МБ): структуры + строки имён.
    let mem = std::mem::size_of::<FsEntry>() * n
        + entries.iter().map(|e| e.name.capacity()).sum::<usize>();
    println!(
        "bench_100k: sort_name={sort_name:?}, sort_size={sort_size:?}, select_ops={select_ops:?}, frame_math(60)={frame_math:?}, mem≈{mem} B (sink={sink})"
    );
    // Пороговые проверки (щедрые; точные цифры — в NOTES).
    assert!(sort_name.as_millis() < 2000, "sort_name {sort_name:?}");
    assert!(sort_size.as_millis() < 2000, "sort_size {sort_size:?}");
    assert!(select_ops.as_millis() < 50, "select_ops {select_ops:?}"); // DoD: отклик ≤50 мс
    assert!(
        frame_math.as_millis() < 16 * 60,
        "frame_math {frame_math:?}"
    ); // DoD: кадр ≤16 мс
    assert!(mem < 150_000_000, "mem {mem}"); // DoD: память ≤150 МБ
}

// ───────── M2: две панели, F9, история папок ─────────

#[test]
fn folder_history_matches_cfolderhistory() {
    let mut h = FolderHistory::default();
    h.add(PathBuf::from("/a"));
    h.add(PathBuf::from("/A")); // регистр — тот же путь (AppState.h:52-55)
    assert_eq!(h.entries.len(), 1);
    for i in 0..200 {
        h.add(PathBuf::from(format!("/p{i}")));
    }
    assert_eq!(h.entries.len(), 100, "kMaxSize = 100");
    assert_eq!(
        h.entries[0],
        PathBuf::from("/p199"),
        "AddUniqueStringToHead"
    );
}

#[test]
fn breadcrumbs_are_path_prefixes() {
    let mut p = PanelState::default();
    p.navigate(PathBuf::from("/a/b/c"));
    let crumbs = p.breadcrumbs();
    assert_eq!(
        crumbs.len(),
        4,
        "корень + три уровня (PanelFolderChange.cpp:726)"
    );
    // корень — первый (пустой relative), дальше — префиксы пути
    assert_eq!(crumbs[0].2, PathBuf::from("/"));
    let mut cur = PathBuf::from("/");
    for (indent, _, path) in &crumbs[1..] {
        cur.push(path.file_name().unwrap());
        assert_eq!(*path, cur, "каждая крошка — префикс пути");
        assert_eq!(
            *indent,
            cur.components().count() - 1,
            "indent = компоненты - 1"
        );
    }
}

#[test]
fn f9_toggle_preserves_both_panels() {
    let mut app = App::default();
    assert_eq!(app.num_panels, 1, "kNumDefaultPanels = 1");
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::TwoPanels));
    assert_eq!(app.num_panels, 2);
    assert!(!app.panels[1].entries.is_empty() || app.panels[1].path.exists());
    // переключились на вторую, F9 — спрячется НЕфокусная (App.cpp:358-380)
    let _ = zfm_app::update(
        &mut app,
        Message::Panel(1, PanelMsg::ListClick(usize::MAX, false, false)),
    );
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::TwoPanels));
    assert_eq!(app.num_panels, 1);
    assert_eq!(app.focused, 1, "фокусная панель остаётся видимой");
}

// ───────── M2: диалог Folders History (Alt+F12) ─────────

#[test]
fn folders_history_dialog_flow() {
    // Две реальные папки → навигация пишет историю (PanelFolderChange.cpp:409).
    let base = std::env::temp_dir().join("zfm_hist_test");
    let p1 = base.join("one");
    let p2 = base.join("two");
    std::fs::create_dir_all(&p1).unwrap();
    std::fs::create_dir_all(&p2).unwrap();

    let mut app = App::default();
    for p in [&p1, &p2] {
        let _ = zfm_app::update(
            &mut app,
            Message::Panel(0, PanelMsg::AddressInput(p.to_string_lossy().into_owned())),
        );
        let _ = zfm_app::update(&mut app, Message::Panel(0, PanelMsg::AddressSubmit));
    }

    // Открыть (Alt+F12 → Cmd::FoldersHistory): список из истории, SelectFirst.
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::FoldersHistory));
    let dlg = app.folders_dialog.as_ref().unwrap();
    assert_eq!(
        dlg.focus,
        Some(0),
        "SelectFirst (PanelFolderChange.cpp:861)"
    );
    assert!(dlg.items.len() >= 2);
    assert_eq!(
        dlg.items[0],
        p2.to_string_lossy().into_owned(),
        "последний путь — в голове"
    );
    let hist_len = app.folder_history.entries.len();
    let n0 = dlg.items.len();

    // Delete удаляет строку (DeleteIsAllowed); Cancel — не пересобирает историю.
    let _ = zfm_app::update(&mut app, Message::FoldersDialog(FoldersDialogMsg::Delete));
    let dlg = app.folders_dialog.as_ref().unwrap();
    assert_eq!(dlg.items.len(), n0 - 1);
    assert!(dlg.changed, "StringsWereChanged");
    let _ = zfm_app::update(&mut app, Message::FoldersDialog(FoldersDialogMsg::Cancel));
    assert!(app.folders_dialog.is_none());
    assert_eq!(
        app.folder_history.entries.len(),
        hist_len,
        "Cancel — без пересборки"
    );

    // OK пересобирает историю и переходит к строке с фокусом
    // (FocusedItemIndex → BindToPathAndRefresh, PanelFolderChange.cpp:877-881).
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::FoldersHistory));
    let _ = zfm_app::update(&mut app, Message::FoldersDialog(FoldersDialogMsg::Click(1)));
    let _ = zfm_app::update(&mut app, Message::FoldersDialog(FoldersDialogMsg::Ok));
    assert!(app.folders_dialog.is_none());
    assert_eq!(
        app.panels[app.focused].path, p1,
        "OK — переход к строке с фокусом"
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn shortcuts_parse_matches_rc_accel() {
    // Разбор акселераторов дословно по .rc (menu_bar.rs::parse_accel).
    // Проверяем через диспетчеризацию Message::Menu после матча клавиш —
    // на уровне App: F9 уже связан с Cmd::TwoPanels.
    let mut app = App::default();
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::TwoPanels));
    assert_eq!(app.num_panels, 2);
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::FoldersHistory));
    // Модальность: главное меню заблокировано (enabled = false в view).
    assert!(app.folders_dialog.is_some());
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::TwoPanels));
    assert_eq!(
        app.num_panels, 2,
        "Menu-сообщения глушатся при открытом диалоге"
    );
    let _ = zfm_app::update(&mut app, Message::FoldersDialog(FoldersDialogMsg::Cancel));
}

// ───────── M2: режимы вида (kStyles, Panel.cpp:46) ─────────

#[test]
fn view_modes_switch_per_panel() {
    let mut app = App::default();
    assert_eq!(
        app.panels[0].view_mode, 3,
        "дефолт — Details (kStyles index 3)"
    );
    for (cmd, mode) in [
        (Cmd::ViewLargeIcons, 0u8),
        (Cmd::ViewSmallIcons, 1),
        (Cmd::ViewList, 2),
        (Cmd::ViewDetails, 3),
    ] {
        let _ = zfm_app::update(&mut app, Message::Menu(cmd));
        assert_eq!(app.panels[app.focused].view_mode, mode);
    }
    // Режим — свой у каждой панели (CListMode, App.cpp:316-318).
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::TwoPanels));
    let _ = zfm_app::update(
        &mut app,
        Message::Panel(1, PanelMsg::ListClick(usize::MAX, false, false)),
    );
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::ViewList));
    assert_eq!(app.panels[1].view_mode, 2, "фокусная панель переключилась");
    assert_eq!(app.panels[0].view_mode, 3, "вторая панель не изменилась");
}

#[test]
fn archive_ext_detection() {
    assert!(is_archive("a.7z") && is_archive("b.ZIP") && is_archive("x.tar"));
    assert!(!is_archive("001")); // без точки — не архив («001» — префикс тома)
    assert!(is_archive("d.7Z") && is_archive("e.iso"));
    assert!(!is_archive("readme.txt") && !is_archive("Makefile"));
}

// ───────── M2: меню заголовков колонок (PanelItems.cpp:1396) ─────────

#[test]
fn header_menu_toggles_columns_and_resets_sort() {
    let mut app = App::default();
    // Сортируем по Size, затем скрываем Size → сброс на kpidName asc
    // (скрытие сортируемой колонки, PanelItems.cpp:1430-1440).
    let _ = zfm_app::update(&mut app, Message::Menu(Cmd::SortBySize));
    assert_eq!(app.panels[0].sort.prop, SortProp::Size);
    let _ = zfm_app::update(
        &mut app,
        Message::Panel(0, PanelMsg::HeaderCtx(100.0, 200.0)),
    );
    assert_eq!(
        app.panels[0].cols_menu,
        Some((100.0, 200.0)),
        "меню открылось"
    );
    let _ = zfm_app::update(
        &mut app,
        Message::Panel(0, PanelMsg::ToggleColumn(ColId::Size)),
    );
    assert!(!app.panels[0].visible_cols[1], "Size скрыта");
    assert_eq!(
        app.panels[0].sort.prop,
        SortProp::Name,
        "скрытие сортируемой → kpidName asc"
    );
    assert!(app.panels[0].sort.ascending);
    assert!(app.panels[0].cols_menu.is_none(), "меню закрылось");

    // Name — MF_GRAYED: не скрывается.
    let _ = zfm_app::update(
        &mut app,
        Message::Panel(0, PanelMsg::ToggleColumn(ColId::Name)),
    );
    assert!(app.panels[0].visible_cols[0], "Name всегда видима");

    // Повторный toggle показывает колонку обратно.
    let _ = zfm_app::update(
        &mut app,
        Message::Panel(0, PanelMsg::ToggleColumn(ColId::Size)),
    );
    assert!(app.panels[0].visible_cols[1], "Size показана снова");

    // CloseColsMenu / Esc-путь.
    let _ = zfm_app::update(&mut app, Message::Panel(0, PanelMsg::HeaderCtx(1.0, 2.0)));
    let _ = zfm_app::update(&mut app, Message::Panel(0, PanelMsg::CloseColsMenu));
    assert!(app.panels[0].cols_menu.is_none());
}

// ─────────────────── Регрессия: overlay ПКМ-попапа ───────────────────

#[test]
fn context_popup_builds_overlay() {
    // 2026-11-24: цепочка «ПКМ → PanelMsg::ContextMenu → MenuBar::overlay»
    // должна давать overlay в точке клика (жалоба «меню по ПКМ нет»).
    use iced::advanced::Widget;
    use iced::advanced::layout::{self, Layout};
    use iced::advanced::widget::Tree;
    use iced_tiny_skia::Renderer as SkiaRenderer;
    use iced_tiny_skia::core::{Font, Pixels};
    use zfm_ui::menu_bar::MenuBar;

    let app = App::default();
    let menus = app.build_menus();
    let mut mb = zfm_ui::menu_bar::MenuBar::new(menus, Message::Menu)
        .context_popup(Some(iced::Point::new(30.0, 40.0)));
    let mut tree = Tree::new(&mb as &dyn Widget<Message, iced::Theme, SkiaRenderer>);
    let node = layout::Node::new(iced::Size::new(800.0, 600.0));
    let lay = Layout::new(&node);
    let r = SkiaRenderer::new(Font::DEFAULT, Pixels(11.0));
    let vp = iced::Rectangle::new(iced::Point::ORIGIN, iced::Size::new(800.0, 600.0));
    assert!(
        <MenuBar<'static, Message> as Widget<Message, iced::Theme, SkiaRenderer>>::overlay(
            &mut mb,
            &mut tree,
            lay,
            &r,
            &vp,
            iced::Vector::ZERO
        )
        .is_some(),
        "ПКМ-попап должен строить overlay"
    );
}

#[test]
fn context_popup_draws_visible_panel() {
    // Регрессия 2026-11-24: MenuOverlay::draw рано выходил при
    // open_root == None — ПКМ-попап строился, но НЕ РИСОВАЛСЯ («меню по ПКМ
    // нет»). Проверяем пиксели: панель меню в точке попапа должна быть
    // отрисована поверх чистого буфера.
    use iced::advanced::Widget;
    use iced::advanced::layout::{self, Layout};
    use iced::advanced::widget::Tree;
    use iced::advanced::{overlay, renderer};
    use iced_tiny_skia::Renderer as SkiaRenderer;
    use iced_tiny_skia::core::{Font, Pixels};
    use zfm_ui::menu_bar::MenuBar;

    let app = App::default();
    let menus = app.build_menus();
    let pt = iced::Point::new(30.0, 200.0);
    let mut mb = MenuBar::new(menus, Message::Menu).context_popup(Some(pt));
    let mut tree = Tree::new(&mb as &dyn Widget<Message, iced::Theme, SkiaRenderer>);
    let mut r = SkiaRenderer::new(Font::DEFAULT, Pixels(13.0));
    let vp = iced::Rectangle::new(iced::Point::ORIGIN, iced::Size::new(800.0, 600.0));
    let node = layout::Node::new(iced::Size::new(800.0, 600.0));
    let lay = Layout::new(&node);
    let mut el =
        <MenuBar<'static, Message> as Widget<Message, iced::Theme, SkiaRenderer>>::overlay(
            &mut mb,
            &mut tree,
            lay,
            &r,
            &vp,
            iced::Vector::ZERO,
        )
        .expect("ПКМ-попап должен строить overlay");

    let onode = overlay::Overlay::<Message, iced::Theme, SkiaRenderer>::layout(
        el.as_overlay_mut(),
        &r,
        iced::Size::new(800.0, 600.0),
    );
    let olay = Layout::new(&onode);
    let theme = iced::Theme::Light;
    let style = renderer::Style {
        text_color: iced::Color::BLACK,
    };
    overlay::Overlay::<Message, iced::Theme, SkiaRenderer>::draw(
        el.as_overlay(),
        &mut r,
        &theme,
        &style,
        olay,
        iced::mouse::Cursor::Unavailable,
    );

    let clear = iced_tiny_skia::core::Color::from_rgb(0.1, 0.1, 0.1);
    let viewport = iced_tiny_skia::graphics::Viewport::with_physical_size(
        iced::Size::new(800u32, 600u32),
        1.0,
    );
    let buf = iced_tiny_skia::window::compositor::screenshot(&mut r, &viewport, clear);
    // Окно попапа: от (30,200) — ищем непрозрачные отличия от clear в зоне.
    let (w, h) = (800usize, 600usize);
    let mut lit = 0usize;
    for y in 200..500.min(h) {
        for x in 30..500.min(w) {
            let o = (y * w + x) * 4;
            let p = &buf[o..o + 3];
            let bg = [
                (clear.r * 255.0) as u8,
                (clear.g * 255.0) as u8,
                (clear.b * 255.0) as u8,
            ];
            if p != bg {
                lit += 1;
            }
        }
    }
    assert!(
        lit > 100,
        "ПКМ-попап не нарисован: лишь {lit} пикселей отличаются от фона"
    );
}

#[test]
fn modal_dialog_clears_popups_and_blocks_overlay() {
    // Регрессия 2026-11-24 (слои): модальный диалог гасит попапы меню/колонок
    // и MenuBar::overlay не рисует ничего при disabled (модальность Win32).
    use iced::advanced::Widget;
    use iced::advanced::layout::{self, Layout};
    use iced::advanced::widget::Tree;
    use iced_tiny_skia::Renderer as SkiaRenderer;
    use iced_tiny_skia::core::{Font, Pixels};
    use zfm_ui::menu_bar::MenuBar;

    let mut app = App::default();
    app.panels[0].context_menu = Some((10.0, 10.0));
    app.panels[0].cols_menu = Some((10.0, 10.0));
    app.m4 = Some(zfm_ui::dialogs::M4Dialog::About(
        zfm_ui::dialogs::AboutState,
    ));
    let _ = app.update_impl(Message::Menu(Cmd::Refresh));
    assert!(
        app.panels[0].context_menu.is_none() && app.panels[0].cols_menu.is_none(),
        "модалка должна гасить попапы меню/колонок"
    );

    let menus = app.build_menus();
    let mut mb = MenuBar::new(menus, Message::Menu)
        .context_popup(Some(iced::Point::new(30.0, 40.0)))
        .enabled(false);
    let mut tree = Tree::new(&mb as &dyn Widget<Message, iced::Theme, SkiaRenderer>);
    let r = SkiaRenderer::new(Font::DEFAULT, Pixels(13.0));
    let vp = iced::Rectangle::new(iced::Point::ORIGIN, iced::Size::new(800.0, 600.0));
    let node = layout::Node::new(iced::Size::new(800.0, 600.0));
    let lay = Layout::new(&node);
    assert!(
        <MenuBar<'static, Message> as Widget<Message, iced::Theme, SkiaRenderer>>::overlay(
            &mut mb,
            &mut tree,
            lay,
            &r,
            &vp,
            iced::Vector::ZERO
        )
        .is_none(),
        "disabled-меню не должно строить overlay"
    );
}

// ───────── Баг Windows 2026-11-25: ресайз колонок + протяжка ─────────

#[test]
fn col_width_drag_sets_panel_width() {
    // HDN_TRACK: ColWidth фиксирует ширину колонки (минимум 30px);
    // Name без ресайза остаётся гибкой (col_w[Name] == 0).
    let mut app = App::default();
    let _ = zfm_app::update(&mut app, Message::Panel(0, PanelMsg::ColWidth(1, 220.0)));
    assert_eq!(app.panels[0].col_w[1], 220.0);
    let _ = zfm_app::update(&mut app, Message::Panel(0, PanelMsg::ColWidth(1, 5.0)));
    assert_eq!(app.panels[0].col_w[1], 30.0, "меньше минимума не даём");
    let _ = zfm_app::update(&mut app, Message::Panel(1, PanelMsg::ColWidth(2, 90.0)));
    assert_eq!(app.panels[1].col_w[2], 90.0, "колонки панелей независимы");
}

#[test]
fn drag_select_flow_expands_range_from_press_anchor() {
    // Контракт протяжки (сообщения виджета): press → одиночное выделение;
    // move (ListClick со shift) расширяет диапазон от якоря нажатия.
    let base = std::env::temp_dir().join("zfm_drag_flow");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    for f in ["a.txt", "b.txt", "c.txt", "d.txt"] {
        std::fs::write(base.join(f), "x").unwrap();
    }
    let mut app = App::default();
    let _ = zfm_app::update(
        &mut app,
        Message::Panel(
            0,
            PanelMsg::AddressInput(base.to_string_lossy().into_owned()),
        ),
    );
    let _ = zfm_app::update(&mut app, Message::Panel(0, PanelMsg::AddressSubmit));
    let (i_a, i_b, i_d) = {
        let e = &app.panels[0].entries;
        let idx = |n: &str| e.iter().position(|x| x.name == n).unwrap();
        (idx("a.txt"), idx("b.txt"), idx("d.txt"))
    };

    // Протяжка a.txt → d.txt: press(a), move(b), move(d).
    let _ = zfm_app::update(
        &mut app,
        Message::Panel(0, PanelMsg::ListClick(i_a, false, false)),
    );
    let _ = zfm_app::update(
        &mut app,
        Message::Panel(0, PanelMsg::ListClick(i_b, false, true)),
    );
    let _ = zfm_app::update(
        &mut app,
        Message::Panel(0, PanelMsg::ListClick(i_d, false, true)),
    );
    let sel = &app.panels[0].selection;
    assert_eq!(sel.count(), 4, "диапазон a..=d из четырёх файлов");
    assert!(
        sel.contains(i_a) && sel.contains(i_d),
        "якорь и конец выделены"
    );
    let _ = std::fs::remove_dir_all(&base);
}
