//! Тесты M3: матрица сжатия (model/compress.rs) и state-машина
//! диалога «Add to Archive» (dialogs/add_archive.rs) — по
//! UI/GUI/CompressDialog.cpp (FormatChanged, SetMethod2, SetDictionary2,
//! SetOrder2, GetMemoryUsage_Threads_Dict_DecompMem, OnOK, ArchiveName.cpp).

// Тесты живут рядом с бинарником (крейт без lib.rs) — как smoke.rs.
use zfm_app::{App, Message};
use zfm_core::compress::{self, Format, K_SOLID_FULL, K_SOLID_NO, MemUse, Method, ValidationError};
use zfm_ui::dialogs::{AddArchiveState, AddMsg, M4Dialog, Outcome};

const MB: u64 = 1 << 20;

fn info(f: Format) -> &'static compress::FormatInfo {
    compress::FORMATS
        .iter()
        .find(|i| i.format == f)
        .expect("формат есть")
}

// ─────────────────────── model/compress.rs ───────────────────────

#[test]
fn formats_cbs_sort_order_and_flags() {
    let names: Vec<&str> = compress::FORMATS.iter().map(|f| f.name).collect();
    assert_eq!(names, vec!["7z", "BZip2", "GZip", "Tar", "xz", "Zip"]);
    assert_eq!(compress::format_index(Format::SevenZip), 0);
    assert_eq!(compress::format_index(Format::Xz), 4);
    // Флаги — по g_Formats.
    assert_eq!(
        info(Format::SevenZip).flags,
        compress::flags::FILTER
            | compress::flags::SOLID
            | compress::flags::MULTI_THREAD
            | compress::flags::ENCRYPT
            | compress::flags::ENCRYPT_FILE_NAMES
            | compress::flags::MEM_USE
            | compress::flags::SFX
    );
    assert_eq!(
        info(Format::Zip).flags,
        compress::flags::MULTI_THREAD | compress::flags::ENCRYPT | compress::flags::MEM_USE
    );
    assert_eq!(info(Format::Tar).flags, 0);
    assert_eq!(
        info(Format::Xz).flags,
        compress::flags::SOLID | compress::flags::MULTI_THREAD | compress::flags::MEM_USE
    );
}

#[test]
fn level_items_per_format() {
    // 7z: маска 0x3FF → 10 позиций; g_Levels: пустые имена → просто число.
    let l = compress::level_items(info(Format::SevenZip));
    assert_eq!(l.len(), 10);
    assert_eq!(l[0].1, "0 - Store");
    assert_eq!(l[1].1, "1 - Fastest");
    assert_eq!(l[2].1, "2");
    assert_eq!(l[3].1, "3 - Fast");
    assert_eq!(l[5].1, "5 - Normal");
    assert_eq!(l[9].1, "9 - Ultra");
    // Zip: биты 0,1,3,5,7,9 → 6; GZip: 1,5,7,9 → 4; BZip2: 5; xz: 9 (без 0).
    assert_eq!(compress::level_items(info(Format::Zip)).len(), 6);
    assert_eq!(compress::level_items(info(Format::GZip)).len(), 4);
    assert_eq!(compress::level_items(info(Format::BZip2)).len(), 5);
    let x = compress::level_items(info(Format::Xz));
    assert_eq!(x.len(), 9);
    assert!(!x.iter().any(|(v, _)| *v == 0));
    // Tar: только «0 - Store».
    let l = compress::level_items(info(Format::Tar));
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].1, "0 - Store");
}

#[test]
fn method_items_matrix() {
    // SetMethod2: первый метод фильтрованного списка — auto («*  X», None),
    // бетонного дубля нет.
    // 7z: "*  LZMA2", LZMA, PPMd, BZip2 (Copy/Deflate/Deflate64 скрыты).
    let m = compress::method_items(info(Format::SevenZip), false);
    assert_eq!(
        m.iter().map(|(x, _)| *x).collect::<Vec<_>>(),
        vec![
            None,
            Some(Method::Lzma),
            Some(Method::Ppmd),
            Some(Method::BZip2)
        ]
    );
    assert_eq!(m[0].1, "*  LZMA2");
    assert_eq!(
        compress::auto_method(info(Format::SevenZip), false),
        Some(Method::Lzma2)
    );
    // SFX: is7z-фильтр убирает Copy ДО sfx-фильтра → "*  LZMA2", LZMA, PPMd.
    let m = compress::method_items(info(Format::SevenZip), true);
    assert_eq!(
        m.iter().map(|(x, _)| *x).collect::<Vec<_>>(),
        vec![None, Some(Method::Lzma), Some(Method::Ppmd)]
    );
    // Zip: "*  Deflate", Deflate64, BZip2, LZMA, PPMDZip (без Copy).
    let m = compress::method_items(info(Format::Zip), false);
    assert_eq!(
        m.iter().map(|(x, _)| *x).collect::<Vec<_>>(),
        vec![
            None,
            Some(Method::Deflate64),
            Some(Method::BZip2),
            Some(Method::Lzma),
            Some(Method::PpmdZip)
        ]
    );
    // GZip/BZip2/xz: по одному методу = только auto-строка.
    assert_eq!(
        compress::method_items(info(Format::GZip), false),
        vec![(None, "*  Deflate".to_string())]
    );
    assert_eq!(
        compress::method_items(info(Format::BZip2), false),
        vec![(None, "*  BZip2".to_string())]
    );
    assert_eq!(
        compress::method_items(info(Format::Xz), false),
        vec![(None, "*  LZMA2".to_string())]
    );
    // Tar: "*  GNU" + POSIX.
    let t = compress::method_items(info(Format::Tar), false);
    assert_eq!(t.len(), 2);
    assert_eq!(t[0].1, "*  GNU");
    assert_eq!(t[1].0, Some(Method::Posix));
}

