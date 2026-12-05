//! Тесты M4: хеши (CRC32/CRC64/MD5/…), файловые операции (copy/move/
//! delete/split/combine), state-машины диалогов и команды меню.

use std::path::PathBuf;

use zfm_app::{App, Message};
use zfm_core::fs;
use zfm_core::hash;
use zfm_ui::dialogs::{M4Dialog, M4Msg};

fn tmp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("zfm_m4_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

// ─────────────────────── hash.rs ───────────────────────

#[test]
fn hash_known_vectors() {
    let dir = tmp_dir("hash");
    let f = dir.join("abc.txt");
    std::fs::write(&f, b"abc").unwrap();
    assert_eq!(hash::hash_file("CRC32", &f).unwrap(), "352441c2"); // CRC32("abc")
    let f9 = dir.join("123456789.txt");
    std::fs::write(&f9, b"123456789").unwrap();
    assert_eq!(hash::hash_file("CRC32", &f9).unwrap(), "cbf43926");
    assert_eq!(hash::hash_file("CRC64", &f9).unwrap(), "995dc9bbdf1939fa"); // ECMA-182
    assert_eq!(
        hash::hash_file("MD5", &f).unwrap(),
        "900150983cd24fb0d6963f7d28e17f72"
    );
    assert_eq!(
        hash::hash_file("SHA1", &f).unwrap(),
        "a9993e364706816aba3e25717850c26c9cd0d89d"
    );
    assert_eq!(
        hash::hash_file("SHA256", &f).unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(hash::hash_file("SHA512", &f).unwrap().len(), 128);
    assert_eq!(hash::hash_file("SHA384", &f).unwrap().len(), 96);
    assert_eq!(hash::hash_file("SHA3-256", &f).unwrap().len(), 64);
    assert_eq!(hash::hash_file("BLAKE2sp", &f).unwrap().len(), 64);
    assert_eq!(hash::hash_file("XXH64", &f9).unwrap().len(), 16);
    // Методы «*» и регистр.
    assert_eq!(hash::methods_for("*").len(), 10);
    assert_eq!(hash::methods_for("crc32"), vec!["CRC32"]);
}

// ─────────────────────── ops.rs ───────────────────────

#[test]
fn ops_volume_sizes_and_counts() {
    assert_eq!(fs::parse_volume_sizes("10m"), Some(vec![10 << 20]));
    assert_eq!(
        fs::parse_volume_sizes("100k, 1m"),
        Some(vec![100 << 10, 1 << 20])
    );
    assert_eq!(fs::parse_volume_sizes("500"), Some(vec![500]));
    assert_eq!(fs::parse_volume_sizes("1g"), Some(vec![1 << 30]));
    assert!(fs::parse_volume_sizes("").is_none());
    assert!(fs::parse_volume_sizes("abc").is_none());
    assert!(fs::parse_volume_sizes("0").is_none());
    // number_of_volumes: 250 байт по 100 → 3.
    assert_eq!(fs::number_of_volumes(250, &[100]), 3);
    assert_eq!(fs::number_of_volumes(100, &[100]), 1);
    // Имена частей.
    assert_eq!(fs::part_name("x", 2), "x.002");
    assert_eq!(fs::parse_part_name("x.002"), Some(("x".to_string(), 2)));
    assert!(fs::parse_part_name("x.txt").is_none());
    assert!(fs::parse_part_name("x.12").is_none());
}

#[test]
fn ops_split_combine_roundtrip() {
    let dir = tmp_dir("split");
    let src = dir.join("big.bin");
    let data: Vec<u8> = (0..250u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&src, &data).unwrap();
    let out = dir.join("out");
    let parts = fs::split_file(&src, &out, &[100]).unwrap();
    assert_eq!(parts.len(), 3);
    assert_eq!(std::fs::read(&parts[0]).unwrap().len(), 100);
    assert_eq!(std::fs::read(&parts[2]).unwrap().len(), 50);
    // Склейка обратно.
    let joined = dir.join("joined.bin");
    let n = fs::combine_parts(&out.join("big.bin.001"), &joined).unwrap();
    assert_eq!(n, 250);
    assert_eq!(std::fs::read(&joined).unwrap(), data);
}

#[test]
fn ops_copy_move_delete_rename() {
    let dir = tmp_dir("ops");
    let a = dir.join("a");
    std::fs::create_dir_all(a.join("sub")).unwrap();
    std::fs::write(a.join("sub/f.txt"), b"hello").unwrap();
    // Копия.
    let b = dir.join("b");
    fs::copy_recursively(&a, &b).unwrap();
    assert_eq!(std::fs::read(b.join("sub/f.txt")).unwrap(), b"hello");
    // Перемещение.
    let c = dir.join("c");
    fs::move_path(&b, &c).unwrap();
    assert!(!b.exists());
    assert_eq!(std::fs::read(c.join("sub/f.txt")).unwrap(), b"hello");
    // Переименование + запрещённые имена (IsCorrectFsName).
    fs::rename_item(&dir, "c", "d").unwrap();
    assert!(!c.exists());
    assert!(dir.join("d").is_dir());
    assert!(fs::rename_item(&dir, "d", ".").is_err());
    assert!(fs::rename_item(&dir, "d", "..").is_err());
    assert!(fs::rename_item(&dir, "d", "x/y").is_err());
    // Удаление.
    fs::delete_recursively(&dir.join("d")).unwrap();
    fs::delete_recursively(&a).unwrap();
    assert!(!dir.join("d").exists());
    assert!(!a.exists());
}

// ─────────────────────── m4.rs state ───────────────────────

#[test]
fn options_state_roundtrip() {
    let prefs = zfm_core::model::Prefs {
        full_row_select: true,
        editor_path: "vim".to_string(),
        ..Default::default()
    };
    let s = zfm_ui::dialogs::OptionsState::from_prefs(&prefs);
    assert!(s.full_row);
    assert_eq!(s.editor, "vim");
    let mut out = zfm_core::model::Prefs::default();
    let mut s2 = s;
    s2.show_grid = true;
    s2.work_mode = 2;
    s2.work_path = "/tmp/w".to_string();
    s2.apply(&mut out);
    assert!(out.show_grid_lines);
    assert_eq!(out.work_folder_mode, zfm_core::model::WorkFolder::Specified);
    assert_eq!(out.work_folder_path, PathBuf::from("/tmp/w"));
    assert_eq!(out.editor_path, "vim");
}

#[test]
fn split_dialog_validates_volume() {
    let mut dlg = M4Dialog::Split(zfm_ui::dialogs::SplitState {
        file_name: "a.bin".to_string(),
        path: "/tmp".to_string(),
        volume: "oops".to_string(),
        error: String::new(),
    });
    assert!(matches!(
        zfm_ui::dialogs::m4_update(&mut dlg, M4Msg::SplitOk),
        zfm_ui::dialogs::Action::Invalid
    ));
    if let M4Dialog::Split(s) = &dlg {
        assert!(!s.error.is_empty());
    }
    if let M4Dialog::Split(s) = &mut dlg {
        s.volume = "10k".to_string();
    }
    assert!(matches!(
        zfm_ui::dialogs::m4_update(&mut dlg, M4Msg::SplitOk),
        zfm_ui::dialogs::Action::SplitOk(_, _, _)
    ));
}

// ─────────────────────── app: команды ───────────────────────

fn app_in(dir: &std::path::Path) -> App {
    let mut app = App::default();
    app.panels[0].navigate(dir.to_path_buf());
    if app.num_panels > 1 {
        app.panels[1].navigate(dir.to_path_buf());
    }
    app
}

#[test]
fn delete_confirm_flow() {
    let dir = tmp_dir("del");
    std::fs::write(dir.join("x.txt"), b"x").unwrap();
    let mut app = app_in(&dir);
    app.panels[0].selection.select_one(0);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::Delete));
    assert!(matches!(app.m4, Some(M4Dialog::Confirm(_))));
    // Модальность: посторонние сообщения игнорируются.
    let _ = app.update_impl(Message::SplitterMoved(0.5));
    assert!(app.m4.is_some());
    // Yes → файл удалён.
    let _ = app.update_impl(Message::M4(M4Msg::ConfirmYes));
    assert!(app.m4.is_none());
    assert!(!dir.join("x.txt").exists());
    assert!(app.status.starts_with("Deleted"), "{}", app.status);
}

