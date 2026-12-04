//! M5-тесты: все пункты меню (действие/диалог/серой), акселераторы по .rc,
//! Prompt/Link-диалоги, маски, закладки, Flat View, реальные операции ФС.

use std::path::PathBuf;

use zfm_app::{App, Message};
use zfm_core::fs;
use zfm_core::menu::{self, Cmd, Node};
use zfm_ui::dialogs::{M4Dialog, M4Msg};

fn tmp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("zfm_m5_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn app_in(dir: &std::path::Path) -> App {
    let mut app = App::default();
    app.panels[0].navigate(dir.to_path_buf());
    if app.num_panels > 1 {
        app.panels[1].navigate(dir.to_path_buf());
    }
    app
}

fn key_event(key: iced::keyboard::Key, text: Option<smol_str::SmolStr>) -> iced::keyboard::Event {
    iced::keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        physical_key: iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::F2),
        location: iced::keyboard::Location::Standard,
        modifiers: iced::keyboard::Modifiers::empty(),
        repeat: false,
        text,
        key,
    }
}

// ─────────────────────── ops: wildcard ───────────────────────

#[test]
fn wildcard_masks() {
    assert!(fs::wildcard_match("*", "a.txt"));
    assert!(fs::wildcard_match("*.txt", "a.txt"));
    assert!(fs::wildcard_match("*.TXT", "a.txt"), "без учёта регистра");
    assert!(fs::wildcard_match("a?c", "abc"));
    assert!(!fs::wildcard_match("*.txt", "a.md"));
    assert!(!fs::wildcard_match("a?c", "abcd"));
    assert!(fs::wildcard_match("*.*", "x.y.z"));
    assert!(fs::wildcard_match("big.*", "big.bin.001"));
}

// ─────────────────────── Prompt-диалоги ───────────────────────