#[test]
fn auto_dict_and_lists() {
    // LZMA/LZMA2: lvl≤4 → 1<<(lvl*2+16); ≤8 → 1<<(lvl+20); >8 → 1<<28.
    assert_eq!(compress::auto_dict(Method::Lzma, 1), 1 << 18);
    assert_eq!(compress::auto_dict(Method::Lzma2, 5), 1 << 25);
    assert_eq!(compress::auto_dict(Method::Lzma, 9), 1 << 28);
    // PPMd: 1<<(lvl+19); Deflate 32KB; Deflate64 64KB; Copy 0.
    assert_eq!(compress::auto_dict(Method::Ppmd, 5), 1 << 24);
    assert_eq!(compress::auto_dict(Method::Deflate, 5), 32 << 10);
    assert_eq!(compress::auto_dict(Method::Deflate64, 5), 64 << 10);
    assert_eq!(compress::auto_dict(Method::Copy, 5), 0);
    // BZip2: 100/500/900 KB (lvl<3 / ≥3 / ≥5).
    assert_eq!(compress::auto_dict(Method::BZip2, 1), 100 << 10);
    assert_eq!(compress::auto_dict(Method::BZip2, 3), 500 << 10);
    assert_eq!(compress::auto_dict(Method::BZip2, 5), 900 << 10);
    // Списки (SetDictionary2): auto (None) + значения; LZMA-цикл
    // i=30..=62 с пропуском 31..=37,39 КРОМЕ 30 и 34 → 26 значений.
    assert_eq!(compress::dict_items(Method::Lzma, 5).len(), 27); // None + 26
    assert_eq!(compress::dict_items(Method::Ppmd, 5).len(), 25); // None + 24 (без 39)
    assert_eq!(compress::dict_items(Method::PpmdZip, 5).len(), 10); // None + 2^20..2^28
    assert_eq!(compress::dict_items(Method::BZip2, 5).len(), 10); // None + 100..900KB
    assert_eq!(compress::dict_items(Method::Deflate, 5).len(), 2); // None + 32KB
    assert_eq!(compress::dict_items(Method::Copy, 5), vec![None, Some(0)]);
    assert!(compress::dict_items(Method::Gnu, 5).is_empty());
}

#[test]
fn dict_display_combo_add_dict2() {
    // Combo_AddDict2: &0xFFFFF==0 → «N MB», &0x3FF==0 → «N KB», иначе «N B».
    assert_eq!(compress::dict_display(0), "0 MB");
    assert_eq!(compress::dict_display(4096), "4 KB");
    assert_eq!(compress::dict_display(33_554_432), "32 MB");
    assert_eq!(compress::dict_display(3_670_016), "3584 KB"); // не дробные!
    assert_eq!(compress::dict_display(1_342_177_280), "1280 MB");
    // Add_Size (solid/память): есть G-ярус.
    assert_eq!(compress::size_display(0), "0 GB");
    assert_eq!(compress::size_display(1 << 30), "1 GB");
    assert_eq!(compress::size_display(33_554_432), "32 MB");
    assert_eq!(compress::size_display(3375), "3375 B");
}

#[test]
fn order_word_items() {
    assert_eq!(compress::auto_order(Method::Lzma, 5), 32);
    assert_eq!(compress::auto_order(Method::Lzma, 7), 64);
    assert_eq!(compress::auto_order(Method::Deflate, 9), 128);
    assert_eq!(compress::auto_order(Method::Ppmd, 5), 6); // ≥5 → 6
    assert_eq!(compress::auto_order(Method::Gnu, 5), 1);
    // LZMA: auto + i=4..15 → 8,12,…,256,273 (12 значений).
    let o = compress::order_items(Method::Lzma);
    assert_eq!(o.len(), 13);
    assert_eq!(o[0], None);
    assert_eq!(o[1], Some(8));
    assert_eq!(*o.last().unwrap(), Some(273));
    // PPMd: auto + 2..32 (15); PPMdZip: auto + 2..=16 (15).
    assert_eq!(compress::order_items(Method::Ppmd).len(), 16);
    assert_eq!(compress::order_items(Method::PpmdZip).len(), 16);
    // Deflate/Deflate64 тоже имеют список.
    assert_eq!(compress::order_items(Method::Deflate).len(), 13);
    assert!(compress::order_items(Method::Gnu).is_empty());
}