#[test]
fn copy_to_flow() {
    let dir = tmp_dir("copy");
    let dst = dir.join("dst");
    std::fs::create_dir_all(&dst).unwrap();
    std::fs::write(dir.join("f.txt"), b"data").unwrap();
    let mut app = app_in(&dir);
    let idx = app.panels[0]
        .entries
        .iter()
        .position(|e| e.name == "f.txt")
        .unwrap();
    app.panels[0].selection.select_one(idx);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::CopyTo));
    let Some(M4Dialog::CopyTo(s)) = &app.m4 else {
        panic!("Copy-диалог должен открыться");
    };
    assert!(!s.move_mode);
    assert!(s.info.contains("Files: 1"), "{}", s.info);
    // OK с путём назначения → реальное копирование.
    let _ = app.update_impl(Message::M4(M4Msg::CopyDest(
        dst.to_string_lossy().into_owned(),
    )));
    let _ = app.update_impl(Message::M4(M4Msg::CopyOk));
    assert!(app.m4.is_none());
    assert_eq!(std::fs::read(dst.join("f.txt")).unwrap(), b"data");
    assert!(app.status.starts_with("Copied"), "{}", app.status);
}

#[test]
fn rename_flow() {
    let dir = tmp_dir("ren");
    std::fs::write(dir.join("old.txt"), b"r").unwrap();
    let mut app = app_in(&dir);
    app.panels[0].selection.select_one(0);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::Rename));
    assert_eq!(app.panels[0].rename, Some((0, "old.txt".to_string())));
    // Ввод: Ctrl+A не нужен — Backspace×7 и новое имя.
    for _ in 0..7 {
        let _ = app.update_impl(Message::DialogEvent(iced::keyboard::Event::KeyPressed {
            key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Backspace),
            modified_key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Backspace),
            physical_key: iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::Backspace),
            location: iced::keyboard::Location::Standard,
            modifiers: iced::keyboard::Modifiers::empty(),
            repeat: false,
            text: None,
        }));
    }
    for c in "new.txt".chars() {
        let _ = app.update_impl(Message::DialogEvent(iced::keyboard::Event::KeyPressed {
            key: iced::keyboard::Key::Character(smol_str::SmolStr::new_inline(
                c.to_string().as_str(),
            )),
            modified_key: iced::keyboard::Key::Character(smol_str::SmolStr::new_inline(
                c.to_string().as_str(),
            )),
            physical_key: iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::KeyN),
            location: iced::keyboard::Location::Standard,
            modifiers: iced::keyboard::Modifiers::empty(),
            repeat: false,
            text: Some(smol_str::SmolStr::new_inline(c.to_string().as_str())),
        }));
    }
    let _ = app.update_impl(Message::DialogEvent(iced::keyboard::Event::KeyPressed {
        key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter),
        modified_key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter),
        physical_key: iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::Enter),
        location: iced::keyboard::Location::Standard,
        modifiers: iced::keyboard::Modifiers::empty(),
        repeat: false,
        text: None,
    }));
    assert!(app.panels[0].rename.is_none());
    assert!(dir.join("new.txt").is_file());
    assert!(!dir.join("old.txt").exists());
}