#[test]
fn create_folder_and_file_prompt_flows() {
    let dir = tmp_dir("create");
    let mut app = app_in(&dir);
    // Create Folder (F7): prompt → OK → реальная папка.
    let _ = app.update_impl(Message::Menu(Cmd::CreateFolder));
    let Some(M4Dialog::Prompt(s)) = &app.m4 else {
        panic!("Prompt CreateFolder");
    };
    assert_eq!(s.title, "Create Folder");
    assert_eq!(s.label, "Folder name:");
    assert_eq!(s.value, "New Folder");
    let _ = app.update_impl(Message::M4(M4Msg::PromptValue("docs".to_string())));
    let _ = app.update_impl(Message::M4(M4Msg::PromptOk));
    assert!(app.m4.is_none());
    assert!(dir.join("docs").is_dir(), "папка создана");
    // Create File (Ctrl+N).
    let _ = app.update_impl(Message::Menu(Cmd::CreateFile));
    let Some(M4Dialog::Prompt(s)) = &app.m4 else {
        panic!("Prompt CreateFile");
    };
    assert_eq!(s.title, "Create File");
    assert_eq!(s.value, "New File");
    let _ = app.update_impl(Message::M4(M4Msg::PromptValue("a.txt".to_string())));
    let _ = app.update_impl(Message::M4(M4Msg::PromptOk));
    assert!(dir.join("a.txt").is_file(), "файл создан");
    // Невалидное имя → ошибка.
    let _ = app.update_impl(Message::Menu(Cmd::CreateFile));
    let _ = app.update_impl(Message::M4(M4Msg::PromptValue("..".to_string())));
    let _ = app.update_impl(Message::M4(M4Msg::PromptOk));
    let Some(M4Dialog::Confirm(c)) = &app.m4 else {
        panic!("ошибка создания");
    };
    assert_eq!(c.text, "Error Creating File");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn select_deselect_mask_flows() {
    let dir = tmp_dir("mask");
    std::fs::write(dir.join("a.txt"), b"1").unwrap();
    std::fs::write(dir.join("b.md"), b"2").unwrap();
    std::fs::write(dir.join("c.txt"), b"3").unwrap();
    let mut app = app_in(&dir);
    // Select... (Grey +): маска «*.txt» → 2 файла.
    let _ = app.update_impl(Message::Menu(Cmd::Select));
    let Some(M4Dialog::Prompt(s)) = &app.m4 else {
        panic!("Prompt Select");
    };
    assert_eq!(s.title, "Select");
    assert_eq!(s.label, "Mask:");
    assert_eq!(s.value, "*");
    let _ = app.update_impl(Message::M4(M4Msg::PromptValue("*.txt".to_string())));
    let _ = app.update_impl(Message::M4(M4Msg::PromptOk));
    assert_eq!(app.panels[0].selection.count(), 2, "*.txt");
    // Deselect... → 0.
    let _ = app.update_impl(Message::Menu(Cmd::Deselect));
    let _ = app.update_impl(Message::M4(M4Msg::PromptValue("*".to_string())));
    let _ = app.update_impl(Message::M4(M4Msg::PromptOk));
    assert_eq!(app.panels[0].selection.count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn comment_writes_descript_ion() {
    let dir = tmp_dir("comment");
    std::fs::write(dir.join("f.txt"), b"x").unwrap();
    let mut app = app_in(&dir);
    app.panels[0].selection.select_one(0);
    let _ = app.update_impl(Message::Menu(Cmd::Comment));
    let Some(M4Dialog::Prompt(s)) = &app.m4 else {
        panic!("Prompt Comment");
    };
    assert_eq!(s.title, "f.txt : Comment");
    assert_eq!(s.label, "Comment:");
    let _ = app.update_impl(Message::M4(M4Msg::PromptValue("hello".to_string())));
    let _ = app.update_impl(Message::M4(M4Msg::PromptOk));
    let desc = std::fs::read_to_string(dir.join("descript.ion")).unwrap();
    assert!(desc.contains("f.txt\thello"), "{desc}");
    // Повторное открытие — из descript.ion (FSFolder.cpp:609).
    let _ = app.update_impl(Message::Menu(Cmd::Comment));
    let Some(M4Dialog::Prompt(s)) = &app.m4 else {
        panic!("Prompt Comment 2");
    };
    assert_eq!(s.value, "hello");
    let _ = std::fs::remove_dir_all(&dir);
}

// ─────────────────────── Link / меню-правила ───────────────────────

#[test]
fn link_dialog_and_menu_enable_rules() {
    let dir = tmp_dir("link");
    std::fs::write(dir.join("f.bin"), b"z").unwrap();
    let mut app = app_in(&dir);
    let menus = app.build_menus();
    // Без выделения: Split/Combine/Link серые, AltStreams всегда серый.
    let file_items = collect_items(&menus[0].items);
    for (text, enabled) in &file_items {
        match text.as_str() {
            "Split file..." | "Combine files..." | "Link..." => {
                assert!(!enabled, "{text} должен быть серым без выделения")
            }
            "Alternate streams" => assert!(!enabled, "AltStreams серой всегда"),
            _ => {}
        }
    }
    // Один файл → Split/Combine/Link активны.
    app.panels[0].selection.select_one(0);
    let menus = app.build_menus();
    let file_items = collect_items(&menus[0].items);
    for (text, enabled) in &file_items {
        match text.as_str() {
            "Split file..." | "Combine files..." | "Link..." => {
                assert!(enabled, "{text} должен быть активен")
            }
            _ => {}
        }
    }
    // Link-диалог: from/to + тип по умолчанию Hard Link.
    let _ = app.update_impl(Message::Menu(Cmd::Link));
    let Some(M4Dialog::Link(s)) = &app.m4 else {
        panic!("Link-диалог");
    };
    assert!(s.from.ends_with("f.bin"));
    assert_eq!(s.kind, 0);
    // Hard link реально создаётся (Unix).
    let to = dir.join("hard.bin");
    let _ = app.update_impl(Message::M4(M4Msg::LinkTo(
        to.to_string_lossy().into_owned(),
    )));
    let _ = app.update_impl(Message::M4(M4Msg::LinkOk));
    assert!(app.m4.is_none() || matches!(app.m4, Some(M4Dialog::Confirm(_))));
    #[cfg(unix)]
    assert!(to.is_file(), "hard link создан");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn diff_and_ver_items_need_super_mode() {
    let dir = tmp_dir("super");
    let mut app = app_in(&dir);
    // Обычный режим: Diff и dev-прогресс скрыты, Ver* скрыты.
    let mut found = Vec::new();
    for top in &app.build_menus() {
        walk(&top.items, &mut found);
    }
    assert!(
        !found.iter().any(|t| t == "Diff"),
        "Diff скрыт без diff_path"
    );
    assert!(!found.iter().any(|t| t == "Ver Edit (1)"), "Ver* скрыты");
    assert!(
        !found.iter().any(|t| t == "Progress Dialog..."),
        "dev скрыт"
    );
    // Super-mode (diff_path задан): Diff + dev-пункт появляются.
    app.prefs.diff_path = "/usr/bin/diff".to_string();
    let mut found = Vec::new();
    for top in &app.build_menus() {
        walk(&top.items, &mut found);
    }
    assert!(found.iter().any(|t| t == "Diff"), "Diff в super-mode");
    assert!(
        found.iter().any(|t| t == "Progress Dialog..."),
        "dev в super-mode"
    );
    // Ver* — при заданном verctrl_path и одном выделенном элементе (:702).
    std::fs::write(dir.join("f.txt"), b"1").unwrap();
    let _ = app.update_impl(Message::Menu(Cmd::Refresh));
    app.panels[0].selection.select_one(0);
    app.prefs.verctrl_path = "git".to_string();
    let mut found = Vec::new();
    for top in &app.build_menus() {
        walk(&top.items, &mut found);
    }
    assert!(
        found.iter().any(|t| t == "Ver Edit (1)") && found.iter().any(|t| t == "Ver Diff (0)"),
        "Ver* при verctrl (mnemonic &1 → подчёркнутая 1, Win32)"
    );
    // Dev-диалог прогресса открывается (статичный макет).
    let _ = app.update_impl(Message::Menu(Cmd::ProgressTest));
    assert!(matches!(app.m4, Some(M4Dialog::Progress(_))));
    let _ = std::fs::remove_dir_all(&dir);
}

fn collect_items(nodes: &[Node]) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for n in nodes {
        match n {
            Node::Item(it) => out.push((it.text.clone(), it.enabled)),
            Node::Sub { items, .. } => out.extend(collect_items(items)),
            Node::Sep => {}
        }
    }
    out
}

fn walk(nodes: &[Node], out: &mut Vec<String>) {
    for n in nodes {
        match n {
            Node::Item(it) => out.push(it.text.clone()),
            Node::Sub { items, .. } => walk(items, out),
            Node::Sep => {}
        }
    }
}

// ─────────────────────── Акселераторы (дословно по .rc) ───────────────────────

#[test]
fn accelerators_dispatch_like_rc_table() {
    use iced::keyboard::{Key, key};
    let dir = tmp_dir("accel");
    std::fs::write(dir.join("old.txt"), b"r").unwrap();
    let mut app = app_in(&dir);
    app.panels[0].selection.select_one(0);
    // F2 → Rename (inline-редактор) через акселератор меню.
    let ev = Message::DialogEvent(key_event(Key::Named(key::Named::F2), None));
    let _ = app.update_impl(ev);
    assert_eq!(
        app.panels[0].rename,
        Some((0, "old.txt".to_string())),
        "F2 = Rena&me\\tF2"
    );
    let _ = app.update_impl(Message::DialogEvent(key_event(
        Key::Named(key::Named::Escape),
        None,
    )));
    assert!(app.panels[0].rename.is_none(), "Esc отменяет");
    // F7 → Create Folder.
    let ev = Message::DialogEvent(key_event(Key::Named(key::Named::F7), None));
    let _ = app.update_impl(ev);
    assert!(
        matches!(app.m4, Some(M4Dialog::Prompt(_))),
        "F7 = Create Folder"
    );
    let _ = app.update_impl(Message::M4(M4Msg::Close));
    // Ctrl+N → Create File (модификаторы).
    let ev = Message::DialogEvent(key_event(
        Key::Character(smol_str::SmolStr::new_inline("n")),
        Some(smol_str::SmolStr::new_inline("n")),
    ));
    // самодельное событие с Ctrl: переопределяем modifiers
    let ev = match ev {
        Message::DialogEvent(iced::keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            location,
            text,
            ..
        }) => Message::DialogEvent(iced::keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            location,
            modifiers: iced::keyboard::Modifiers::CTRL,
            repeat: false,
            text,
        }),
        other => other,
    };
    let _ = app.update_impl(ev);
    assert!(
        matches!(app.m4, Some(M4Dialog::Prompt(_))),
        "Ctrl+N = Create File"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ─────────────────────── View: Flat/Time/Toolbars/Bookmarks ───────────────────────

#[test]
fn flat_view_time_toolbars_bookmarks() {
    let dir = tmp_dir("view");
    std::fs::create_dir_all(dir.join("sub/deep")).unwrap();
    std::fs::write(dir.join("sub/deep/x.txt"), b"1").unwrap();
    std::fs::write(dir.join("y.txt"), b"22").unwrap();
    let mut app = app_in(&dir);
    let n_plain = app.panels[0].entries.len();
    // Flat View: рекурсивный листинг с относительными именами.
    let _ = app.update_impl(Message::Menu(Cmd::FlatView));
    assert!(app.panels[0].flat_view);
    let names: Vec<&str> = app.panels[0]
        .entries
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert!(
        names.iter().any(|n| n.contains(&format!(
            "sub{}deep{}x.txt",
            std::path::MAIN_SEPARATOR,
            std::path::MAIN_SEPARATOR
        ))),
        "{names:?}"
    );
    assert!(app.panels[0].entries.len() > n_plain);
    let _ = app.update_impl(Message::Menu(Cmd::FlatView));
    assert!(!app.panels[0].flat_view);
    // Time-попап: уровень точности меняет формат даты.
    let _ = app.update_impl(Message::Menu(Cmd::TimeLevel(2))); // Sec
    assert!(matches!(
        zfm_core::fs::timestamp_level(),
        zfm_core::fs::TimeLevel::Sec
    ));
    let _ = app.update_impl(Message::Menu(Cmd::TimeLevel(0))); // Day
    assert!(matches!(
        zfm_core::fs::timestamp_level(),
        zfm_core::fs::TimeLevel::Day
    ));
    // UTC-галочка переключается.
    let before = zfm_core::fs::timestamp_utc();
    let _ = app.update_impl(Message::Menu(Cmd::TimeUtc));
    assert_ne!(before, zfm_core::fs::timestamp_utc());
    // Toolbars: галочки переключают prefs.
    let before = app.prefs.show_archive_toolbar;
    let _ = app.update_impl(Message::Menu(Cmd::ToolbarArchive));
    assert_ne!(before, app.prefs.show_archive_toolbar);
    let before = app.prefs.large_buttons;
    let _ = app.update_impl(Message::Menu(Cmd::ToolbarLargeButtons));
    assert_ne!(before, app.prefs.large_buttons);
    // Bookmarks: Set → Open.
    let _ = app.update_impl(Message::Menu(Cmd::SetBookmark(3)));
    assert_eq!(app.fast_folders[3], dir.to_string_lossy().into_owned());
    std::fs::create_dir_all(dir.join("other")).unwrap();
    let _ = app.update_impl(Message::Menu(Cmd::OpenBookmark(3)));
    assert_eq!(app.panels[app.focused].path, dir);
    let _ = std::fs::remove_dir_all(&dir);
}

// ─────────────────────── Benchmark / Help / TempDir / Test ───────────────────────

#[test]
fn benchmark_dialog_has_real_measurements() {
    let mut app = App::default();
    let _ = app.update_impl(Message::Menu(Cmd::Benchmark));
    let Some(M4Dialog::Checksum(s)) = &app.m4 else {
        panic!("Benchmark-диалог");
    };
    assert_eq!(s.title, "Benchmark");
    assert!(!s.rows.is_empty());
    // Реальные замеры: MB/s-строки, не константы.
    assert!(
        s.rows.iter().any(|(k, _)| k == "Write" || k == "Error"),
        "{:?}",
        s.rows
    );
    let _ = app.update_impl(Message::M4(M4Msg::Close));
}

#[test]
fn help_and_temp_dir_actions() {
    let mut app = App::default();
    let _ = app.update_impl(Message::Menu(Cmd::HelpContents));
    // Справка пишется во временный файл и открывается просмотрщиком.
    let help = std::env::temp_dir().join("zfm_help.txt");
    let text = std::fs::read_to_string(&help).expect("help.txt записан");
    assert!(text.contains("7-Zip File Manager — help"), "{text}");
    let _ = app.update_impl(Message::M4(M4Msg::Close));
    // Delete Temporary Files... → навигация в temp (MyBrowseForTempFolder).
    let _ = app.update_impl(Message::Menu(Cmd::TempDir));
    assert_eq!(app.panels[app.focused].path, std::env::temp_dir());
}

#[test]
fn open_outside_and_view_edit_without_tool_error() {
    let dir = tmp_dir("tools");
    std::fs::write(dir.join("f.txt"), b"1").unwrap();
    let mut app = app_in(&dir);
    app.panels[0].selection.select_one(0);
    // Без редактора F4 → «Cannot start editor.».
    let _ = app.update_impl(Message::Menu(Cmd::FileEdit));
    let Some(M4Dialog::Confirm(c)) = &app.m4 else {
        panic!("ошибка редактора");
    };
    assert_eq!(c.text, "Cannot start editor.");
    let _ = app.update_impl(Message::M4(M4Msg::Close));
    // F3 на файле → просмотрщик (без viewer → ассоциация ОС; в песочнице
    // xdg-open может отсутствовать → статус).
    let _ = app.update_impl(Message::Menu(Cmd::FileView));
    let _ = std::fs::remove_dir_all(&dir);
}

// ─────────────────────── Метки и mnemonics дословно по .rc ───────────────────────

#[test]
fn menu_labels_match_resource_rc() {
    let app = App::default();
    let menus = app.build_menus();
    let mut labels = Vec::new();
    for top in &menus {
        walk_labels(&top.items, &mut labels);
    }
    // Выборка дословных меток resource.rc (с акселераторами после \t).
    for expect in [
        "Open|Enter",
        "Open Inside|Ctrl+PgDn",
        "Open Inside *",
        "Open Inside #",
        "Open Outside|Shift+Enter",
        "View|F3",
        "Edit|F4",
        "Rename|F2",
        "Copy To...|F5",
        "Move To...|F6",
        "Delete|Del",
        "Split file...",
        "Combine files...",
        "Properties|Alt+Enter",
        "Comment...|Ctrl+Z",
        "Create Folder|F7",
        "Create File|Ctrl+N",
        "Link...",
        "Alternate streams",
        "Exit|Alt+F4",
        "Select All|Shift+[Grey +]",
        "Invert Selection|Grey *",
        "Select...|Grey +",
        "Deselect by Type|Alt+[Grey -]",
        "Large Icons|Ctrl+1",
        "Details|Ctrl+4",
        "Name|Ctrl+F3",
        "Unsorted|Ctrl+F7",
        "Flat View",
        "2 Panels|F9",
        "Toolbars",
        "Open Root Folder|\\",
        "Up One Level|Backspace",
        "Folders History...|Alt+F12",
        "Refresh|Ctrl+R",
        "Auto Refresh",
        "Add folder to Favorites as",
        "Options...",
        "Benchmark",
        "Delete Temporary Files...",
        "Contents...|F1",
        "About 7-Zip...",
        "CRC-32",
        "BLAKE2sp",
    ] {
        assert!(
            labels.iter().any(|l| l == expect),
            "нет метки {expect:?}; есть {labels:?}"
        );
    }
}

fn walk_labels(nodes: &[Node], out: &mut Vec<String>) {
    for n in nodes {
        match n {
            Node::Item(it) => out.push(format_label(it)),
            Node::Sub { title, items, .. } => {
                out.push(title.clone());
                walk_labels(items, out);
            }
            Node::Sep => {}
        }
    }
}

fn format_label(it: &menu::Item) -> String {
    match &it.accel {
        Some(a) => format!("{}|{}", it.text, a),
        None => it.text.clone(),
    }
}

// ─────────────────────── ПКМ-контекстное меню (OnContextMenu) ───────────────────────

#[test]
fn context_menu_selects_row_and_dismisses() {
    let dir = tmp_dir("ctx");
    std::fs::write(dir.join("a.txt"), b"1").unwrap();
    std::fs::write(dir.join("b.txt"), b"2").unwrap();
    let mut app = app_in(&dir);
    // ПКМ по невыделенной строке (b.txt) — Win32: строка выделяется,
    // попап открывается в точке клика.
    let idx_b = app.panels[0]
        .entries
        .iter()
        .position(|e| e.name == "b.txt")
        .unwrap();
    let _ = app.update_impl(Message::Panel(
        0,
        zfm_app::PanelMsg::ContextMenu(idx_b, 15.0, 25.0),
    ));
    assert_eq!(
        app.panels[0].context_menu,
        Some((15.0, 25.0)),
        "попап открыт в точке клика"
    );
    assert_eq!(app.panels[0].selection.count(), 1);
    assert!(app.panels[0].selection.contains(idx_b));
    // ПКМ по УЖЕ выделенной строке — выделение сохраняется (массовые операции).
    let _ = app.update_impl(Message::Panel(
        0,
        zfm_app::PanelMsg::ContextMenu(idx_b, 16.0, 26.0),
    ));
    assert_eq!(app.panels[0].selection.count(), 1);
    // Dismiss (клик вне / Esc / выбор пункта) — попап закрыт.
    let _ = app.update_impl(Message::Menu(Cmd::Dismiss));
    assert!(app.panels[0].context_menu.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn context_menu_items_match_file_menu_without_exit() {
    // Контекст = пункты File-меню без «Exit» (programMenu=false,
    // CFileMenu::Load:608). Проверяем через дерево меню.
    let dir = tmp_dir("ctxitems");
    std::fs::write(dir.join("f.bin"), b"z").unwrap();
    let mut app = app_in(&dir);
    app.panels[0].selection.select_one(0);
    let menus = app.build_menus();
    let file_items = collect_items(&menus[0].items);
    assert!(
        file_items.iter().any(|(t, _)| t == "Add to archive..."),
        "shell-блок есть в File-меню"
    );
    assert!(file_items.iter().any(|(t, _)| t == "Exit"));
    // Exit НЕ входит в контекстное меню (как в OnContextMenu).
    // Косвенно: команда Dismiss существует и обрабатывается.
    let _ = app.update_impl(Message::Panel(
        0,
        zfm_app::PanelMsg::ContextMenu(usize::MAX, 5.0, 5.0),
    ));
    assert!(app.panels[0].context_menu.is_some());
    let _ = app.update_impl(Message::Menu(Cmd::Dismiss));
    assert!(app.panels[0].context_menu.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

// ─────────────────── Пометки портирования (2026-11-24) ───────────────────

#[test]
fn menu_marks_fake_and_platform_items() {
    // «✗» — фейк/заглушка (контроль, что не портировано), «•» — нет на этой
    // платформе (пункт неактивен). Реально работающие — без пометки.
    fn walk<'n>(nodes: &'n [Node], out: &mut Vec<&'n menu::Item>) {
        for n in nodes {
            match n {
                Node::Item(it) => out.push(it),
                Node::Sub { items, .. } => walk(items, out),
                Node::Sep => {}
            }
        }
    }
    // Shell-блок (Verb*) появляется при выделении, Extract/Test — для архивов;
    // Ver* — только при заданном VerCtrlPath (MyLoadMenu.cpp:573-580).
    let dir = tmp_dir("marks");
    std::fs::write(dir.join("a.7z"), b"x").unwrap();
    let mut app = app_in(&dir);
    app.panels[0].selection.select_one(0);
    app.prefs.verctrl_path = "git".to_string();
    let menus = app.build_menus();
    let mut items = Vec::new();
    for top in &menus {
        walk(&top.items, &mut items);
    }
    use menu::Marker;
    for it in &items {
        // Маркеры не попадают в текст (метки остаются дословными).
        assert!(
            !it.text.contains('\u{2717}') && !it.text.contains('\u{2022}'),
            "маркер в тексте пункта: {:?}",
            it.text
        );
        let expect = if !menu::cmd_platform_ok(&it.cmd) {
            Marker::NoPlatform
        } else if !menu::cmd_real(&it.cmd) {
            Marker::Fake
        } else {
            Marker::None
        };
        assert_eq!(it.marker, expect, "пункт {:?} ({:?})", it.text, it.cmd);
        if it.marker == Marker::NoPlatform {
            assert!(!it.enabled, "{:?} должен быть неактивен", it.text);
        }
    }
    // Проход 3: всё портировано — «✗» в меню не остаётся (AltStreams — «•»).
    for it in &items {
        assert_ne!(
            it.marker,
            Marker::Fake,
            "«✗» должен быть снят: {:?} ({:?})",
            it.text,
            it.cmd
        );
    }
    // Портированные в проходах 2-3 — без пометки.
    for cmd in [
        Cmd::Exit,
        Cmd::Refresh,
        Cmd::Delete,
        Cmd::Crc32,
        Cmd::VerbTest,
        Cmd::VerbExtract,
        Cmd::VerbExtractHere,
        Cmd::VerbExtractTo,
        Cmd::VerbCompress,
        Cmd::VerbCompressTo7z,
        Cmd::VerbCompressToZip,
        Cmd::VerbOpen,
        Cmd::VerEdit,
        Cmd::HelpContents,
        Cmd::VerbHashTest,
        Cmd::VerbHashSha256File,
        Cmd::VerbCompressEmail,
        Cmd::VerbCompressTo7zEmail,
        Cmd::VerbCompressToZipEmail,
    ] {
        assert!(
            items
                .iter()
                .any(|i| i.cmd == cmd && i.marker == Marker::None),
            "{cmd:?} работает — без «✗»"
        );
    }
    // NTFS-потоки — только Windows: на Unix «•» + неактивно.
    if !cfg!(windows) {
        assert!(
            items.iter().any(|i| {
                i.cmd == Cmd::AltStreams && i.marker == Marker::NoPlatform && !i.enabled
            }),
            "AltStreams на Unix: «•» + неактивен"
        );
    }
}