#[test]
fn solid_items_and_auto() {
    // 7z: auto + Non-solid + 2^20..2^36 (17) + Solid=64 → 20.
    let s = compress::solid_items(info(Format::SevenZip), 5);
    assert_eq!(s.len(), 20);
    assert_eq!(s[0], None);
    assert_eq!(s[1], Some(K_SOLID_NO));
    assert_eq!(*s.last().unwrap(), Some(K_SOLID_FULL));
    // xz: без Non-solid → 19.
    assert_eq!(compress::solid_items(info(Format::Xz), 5).len(), 19);
    // Tar: пусто; 7z уровень 0: пусто (ResetContent + return).
    assert!(compress::solid_items(info(Format::Tar), 5).is_empty());
    assert!(compress::solid_items(info(Format::SevenZip), 0).is_empty());
    // auto_solid 7z+LZMA2: chunk=128MB → ×64 = 8GB; 1GB dict → 16GB (cap).
    assert_eq!(
        compress::auto_solid(info(Format::SevenZip), Some(Method::Lzma2), 32 * MB),
        1 << 33
    );
    assert_eq!(
        compress::auto_solid(info(Format::SevenZip), Some(Method::Lzma2), 1 << 30),
        1 << 34
    );
    // xz: auto = chunk (128MB для 32MB dict).
    assert_eq!(
        compress::auto_solid(info(Format::Xz), Some(Method::Lzma2), 32 * MB),
        128 * MB
    );
    // 7z+BZip2: dict2 округляется до 100000 → 900000<<7 = 115200000.
    assert_eq!(
        compress::auto_solid(info(Format::SevenZip), Some(Method::BZip2), 900_000),
        115_200_000
    );
}

#[test]
fn threads_max_per_method() {
    assert_eq!(
        compress::thread_max(info(Format::Zip), Some(Method::Deflate)),
        128
    );
    assert_eq!(
        compress::thread_max(info(Format::Xz), Some(Method::Lzma2)),
        512
    );
    assert_eq!(
        compress::thread_max(info(Format::SevenZip), Some(Method::Lzma)),
        2
    );
    assert_eq!(
        compress::thread_max(info(Format::BZip2), Some(Method::BZip2)),
        64
    );
    assert_eq!(
        compress::thread_max(info(Format::Tar), Some(Method::Gnu)),
        1
    );
    assert_eq!(
        compress::thread_max(info(Format::SevenZip), Some(Method::Ppmd)),
        1
    );
}

#[test]
fn mem_usage_cases() {
    // Уровень 0 → 1MB/1MB.
    assert_eq!(
        compress::mem_usage(info(Format::SevenZip), None, 0, u64::MAX, 8),
        (MB, MB)
    );
    // PPMd lvl5 dict16MB thr1: decomp = dict+2MB = 18MB; total = size+decomp.
    let d = compress::auto_dict(Method::Ppmd, 5);
    assert_eq!(
        compress::mem_usage(info(Format::SevenZip), Some(Method::Ppmd), 5, d, 1),
        (18 * MB, 18 * MB)
    );
    // BZip2 thr4: decomp=7MB; total = 10MB×4 (decomp НЕ входит).
    assert_eq!(
        compress::mem_usage(info(Format::BZip2), Some(Method::BZip2), 5, 900 << 10, 4),
        (40 * MB, 7 * MB)
    );
    // Zip Deflate lvl5 thr2: 4MB×2 + MT-оверхед 64MB×2 = 136MB; decomp=2MB.
    assert_eq!(
        compress::mem_usage(info(Format::Zip), Some(Method::Deflate), 5, 32 << 10, 2),
        (136 * MB, 2 * MB)
    );
    // LZMA2: просто > 0 и decomp = dict+2MB.
    let (t, de) = compress::mem_usage(info(Format::SevenZip), Some(Method::Lzma2), 5, 32 * MB, 8);
    assert_eq!(de, 34 * MB);
    assert!(t > de);
}

#[test]
fn mem_use_combo_and_bytes() {
    let items = compress::mem_use_items();
    assert_eq!(items[0], MemUse::Auto80);
    assert_eq!(items[1], MemUse::Percent(10));
    assert_eq!(items[10], MemUse::Percent(100));
    assert_eq!(items.len(), 44); // 1 + 10..100% + байты i=54..=86 (33)
    assert_eq!(compress::mem_use_display(MemUse::Auto80), "*  80%");
    assert_eq!(compress::mem_use_display(MemUse::Percent(50)), "50%");
    assert_eq!(compress::mem_use_display(MemUse::Bytes(1 << 30)), "1024 MB");
    // Bytes(ramSize) → Auto80 (Get_MemUse_Bytes).
    let (_, reduced, _) = compress::ram_info();
    assert_eq!(compress::mem_use_bytes(MemUse::Bytes(reduced), reduced), {
        let (_, _, auto) = compress::ram_info();
        auto
    });
}

#[test]
fn validate_on_ok_errors() {
    // Zip: не-ASCII пароль.
    assert!(matches!(
        compress::validate("a.zip", true, false, "пробел", "пробел", false, 0, u64::MAX),
        Err(ValidationError::PasswordAscii)
    ));
    // AES: длиннее 99.
    let long = "x".repeat(100);
    assert!(matches!(
        compress::validate("a.zip", true, true, &long, &long, false, 0, u64::MAX),
        Err(ValidationError::PasswordTooLong)
    ));
    // Пароли не совпадают (без ShowPassword).
    assert!(matches!(
        compress::validate("a.7z", false, false, "aa", "bb", false, 0, u64::MAX),
        Err(ValidationError::PasswordNotMatch)
    ));
    // ShowPassword → расхождение игнорируется.
    assert!(compress::validate("a.7z", false, false, "aa", "bb", true, 0, u64::MAX).is_ok());
    // Память выше лимита.
    assert!(matches!(
        compress::validate("a.7z", false, false, "", "", true, 100, 50),
        Err(ValidationError::MemBlocked { .. })
    ));
    // Пустой/неверный путь.
    assert!(matches!(
        compress::validate("  ", false, false, "", "", true, 0, u64::MAX),
        Err(ValidationError::IncorrectPath)
    ));
    // ОК.
    assert_eq!(
        compress::validate("Docs.7z", false, false, "", "", true, 10, 100),
        Ok(())
    );
}