#[test]
fn crc32_command_shows_checksum_dialog() {
    let dir = tmp_dir("crc");
    std::fs::write(dir.join("f.txt"), b"123456789").unwrap();
    let mut app = app_in(&dir);
    app.panels[0].selection.select_one(0);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::Crc32));
    let Some(M4Dialog::Checksum(s)) = &app.m4 else {
        panic!("Checksum-диалог должен открыться");
    };
    assert_eq!(s.title, "Checksum information");
    assert!(s.rows.iter().any(|(k, v)| k == "Name" && v == "f.txt"));
    assert!(s.rows.iter().any(|(k, v)| k == "CRC32" && v == "cbf43926"));
}

#[test]
fn split_combine_commands() {
    let dir = tmp_dir("sc");
    std::fs::write(dir.join("big.bin"), vec![7u8; 300]).unwrap();
    let mut app = app_in(&dir);
    app.panels[0].selection.select_one(0);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::Split));
    assert!(matches!(app.m4, Some(M4Dialog::Split(_))));
    let _ = app.update_impl(Message::M4(M4Msg::SplitVolume("100".to_string())));
    let _ = app.update_impl(Message::M4(M4Msg::SplitOk));
    assert!(app.m4.is_none());
    assert!(dir.join("big.bin.001").is_file());
    assert!(dir.join("big.bin.003").is_file());
    assert!(app.status.starts_with("Split into 3"), "{}", app.status);
    // Combine: выбрать .001 → Combo → OK.
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::Refresh));
    let idx = app.panels[0]
        .entries
        .iter()
        .position(|e| e.name == "big.bin.001")
        .unwrap();
    app.panels[0].selection.select_one(idx);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::Combine));
    let Some(M4Dialog::Combo(s)) = &app.m4 else {
        panic!("Combine-диалог должен открыться");
    };
    assert_eq!(s.title, "Combine Files");
    assert_eq!(s.label, "Combine to:");
    assert_eq!(s.value, "big.bin");
    let _ = app.update_impl(Message::M4(M4Msg::ComboOk));
    assert!(app.m4.is_none());
    assert_eq!(std::fs::read(dir.join("big.bin")).unwrap().len(), 300);
}

#[test]
fn properties_and_about_options_open() {
    let dir = tmp_dir("props");
    std::fs::write(dir.join("p.txt"), b"12345").unwrap();
    let mut app = app_in(&dir);
    app.panels[0].selection.select_one(0);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::Properties));
    let Some(M4Dialog::Props(s)) = &app.m4 else {
        panic!("Props-диалог");
    };
    assert_eq!(s.title, "Properties");
    assert!(s.rows.iter().any(|(k, v)| k == "Name" && v == "p.txt"));
    assert!(s.rows.iter().any(|(k, v)| k == "Size" && v == "5"));
    let _ = app.update_impl(Message::M4(M4Msg::Close));
    assert!(app.m4.is_none());
    // Options: открытие + применение настроек.
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::Options));
    assert!(matches!(app.m4, Some(M4Dialog::Options(_))));
    let _ = app.update_impl(Message::M4(M4Msg::OptToggle("fullrow")));
    let _ = app.update_impl(Message::M4(M4Msg::OptOk));
    assert!(app.m4.is_none());
    assert!(app.prefs.full_row_select);
    // About.
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::About));
    assert!(matches!(app.m4, Some(M4Dialog::About(_))));
    let _ = app.update_impl(Message::M4(M4Msg::Close));
}

#[test]
fn open_inside_and_test_commands() {
    let dir = tmp_dir("inside");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("sub/a.txt"), b"abc").unwrap();
    std::fs::write(dir.join("f.bin"), b"zz").unwrap();
    let mut app = app_in(&dir);
    // Папка → вход.
    let idx = app.panels[0]
        .entries
        .iter()
        .position(|e| e.name == "sub")
        .unwrap();
    app.panels[0].selection.select_one(idx);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::OpenInside));
    assert!(app.panels[0].path.ends_with("sub"));
    // Файл → попытка открыть как архив: без 7z — диалог ошибки.
    unsafe { std::env::set_var("ZFM_7Z", "") };
    let mut app = app_in(&dir);
    let idx = app.panels[0]
        .entries
        .iter()
        .position(|e| e.name == "f.bin")
        .unwrap();
    app.panels[0].selection.select_one(idx);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::OpenInside));
    assert!(
        matches!(app.m4, Some(M4Dialog::Confirm(_))),
        "OpenInside файла без 7z — диалог ошибки"
    );
    // Test: без консольного 7z — диалог ошибки (детерминируем ZFM_7Z).
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::VerbTest));
    assert!(
        matches!(app.m4, Some(M4Dialog::Confirm(_))),
        "без 7z — диалог ошибки, статус: {}",
        app.status
    );
}