#[test]
fn archive_name_from_archive_name_cpp() {
    // Один файл «имя.расширение» → «имя» (ровно одна точка, не первая).
    assert_eq!(
        compress::default_archive_stem(&["abc.txt".into()], false, "Docs"),
        "abc"
    );
    // Несколько точек или точка первая — имя остаётся как есть
    // (ArchiveName.cpp:62-70: dotPos > 0 && второй точки нет).
    assert_eq!(
        compress::default_archive_stem(&["a.b.c".into()], false, "Docs"),
        "a.b.c"
    );
    assert_eq!(
        compress::default_archive_stem(&[".bashrc".into()], false, "Docs"),
        ".bashrc"
    );
    assert_eq!(
        compress::default_archive_stem(&["noext".into()], false, "Docs"),
        "noext"
    );
    // Папка → её СОБСТВЕННОЕ имя; несколько файлов → имя род. папки.
    assert_eq!(
        compress::default_archive_stem(&["src".into()], true, "Docs"),
        "src"
    );
    assert_eq!(
        compress::default_archive_stem(&["a.txt".into(), "b.txt".into()], false, "Docs"),
        "Docs"
    );
    // Пустые пути/пустое имя папки → «Archive».
    assert_eq!(
        compress::default_archive_stem(&["x.txt".into(), "y.txt".into()], false, ""),
        "Archive"
    );
    assert_eq!(
        compress::default_archive_stem(&[] as &[String], false, "Docs"),
        "Archive"
    );
    // Замена расширения (SetArchiveName2 / IsSFX).
    assert_eq!(compress::replace_arc_ext("Docs", "7z"), "Docs.7z");
    assert_eq!(compress::replace_arc_ext("Docs.7z", "zip"), "Docs.zip");
    assert_eq!(compress::replace_arc_ext("Docs.zip", "exe"), "Docs.exe");
    assert_eq!(compress::replace_arc_ext("Docs.exe", "7z"), "Docs.7z");
    // Неизвестное расширение не трогается — добавляется новое.
    assert_eq!(compress::replace_arc_ext("abc.txt", "tar"), "abc.txt.tar");
}

// ───────────────────── dialogs/add_archive.rs ─────────────────────

fn dlg() -> AddArchiveState {
    AddArchiveState::new("/home/user/Docs".to_string(), "Docs.7z".to_string())
}

#[test]
fn dialog_defaults() {
    let d = dlg();
    assert_eq!(d.info().format, Format::SevenZip);
    assert_eq!(d.level_value(), 5);
    assert_eq!(d.resolved_method(), None); // auto
    assert_eq!(d.resolved_dict(), 1 << 25); // auto LZMA2 lvl5 = 32MB
    assert_eq!(d.name, "Docs.7z");
    assert!(d.mem().0 > 0);
}

#[test]
fn format_change_resets_and_replaces_ext() {
    let mut d = dlg();
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Method(1)); // выбрали метод
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Dict(2));
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Format(5)); // Zip
    assert_eq!(d.info().format, Format::Zip);
    assert_eq!(d.name, "Docs.zip"); // replace_arc_ext
    assert_eq!(d.method, 0); // сброс на auto
    assert_eq!(d.dict, 0);
    // Tar: уровни один «Store», методы GNU/POSIX.
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Format(3));
    assert_eq!(d.name, "Docs.tar");
    assert_eq!(compress::level_items(d.info()).len(), 1);
    assert_eq!(d.method_items().len(), 2);
}

#[test]
fn sfx_toggle_switches_exe() {
    let mut d = dlg();
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Sfx);
    assert!(d.sfx);
    assert_eq!(d.name, "Docs.exe"); // CheckSFXNameChange
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Sfx);
    assert_eq!(d.name, "Docs.7z");
}

#[test]
fn ok_validation_blocks_and_passes() {
    let mut d = dlg();
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Password1("aa".to_string()));
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Password2("bb".to_string()));
    assert!(matches!(
        zfm_ui::dialogs::add_update(&mut d, AddMsg::Ok),
        Outcome::Invalid
    ));
    assert_eq!(d.error, ValidationError::PasswordNotMatch.message());
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Password2("aa".to_string()));
    match zfm_ui::dialogs::add_update(&mut d, AddMsg::Ok) {
        Outcome::Ok { arc_path } => {
            assert_eq!(arc_path, "/home/user/Docs/Docs.7z");
        }
        _ => panic!("OK должен пройти"),
    }
    // Cancel → Cancel.
    assert!(matches!(
        zfm_ui::dialogs::add_update(&mut d, AddMsg::Cancel),
        Outcome::Cancel
    ));
}

#[test]
fn mem_recalc_on_level_change() {
    let mut d = dlg();
    let before = d.mem();
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Level(0)); // Store
    assert_eq!(d.mem(), (MB, MB)); // lvl=0 → 1MB/1MB
    assert_ne!(d.mem(), before);
    let _ = (K_SOLID_NO, K_SOLID_FULL);
}