// ─────────────────── Регрессия: построение вьюшек диалогов ───────────────────

#[test]
fn dialog_views_build_without_panic() {
    // 2026-11-24: падение «Add to Archive» было именно на построении Element;
    // фиксируем, что остальные диалоги строятся без паник.
    let p = M4Dialog::Progress(zfm_ui::dialogs::ProgressState {
        title: "Progress".to_string(),
        info: "test".to_string(),
        started: std::time::Instant::now(),
        pct: 42,
        total: 12_006_802,
        current: "big.bin".to_string(),
    });
    let _ = zfm_ui::dialogs::m4_view::<M4Msg>(&p, |m| m);
    let a = M4Dialog::About(zfm_ui::dialogs::AboutState);
    let _ = zfm_ui::dialogs::m4_view::<M4Msg>(&a, |m| m);
    let f = zfm_ui::dialogs::FoldersDialogState::new(vec!["C:/x".to_string()]);
    let _ = zfm_ui::dialogs::folders_view::<zfm_ui::dialogs::FoldersDialogMsg>(&f, |m| m);
}

// ─────────────────── Проход 3: VerCtrl и контрольные суммы ───────────────────

#[test]
#[allow(clippy::permissions_set_readonly_false)] // снятие read-only в фикстуре
fn verctrl_edit_commit_revert_roundtrip() {
    use zfm_core::fs::{self, VerCmd};
    let dir = tmp_dir("ver");
    let verc = dir.join("verc");
    std::fs::create_dir_all(&verc).unwrap();
    let file = dir.join("a.txt");
    std::fs::write(&file, b"v1").unwrap();
    let mut perm = std::fs::metadata(&file).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&file, perm).unwrap();

    // Edit: тень создана, файл стал доступен для записи.
    fs::verctrl(VerCmd::Edit, &verc, &file).expect("edit");
    assert!(!std::fs::metadata(&file).unwrap().permissions().readonly());

    // Правка v2 → Commit (только read-only).
    std::fs::write(&file, b"v2").unwrap();
    fs::verctrl(VerCmd::Commit, &verc, &file).expect("commit");
    assert!(std::fs::metadata(&file).unwrap().permissions().readonly());

    // Edit снова: старая тень «v1» версионируется в _7vc, тень = v2.
    fs::verctrl(VerCmd::Edit, &verc, &file).expect("edit2");
    std::fs::write(&file, b"v3").unwrap();

    // Revert: содержимое вернулось к v2, файл снова read-only.
    fs::verctrl(VerCmd::Revert, &verc, &file).expect("revert");
    assert_eq!(std::fs::read(&file).unwrap(), b"v2");
    assert!(std::fs::metadata(&file).unwrap().permissions().readonly());

    // Diff: путь тени существует.
    let shadow = fs::verctrl(VerCmd::Diff, &verc, &file)
        .expect("diff")
        .expect("тень для diff");
    assert!(shadow.exists());
    // Ошибка Edit на незаблокированном файле.
    let mut perm = std::fs::metadata(&file).unwrap().permissions();
    perm.set_readonly(false);
    std::fs::set_permissions(&file, perm).unwrap();
    assert!(fs::verctrl(VerCmd::Edit, &verc, &file).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn write_sha256_file_md5sum_format() {
    let dir = tmp_dir("sha");
    std::fs::write(dir.join("a.txt"), b"hello").unwrap();
    std::fs::write(dir.join("b.txt"), b"world").unwrap();
    let out = dir.join("sum.sha256");
    let n =
        zfm_core::fs::write_sha256_file(&dir, &["a.txt".to_string(), "b.txt".to_string()], &out)
            .expect("write");
    assert_eq!(n, 2);
    let text = std::fs::read_to_string(&out).unwrap();
    let ha = zfm_core::hash::hash_file("SHA256", &dir.join("a.txt")).unwrap();
    let hb = zfm_core::hash::hash_file("SHA256", &dir.join("b.txt")).unwrap();
    assert!(
        text.contains(&format!("{} *a.txt", ha.to_lowercase())),
        "{text}"
    );
    assert!(
        text.contains(&format!("{} *b.txt", hb.to_lowercase())),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ─────────────── Проход 4: мутации в архиве, Extract, пароль ───────────────

fn arc_entry(rel: &str) -> zfm_core::compress::ArcEntry {
    zfm_core::compress::ArcEntry {
        rel: rel.to_string(),
        size: 1,
        is_dir: false,
        modified: None,
    }
}

/// Панель в режиме архива с записями (листинг приходит сообщением — без 7z).
fn archive_panel(app: &mut App, panel: usize, items: Vec<zfm_core::compress::ArcEntry>) {
    let _ = app.update_impl(Message::ArchiveListed {
        panel,
        arc_path: PathBuf::from("/tmp/zfm_t/t.7z"),
        type_hint: None,
        result: Ok(items),
    });
}

fn press_named(key: iced::keyboard::key::Named) -> Message {
    Message::DialogEvent(iced::keyboard::Event::KeyPressed {
        key: iced::keyboard::Key::Named(key),
        modified_key: iced::keyboard::Key::Named(key),
        physical_key: iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::Enter),
        location: iced::keyboard::Location::Standard,
        modifiers: iced::keyboard::Modifiers::empty(),
        repeat: false,
        text: None,
    })
}

fn progress_info(app: &App) -> String {
    let Some(M4Dialog::Progress(p)) = &app.m4 else {
        panic!("ожидался Progress, m4 = {:?}", app.m4.is_some());
    };
    p.info.clone()
}

#[test]
fn pass4_delete_in_archive_runs_7z_d() {
    if zfm_core::compress::find_7z().is_none() {
        return;
    }
    let mut app = App::default();
    archive_panel(
        &mut app,
        0,
        vec![arc_entry("a.txt"), arc_entry("dir/b.txt")],
    );
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::SelectAll));
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::Delete));
    let Some(M4Dialog::Confirm(s)) = &app.m4 else {
        panic!("подтверждение удаления");
    };
    assert!(s.yes_no);
    let _ = app.update_impl(Message::M4(M4Msg::ConfirmYes));
    let info = progress_info(&app);
    assert!(info.contains("7z d"), "{info}");
    assert!(info.contains("/tmp/zfm_t/t.7z"), "{info}");
    assert!(
        info.contains("a.txt") && info.contains("dir/b.txt"),
        "{info}"
    );
}