#[test]
fn dialog_state_machine_roundtrip() {
    // App: VerbCompress → диалог открыт; OK → статус + закрыт.
    let mut app = App::default();
    if app.panels[0].entries.is_empty() {
        return; // пустая ФС — контекст нечего собирать
    }
    app.panels[0].selection.select_one(0);
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::VerbCompress));
    assert!(app.add_dialog.is_some(), "диалог должен открыться");
    // Модальность: посторонние сообщения игнорируются.
    let _ = app.update_impl(Message::SplitterMoved(0.5));
    assert!(app.add_dialog.is_some());
    // Esc закрывает.
    let _ = app.update_impl(Message::DialogEvent(iced::keyboard::Event::KeyPressed {
        key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
        modified_key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
        physical_key: iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::Escape),
        location: iced::keyboard::Location::Standard,
        modifiers: iced::keyboard::Modifiers::empty(),
        repeat: false,
        text: None,
    }));
    assert!(app.add_dialog.is_none());
    // Открыть заново, OK → статус «Compressing to …» + диалог консольной операции
    // (Progress при найденном 7z, Confirm «не найден» — без env-гонок; Task в
    // тесте не поллим — worker-поток не запускается).
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::VerbCompress));
    assert!(app.add_dialog.is_some());
    // 1 поток — чтобы память прошла лимит даже на малой RAM.
    let _ = app.update_impl(Message::AddArchive(AddMsg::Threads(1)));
    let _ = app.update_impl(Message::AddArchive(AddMsg::Ok));
    assert!(app.add_dialog.is_none());
    assert!(
        app.status.starts_with("Compressing to "),
        "статус: {}",
        app.status
    );
    assert!(
        matches!(
            app.m4,
            Some(M4Dialog::Progress(_)) | Some(M4Dialog::Confirm(_))
        ),
        "диалог консольной операции"
    );
    // Без выделения — статус «Select some files», диалог не открывается.
    app.panels[0].selection.clear();
    let _ = app.update_impl(Message::Menu(zfm_core::menu::Cmd::VerbCompress));
    assert!(app.add_dialog.is_none());
}

// ─────────────────── Регрессия: построение вьюшки ───────────────────

#[test]
fn add_view_builds_for_all_formats_and_levels() {
    // 2026-11-24: значения solid_items (размеры 2^20..2^36) вьюшка трактовала
    // как log2 («1u64 << размер») → паника «attempt to shift left with overflow»
    // при открытии «Add to Archive» (падение на Windows). Вьюшка должна
    // строиться для всех форматов и уровней.
    for f in 0..compress::FORMATS.len() {
        let mut d = AddArchiveState::new("C:/tmp".to_string(), "a.7z".to_string());
        zfm_ui::dialogs::add_update(&mut d, AddMsg::Format(f));
        for lvl in 0..=9 {
            zfm_ui::dialogs::add_update(&mut d, AddMsg::Level(lvl));
            let _ = zfm_ui::dialogs::add_view::<AddMsg>(&d, |m| m);
        }
    }
}

#[test]
fn find_7z_in_searches_build_folder() {
    // 2026-11-24: Windows ищет консольный 7z в папке билда (рядом с бинарником).
    let dir = std::env::temp_dir().join(format!("zfm_7zfind_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(compress::find_7z_in(&dir), None);
    let name = compress::SEVEN_Z_EXE_NAMES[0];
    std::fs::write(dir.join(name), b"stub").unwrap();
    assert_eq!(compress::find_7z_in(&dir), Some(dir.join(name)));
    let _ = std::fs::remove_dir_all(&dir);
}

// ─────────────────── Проход 2: аргументы и запуск консольного 7z ───────────────────

#[test]
fn build_add_args_maps_dialog_state() {
    // Резолверы диалога → свитчи 7z (a/-t/-mx/-mm/-md/-ms/-mmt/-p/-mhe/-v/…).
    let mut d = AddArchiveState::new("/tmp".to_string(), "Docs.7z".to_string());
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Format(0)); // 7z
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Level(0)); // 0 - Store
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Threads(1));
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Password1("secret".to_string()));
    // enc_names дефолтен в true → -mhe=on; DelAfter/Volume/Params — доп. свитчи.
    zfm_ui::dialogs::add_update(&mut d, AddMsg::DelAfter);
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Volume("8g".to_string()));
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Params("-mmt=on".to_string()));
    let args = zfm_app::build_add_args(&d, "/tmp/Docs.7z", &["a.txt".to_string()]);
    assert_eq!(args[0], "a");
    assert!(args.contains(&"-t7z".to_string()), "{args:?}");
    assert!(args.contains(&"-mx=0".to_string()), "{args:?}");
    assert!(
        args.contains(&"-mm=Copy".to_string()),
        "Store → Copy: {args:?}"
    );
    assert!(args.contains(&"-mmt=1".to_string()), "{args:?}");
    assert!(args.contains(&"-psecret".to_string()), "{args:?}");
    assert!(args.contains(&"-mhe=on".to_string()), "{args:?}");
    assert!(args.contains(&"-v8g".to_string()), "{args:?}");
    assert!(args.contains(&"-sdel".to_string()), "{args:?}");
    assert!(
        args.contains(&"-mmt=on".to_string()),
        "доп. params: {args:?}"
    );
    assert!(args.iter().any(|a| a.starts_with("-ms=")), "{args:?}");
    assert!(args.iter().any(|a| a.starts_with("-md=")), "{args:?}");
    assert!(args.contains(&"/tmp/Docs.7z".to_string()), "{args:?}");
    assert_eq!(args.last().unwrap(), "a.txt");
    // Zip + AES256 → -mem=AES256; update_mode ≠ 0 → режим u.
    zfm_ui::dialogs::add_update(&mut d, AddMsg::Format(compress::format_index(Format::Zip)));
    zfm_ui::dialogs::add_update(&mut d, AddMsg::EncMethod(1));
    zfm_ui::dialogs::add_update(&mut d, AddMsg::UpdateMode(1));
    let args = zfm_app::build_add_args(&d, "/tmp/Docs.zip", &["a.txt".to_string()]);
    assert!(args.contains(&"-tzip".to_string()), "{args:?}");
    assert!(args.contains(&"-mem=AES256".to_string()), "{args:?}");
    assert_eq!(args[0], "u");
}