#[test]
fn pass4_rename_in_archive_runs_7z_rn() {
    if zfm_core::compress::find_7z().is_none() {
        return;
    }
    let mut app = App::default();
    archive_panel(&mut app, 0, vec![arc_entry("a.txt")]);
    app.panels[0].selection.select_one(0);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::Rename));
    assert!(app.panels[0].rename.is_some());
    let _ = app.update_impl(press_named(iced::keyboard::key::Named::Enter));
    let info = progress_info(&app);
    assert!(info.contains("7z rn"), "{info}");
    assert!(info.contains("a.txt"), "{info}");
}

#[test]
fn pass4_mkdir_in_archive_adds_empty_dir() {
    if zfm_core::compress::find_7z().is_none() {
        return;
    }
    let mut app = App::default();
    archive_panel(&mut app, 0, vec![arc_entry("a.txt")]);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::CreateFolder));
    let Some(M4Dialog::Prompt(s)) = &app.m4 else {
        panic!("промпт имени папки");
    };
    assert!(matches!(
        s.purpose,
        zfm_ui::dialogs::PromptPurpose::CreateFolder
    ));
    let _ = app.update_impl(Message::M4(M4Msg::PromptValue("newdir".to_string())));
    let _ = app.update_impl(Message::M4(M4Msg::PromptOk));
    let info = progress_info(&app);
    assert!(info.contains("7z a"), "{info}");
    assert!(info.contains("newdir"), "{info}");
}

#[test]
fn pass4_copy_into_archive_adds_file() {
    if zfm_core::compress::find_7z().is_none() {
        return;
    }
    let dir = tmp_dir("cin");
    std::fs::write(dir.join("f.txt"), b"d").unwrap();
    let mut app = app_in(&dir);
    archive_panel(&mut app, 1, vec![arc_entry("a.txt")]);
    let idx = app.panels[0]
        .entries
        .iter()
        .position(|e| e.name == "f.txt")
        .unwrap();
    app.panels[0].selection.select_one(idx);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::CopyTo));
    let _ = app.update_impl(Message::M4(M4Msg::CopyDest(
        dir.to_string_lossy().into_owned(),
    )));
    let _ = app.update_impl(Message::M4(M4Msg::CopyOk));
    let info = progress_info(&app);
    assert!(info.contains("7z a"), "{info}");
    assert!(info.contains("t.7z") && info.contains("f.txt"), "{info}");
    assert!(!info.contains("-sdel"), "{info}");
}

#[test]
fn pass4_move_into_archive_uses_sdel() {
    if zfm_core::compress::find_7z().is_none() {
        return;
    }
    let dir = tmp_dir("min");
    std::fs::write(dir.join("f.txt"), b"d").unwrap();
    let mut app = app_in(&dir);
    archive_panel(&mut app, 1, vec![arc_entry("a.txt")]);
    let idx = app.panels[0]
        .entries
        .iter()
        .position(|e| e.name == "f.txt")
        .unwrap();
    app.panels[0].selection.select_one(idx);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::MoveTo));
    let _ = app.update_impl(Message::M4(M4Msg::CopyDest(
        dir.to_string_lossy().into_owned(),
    )));
    let _ = app.update_impl(Message::M4(M4Msg::CopyOk));
    let info = progress_info(&app);
    assert!(info.contains("7z a") && info.contains("-sdel"), "{info}");
}

#[test]
fn pass4_extract_dialog_ok_builds_job() {
    if zfm_core::compress::find_7z().is_none() {
        return;
    }
    let mut app = App::default();
    archive_panel(&mut app, 0, vec![arc_entry("a.txt"), arc_entry("b.txt")]);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::SelectAll));
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::VerbExtract));
    assert!(app.extract_dialog.is_some());
    let _ = app.update_impl(Message::Extract(zfm_ui::dialogs::ExtractMsg::Path(
        "/tmp/zfm_out".to_string(),
    )));
    let _ = app.update_impl(Message::Extract(
        zfm_ui::dialogs::ExtractMsg::OverwriteMode(1),
    ));
    let _ = app.update_impl(Message::Extract(zfm_ui::dialogs::ExtractMsg::Ok));
    assert!(app.extract_dialog.is_none());
    let info = progress_info(&app);
    assert!(info.contains("7z x"), "{info}");
    assert!(info.contains("-o/tmp/zfm_out"), "{info}");
    assert!(info.contains("-aoa"), "{info}");
    assert!(info.contains("a.txt") && info.contains("b.txt"), "{info}");
}