#[cfg(unix)]
#[test]
fn run_7z_jobs_via_sh() {
    // Потоковая обвязка: успех → хвост вывода; ошибка → последние строки + стоп.
    let sh = std::path::PathBuf::from("/bin/sh");
    let (ok, summary) = zfm_app::run_7z_jobs(
        &sh,
        &[(
            vec!["-c".into(), "echo 'Everything is Ok'".into(), "sh".into()],
            None,
        )],
    );
    assert!(ok, "{summary}");
    assert_eq!(summary, "Everything is Ok");
    let (ok, summary) = zfm_app::run_7z_jobs(
        &sh,
        &[
            (
                vec!["-c".into(), "echo ok; exit 0".into(), "sh".into()],
                None,
            ),
            (
                vec![
                    "-c".into(),
                    "echo line1; echo line2; exit 3".into(),
                    "sh".into(),
                ],
                None,
            ),
            (vec!["-c".into(), "echo never".into(), "sh".into()], None),
        ],
    );
    assert!(!ok);
    assert!(
        summary.contains("line1") && summary.contains("line2"),
        "{summary}"
    );
    assert!(
        !summary.contains("never"),
        "ошибка должна останавливать очередь"
    );
}

// ─────────────────── Проход 3: архив как папка (7z l -slt) ───────────────────

const SLT_SAMPLE: &str = "\
Path = out.7z
Type = 7z
Physical Size = 192
Headers Size = 174
Method = LZMA2:12
Solid = +
Blocks = 1

----------
Path = dir
Size = 0
Packed Size = 0
Modified = 2026-11-24 21:54:40
Attributes = D drwxr-xr-x
CRC = 
Encrypted = -
Method = 
Block = 

Path = b.bin
Size = 2
Packed Size = 18
Modified = 2026-11-24 21:54:41
Attributes = A -rw-r--r--
CRC = 46EA081F
Encrypted = -
Method = LZMA2:12
Block = 0

Path = dir/a.txt
Size = 12
Packed Size = 16
Modified = 2026-11-24 21:54:42
Attributes = A -rw-r--r--
CRC = 94839829
Encrypted = -
Method = LZMA2:12
Block = 0

Path = dir/sub
Size = 0
Packed Size = 0
Modified = 2026-11-24 21:54:43
Attributes = D drwxr-xr-x
CRC = 
Encrypted = -
Method = 
Block = 
";

#[test]
fn parse_slt_reads_entries() {
    let items = compress::parse_slt(SLT_SAMPLE);
    assert_eq!(items.len(), 4, "{items:?}");
    assert_eq!(items[0].rel, "dir");
    assert!(items[0].is_dir);
    assert_eq!(items[1].rel, "b.bin");
    assert!(!items[1].is_dir);
    assert_eq!(items[1].size, 2);
    // Блок архива (до «----------») не попадает в записи.
    assert!(items.iter().all(|it| it.rel != "out.7z"));
    // Время парсится в SystemTime.
    assert!(items[1].modified.is_some());
}

#[test]
fn archive_children_and_relatives() {
    use zfm_core::model::{ArchiveState, PanelState};
    let state = ArchiveState {
        arc_path: std::path::PathBuf::from("/tmp/out.7z"),
        type_hint: None,
        items: compress::parse_slt(SLT_SAMPLE),
        cwd: String::new(),
        outer: None,
    };
    let kids = state.children();
    let names: Vec<&str> = kids.iter().map(|e| e.name.as_str()).collect();
    // Корень: папка dir + файл b.bin (дети dir/sub не всплывают).
    assert_eq!(names, vec!["dir", "b.bin"], "{names:?}");
    assert!(kids[0].is_dir && !kids[1].is_dir);
    // Внутри dir/: подпапка sub + файл a.txt.
    let mut p = PanelState::default();
    p.enter_archive(state.clone());
    assert!(p.archive_cd("dir"));
    let kids = &p.entries;
    let names: Vec<&str> = kids.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["sub", "a.txt"], "{names:?}");
    let arc = p.archive.as_ref().unwrap();
    assert_eq!(arc.cwd, "dir/");
    assert_eq!(arc.rel_of("a.txt"), "dir/a.txt");
    // Вверх: dir/sub → dir → корень → выход (false).
    assert!(p.archive_cd("sub"));
    assert_eq!(p.archive.as_ref().unwrap().cwd, "dir/sub/");
    assert!(p.archive_up());
    assert_eq!(p.archive.as_ref().unwrap().cwd, "dir/");
    assert!(p.archive_up());
    assert_eq!(p.archive.as_ref().unwrap().cwd, "");
    assert!(!p.archive_up());
    // Ложный вход не меняет папку.
    assert!(!p.archive_cd("nope"));
}