#[test]
fn pass4_extract_ask_conflict_confirm_flow() {
    if zfm_core::compress::find_7z().is_none() {
        return;
    }
    let dir = tmp_dir("ask");
    std::fs::write(dir.join("a.txt"), b"old").unwrap();
    // Нет: пропуск существующих (-aos).
    let mut app = App::default();
    archive_panel(&mut app, 0, vec![arc_entry("a.txt"), arc_entry("b.txt")]);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::SelectAll));
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::VerbExtract));
    let _ = app.update_impl(Message::Extract(zfm_ui::dialogs::ExtractMsg::Path(
        dir.to_string_lossy().into_owned(),
    )));
    let _ = app.update_impl(Message::Extract(zfm_ui::dialogs::ExtractMsg::Ok));
    let Some(M4Dialog::Confirm(s)) = &app.m4 else {
        panic!("запрос перезаписи");
    };
    assert!(s.yes_no && s.text.contains("Overwrite"), "{}", s.text);
    let _ = app.update_impl(Message::M4(M4Msg::ConfirmNo));
    let info = progress_info(&app);
    assert!(info.contains("-aos"), "{info}");
    // Да: перезапись (-aoa).
    let mut app = App::default();
    archive_panel(&mut app, 0, vec![arc_entry("a.txt")]);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::SelectAll));
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::VerbExtract));
    let _ = app.update_impl(Message::Extract(zfm_ui::dialogs::ExtractMsg::Path(
        dir.to_string_lossy().into_owned(),
    )));
    let _ = app.update_impl(Message::Extract(zfm_ui::dialogs::ExtractMsg::Ok));
    let _ = app.update_impl(Message::M4(M4Msg::ConfirmYes));
    let info = progress_info(&app);
    assert!(info.contains("-aoa"), "{info}");
}

#[test]
fn pass4_password_retry_resubmits_with_p() {
    if zfm_core::compress::find_7z().is_none() {
        return;
    }
    let mut app = App::default();
    archive_panel(&mut app, 0, vec![arc_entry("a.txt")]);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::SelectAll));
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::Delete));
    let _ = app.update_impl(Message::M4(M4Msg::ConfirmYes));
    assert!(progress_info(&app).contains("7z d"));
    // Ошибка пароля → промпт → повтор с -p<пароль>.
    let _ = app.update_impl(Message::ArchiveOpDone {
        op: "Delete",
        ok: false,
        summary: "Cannot open encrypted archive. Wrong password?".to_string(),
    });
    let Some(M4Dialog::Prompt(s)) = &app.m4 else {
        panic!("запрос пароля");
    };
    assert!(matches!(
        s.purpose,
        zfm_ui::dialogs::PromptPurpose::Password
    ));
    let _ = app.update_impl(Message::M4(M4Msg::PromptValue("s3cret".to_string())));
    let _ = app.update_impl(Message::M4(M4Msg::PromptOk));
    let info = progress_info(&app);
    assert!(info.contains("7z d"), "{info}");
    assert!(info.contains("-ps3cret"), "{info}");
}

#[test]
fn pass4_open_nested_extracts_inner() {
    if zfm_core::compress::find_7z().is_none() {
        return;
    }
    let mut app = App::default();
    archive_panel(
        &mut app,
        0,
        vec![arc_entry("inner.zip"), arc_entry("a.txt")],
    );
    app.panels[0].selection.select_one(0);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::OpenInside));
    let info = progress_info(&app);
    assert!(info.contains("7z x"), "{info}");
    assert!(info.contains("inner.zip"), "{info}");
    // Внешнее состояние сохранено (цепочка выхода).
    assert!(
        app.panels[0]
            .archive
            .as_ref()
            .is_some_and(|a| a.outer.is_none())
    );
}