#[cfg(unix)]
#[test]
fn list_archive_live_via_7z() {
    // Живой круговой тест, если консольный 7z доступен (иначе — пропуск).
    let Some(exe) = compress::find_7z() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("zfm_listarc_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("f.txt"), b"hello").unwrap();
    let arc = dir.join("t.7z");
    let out = compress::run_7z(
        &exe,
        &["a", arc.to_str().unwrap(), "f.txt", "sub"],
        Some(&dir),
    )
    .unwrap();
    assert!(out.status.success());
    let items = compress::list_archive(&exe, &arc, None, None)
        .expect("листинг")
        .items;
    let rels: Vec<&str> = items.iter().map(|i| i.rel.as_str()).collect();
    assert!(rels.contains(&"f.txt"), "{rels:?}");
    assert!(rels.contains(&"sub"), "{rels:?}");
    let f = items.iter().find(|i| i.rel == "f.txt").unwrap();
    assert_eq!(f.size, 5);
    assert!(!f.is_dir);
    let _ = std::fs::remove_dir_all(&dir);
}

// ─────────────── Проход 4: пароль/шапка/Extract/вложенные ───────────────

#[test]
fn parse_slt_full_header_and_items() {
    let sample = "Path = t.7z\nType = 7z\nPhysical Size = 123\nMethod = LZMA2:12\n----------\nPath = a.txt\nSize = 1\nAttributes = A\n";
    let l = compress::parse_slt_full(sample);
    assert!(l.header.iter().any(|(k, v)| k == "Type" && v == "7z"));
    assert!(l.header.iter().any(|(k, _)| k == "Physical Size"));
    assert!(l.header.iter().any(|(k, _)| k == "Method"));
    assert_eq!(l.items.len(), 1);
    assert_eq!(l.items[0].rel, "a.txt");
}

#[test]
fn is_password_error_detects() {
    assert!(compress::is_password_error(
        "ERROR: x.7z : Cannot open encrypted archive. Wrong password?"
    ));
    assert!(compress::is_password_error("Headers Error"));
    assert!(compress::is_password_error("Enter password"));
    assert!(!compress::is_password_error("Cannot open file as archive"));
}

#[test]
fn extract_dialog_state_machine_pass4() {
    use zfm_ui::dialogs::{ExtractDialogState, ExtractMsg, Outcome, extract_update};
    let mut st = ExtractDialogState::new("/tmp/out".to_string(), String::new());
    assert_eq!(st.path_mode, 0);
    assert!(matches!(
        extract_update(&mut st, ExtractMsg::NameEnable),
        Outcome::None
    ));
    assert!(st.name_enable);
    let _ = extract_update(&mut st, ExtractMsg::PathMode(1));
    let _ = extract_update(&mut st, ExtractMsg::OverwriteMode(2));
    let _ = extract_update(&mut st, ExtractMsg::ElimDup);
    let _ = extract_update(&mut st, ExtractMsg::NtSecurity);
    let _ = extract_update(&mut st, ExtractMsg::Password("pw".to_string()));
    assert!(st.path_mode == 1 && st.overwrite_mode == 2 && st.elim_dup && st.nt_security);
    assert_eq!(st.password, "pw");
    match extract_update(&mut st, ExtractMsg::Ok) {
        Outcome::Ok { arc_path } => assert_eq!(arc_path, "/tmp/out"),
        _ => panic!("Ok-исход ожидался"),
    }
    assert!(matches!(
        extract_update(&mut st, ExtractMsg::Cancel),
        Outcome::Cancel
    ));
}

#[test]
fn list_archive_password_live() {
    use std::process::Command;
    let Some(exe) = compress::find_7z() else {
        return;
    };
    let d = std::env::temp_dir().join(format!("zfm_pw_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("s.txt"), b"secret").unwrap();
    let arc = d.join("enc.7z");
    let out = Command::new(&exe)
        .args(["a", "-t7z", "-pSECRET", "-mhe=on"])
        .arg(&arc)
        .arg("s.txt")
        .current_dir(&d)
        .output()
        .unwrap();
    assert!(out.status.success());
    // Без пароля — быстрая ошибка («-p» пустой = не зависать на tty).
    let err = compress::list_archive(&exe, &arc, None, None)
        .unwrap_err()
        .to_string();
    assert!(compress::is_password_error(&err), "{err}");
    // С паролем — листинг работает, шапка на месте.
    let listing = compress::list_archive(&exe, &arc, None, Some("SECRET")).unwrap();
    assert!(listing.items.iter().any(|i| i.rel == "s.txt"));
    assert!(!listing.header.is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn nested_archive_outer_chain() {
    use zfm_core::model::{ArchiveState, PanelState};
    let mk = |p: &str| ArchiveState {
        arc_path: std::path::PathBuf::from(p),
        type_hint: None,
        items: compress::parse_slt(SLT_SAMPLE),
        cwd: String::new(),
        outer: None,
    };
    let mut inner = mk("/tmp/inner.7z");
    inner.outer = Some(Box::new(mk("/tmp/outer.7z")));
    let mut p = PanelState::default();
    p.enter_archive(inner);
    // Из корня — archive_up false: выход из вложенного = возврат во внешний.
    assert!(!p.archive_up());
    assert!(p.archive.as_ref().unwrap().outer.is_some());
}

#[test]
fn find_7z_in_path_walks_path_dirs() {
    use std::ffi::OsStr;
    let base = std::env::temp_dir().join(format!("zfm_fpath_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let d_empty = base.join("empty");
    let d_have = base.join("have");
    std::fs::create_dir_all(&d_empty).unwrap();
    std::fs::create_dir_all(&d_have).unwrap();
    let exe_name = compress::SEVEN_Z_EXE_NAMES[0];
    // В первой папке PATH — нет, во второй — есть.
    assert!(compress::find_7z_in(&d_empty).is_none());
    std::fs::write(d_have.join(exe_name), b"fake").unwrap();
    let path_value = std::env::join_paths([&d_empty, &d_have]).unwrap();
    assert_eq!(
        compress::find_7z_in_path(&path_value),
        Some(d_have.join(exe_name))
    );
    // Пустой PATH — не найден.
    assert!(compress::find_7z_in_path(OsStr::new("")).is_none());
    let only_empty = std::env::join_paths([&d_empty]).unwrap();
    assert!(compress::find_7z_in_path(&only_empty).is_none());
    let _ = std::fs::remove_dir_all(&base);
}

// ─── Баг Windows 2026-11-25: «спрашивает пароль и архив не создаётся» ───
// Корень: пустой `-p` на КОМАНДАХ ЗАПИСИ включает шифрование вывода →
// 7z печатает «Enter password:» и виснет вечно (живьём на 7z 25.01).

#[test]
fn apply_password_read_cmds_always_get_p() {
    for cmd in ["l", "x", "e", "t"] {
        let mut jobs = vec![(vec![cmd.to_string(), "a.7z".into()], None)];
        zfm_app::apply_password(&mut jobs, "");
        assert_eq!(
            jobs[0].0.last().map(String::as_str),
            Some("-p"),
            "{cmd}: пустой -p обязателен (fail-fast, без запроса)"
        );
        let mut jobs = vec![(vec![cmd.to_string(), "a.7z".into()], None)];
        zfm_app::apply_password(&mut jobs, "s3cret");
        assert_eq!(jobs[0].0.last().map(String::as_str), Some("-ps3cret"));
    }
}

#[test]
fn apply_password_write_cmds_only_with_password() {
    for cmd in ["a", "u", "d", "rn"] {
        // Пустой пароль → -p НЕ добавляем (иначе 7z виснет на запросе
        // шифрования — баг «архив не создаётся»).
        let mut jobs = vec![(vec![cmd.to_string(), "x.7z".into(), "f.txt".into()], None)];
        zfm_app::apply_password(&mut jobs, "");
        assert!(
            !jobs[0].0.iter().any(|a| a.starts_with("-p")),
            "{cmd}: пустой -p добавлять НЕЛЬЗЯ (hang)"
        );
        // Непустой пароль → -p нужен (обновление зашифрованного архива).
        let mut jobs = vec![(vec![cmd.to_string(), "x.7z".into(), "f.txt".into()], None)];
        zfm_app::apply_password(&mut jobs, "s3cret");
        assert_eq!(
            jobs[0].0.last().map(String::as_str),
            Some("-ps3cret"),
            "{cmd}"
        );
    }
}

#[test]
fn apply_password_keeps_explicit_p() {
    // Создание архива с шифрованием: свой -p (password1) не перетирается.
    let mut jobs = vec![(
        vec!["a".into(), "-psecret".into(), "x.7z".into(), "f".into()],
        None,
    )];
    zfm_app::apply_password(&mut jobs, "other");
    assert_eq!(
        jobs[0].0.iter().filter(|a| a.starts_with("-p")).count(),
        1,
        "должен остаться ровно один -p"
    );
    assert!(jobs[0].0.contains(&"-psecret".to_string()));
}

#[test]
fn live_7z_write_without_password_does_not_hang() {
    // Интеграционный с реальным 7z: команда записи `a` с пустым паролем
    // обязана завершиться и создать архив (регрессия вечного виса).
    // Без установленного 7z тест пропускается.
    let Some(exe) = compress::find_7z() else {
        eprintln!("7z не найден — пропуск live-теста");
        return;
    };
    let base = std::env::temp_dir().join(format!("zfm_pwd_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("data")).unwrap();
    std::fs::write(base.join("data/f.txt"), "hello").unwrap();
    let mut jobs = vec![(
        vec![
            "a".into(),
            base.join("out.7z").to_string_lossy().into_owned(),
            "data/f.txt".into(),
        ],
        Some(base.clone()),
    )];
    zfm_app::apply_password(&mut jobs, "");
    let (tx, rx) = std::sync::mpsc::channel();
    let jobs2 = jobs.clone();
    std::thread::spawn(move || {
        let _ = tx.send(zfm_app::run_7z_jobs(&exe, &jobs2));
    });
    match rx.recv_timeout(std::time::Duration::from_secs(30)) {
        Ok((ok, summary)) => {
            assert!(ok, "a без пароля: {summary}");
            assert!(base.join("out.7z").exists(), "архив не создан");
        }
        Err(_) => panic!("7z завис на команде записи («Enter password:») — баг вернулся"),
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn apply_password_finds_command_after_flags() {
    // Защита: команда может идти после свитчов — read-команда всё равно
    // должна получить -p (иначе вис на запросе пароля шифрованного архива).
    let mut jobs = vec![(
        vec!["-bd".to_string(), "l".to_string(), "a.7z".to_string()],
        None,
    )];
    zfm_app::apply_password(&mut jobs, "");
    assert_eq!(jobs[0].0.last().map(String::as_str), Some("-p"));
    let mut jobs = vec![(
        vec!["-bd".to_string(), "a".to_string(), "x.7z".to_string()],
        None,
    )];
    zfm_app::apply_password(&mut jobs, "");
    assert!(!jobs[0].0.iter().any(|a| a.starts_with("-p")));
}
