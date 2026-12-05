//! Каркас приложения: окно, меню-бар, тулбары, панели (одна/две, F9),
//! адресные строки, списки файлов, статус-бары панелей.
//!
//! Панели: `CPanel` (Panel.h:355-444), переключение F9 = `SwitchOnOffOnePanel`
//! (App.cpp:358-380): скрывается НЕфокусная панель, состояние её сохраняется.
//! Сплиттер 4 px с ratio (FM.cpp:130-185). Списки — реальная ФС (`std::fs`).

use std::path::PathBuf;

use iced::keyboard;
use iced::widget::{column, container, row};
use iced::{Element, Length, Size, Subscription, Task};

use zfm_core::menu::{self, Cmd, MenuCtx};
use zfm_core::model::FolderHistory;
use zfm_core::model::PanelState;
use zfm_core::model::Prefs;
use zfm_core::model::SortProp;
use zfm_core::model::{ColId, FS_COLUMNS};
use zfm_core::strings as s;
use zfm_core::{compress, fs, hash};
use zfm_ui::details_list;
use zfm_ui::dialogs::{AddArchiveState, AddMsg};
use zfm_ui::dialogs::{FoldersDialogMsg, FoldersDialogState};
use zfm_ui::dialogs::{M4Dialog, M4Msg};
use zfm_ui::menu_bar::MenuBar;
use zfm_ui::theme;
use zfm_ui::widgets as cols_menu;
use zfm_ui::widgets::Splitter;
use zfm_ui::widgets::address_bar;
use zfm_ui::widgets::panel_status;
use zfm_ui::widgets::toolbar;

pub struct App {
    pub panels: [PanelState; 2],
    /// LastFocusedPanel (App.cpp:309-310).
    pub focused: usize,
    /// NumPanels (1..=2; kNumDefaultPanels = 1, FM.cpp:129).
    pub num_panels: usize,
    /// Позиция сплиттера (g_SplitterPos, FM.cpp:189).
    pub splitter_pos: f32,
    /// Глобальная история папок (Alt+F12; CFolderHistory, AppState.h:41).
    pub folder_history: FolderHistory,
    pub prefs: Prefs,
    pub fast_folders: Vec<String>,
    /// Строка операции в статус-баре (M3: «Compressing to … (UI only)»).
    pub status: String,
    pub home: String,
    /// Открытый диалог «Folders History» (Alt+F12).
    pub folders_dialog: Option<FoldersDialogState>,
    /// Открытый диалог «Add to Archive» (Cmd::VerbCompress).
    pub add_dialog: Option<AddArchiveState>,
    /// M4-диалоги (Confirm/CopyTo/Split/Combo/Props/Checksum/Options/About).
    pub m4: Option<M4Dialog>,
    /// Подтверждаемое действие (Delete / Split при ≥100 томах).
    pending: Option<PendingOp>,
    /// Copy(true) = Move To (F6): запоминаем режим до OK диалога.
    m4_move_flag: Option<bool>,
    /// База имени для Combine.
    combine_stem: Option<String>,
    /// Архив для почты после успешного сжатия (EMailMode, Update.cpp:1704).
    email_after: Option<PathBuf>,
    /// Временный файл для просмотра из архива (извлечён → открыт ассоциацией).
    view_temp: Option<PathBuf>,
    /// Открытый диалог «Extract» (IDD_EXTRACT).
    pub extract_dialog: Option<zfm_ui::dialogs::ExtractDialogState>,
    /// Пароль архива (для -p; пустой = не спрашивать — fail-fast).
    archive_password: Option<String>,
    /// Отложенная операция для повтора с паролем.
    retry: Option<RetryOp>,
    /// Последний запуск 7z (для повтора с паролем).
    last_op: Option<RetryOp>,
    /// Панель, на которую операция влияет (для refresh; Copy → в другой архив).
    op_panel: usize,
    /// Внешнее состояние архива при входе во вложенный архив.
    nested_outer: Option<zfm_core::model::ArchiveState>,
    /// Извлечённый файл вложенного архива (открыть после «Nested»).
    nested_tmp: Option<PathBuf>,
    /// Текущие модификаторы клавиатуры (для Ctrl/Shift+кликов в диалоге).
    pub modifiers: keyboard::Modifiers,
}

/// Отложенная операция консольного 7z (повтор с паролем / вложенный архив).
#[derive(Debug, Clone)]
enum RetryOp {
    Jobs {
        op: &'static str,
        jobs: Vec<(Vec<String>, Option<PathBuf>)>,
    },
    List {
        panel: usize,
        arc_path: PathBuf,
        type_hint: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub enum Message {
    /// Команда меню/тулбара.
    Menu(Cmd),
    /// События панели (индекс = 0..2).
    Panel(usize, PanelMsg),
    /// Сплиттер перетащили на новую позицию (px).
    SplitterMoved(f32),
    /// Событие клавиатуры (keyboard::listen): Esc/Enter/Delete/Ctrl+A в
    /// модальных диалогах + трекинг модификаторов.
    DialogEvent(keyboard::Event),
    /// События диалога «Folders History».
    FoldersDialog(FoldersDialogMsg),
    /// События диалога «Add to Archive» (IDD_COMPRESS).
    AddArchive(AddMsg),
    /// M4-диалоги.
    M4(M4Msg),
    /// Завершение операции консольного 7z (Test/Extract/Add) из worker-потока.
    ArchiveOpDone {
        op: &'static str,
        ok: bool,
        summary: String,
    },
    /// Тик прогресс-диалога: значения из compress::PROGRESS.
    ProgressTick,
    /// Листинг архива (`7z l -slt`) из worker-потока (OpenItemInside).
    ArchiveListed {
        panel: usize,
        arc_path: PathBuf,
        type_hint: Option<String>,
        result: Result<Vec<compress::ArcEntry>, String>,
    },
    /// События диалога Extract (IDD_EXTRACT).
    Extract(zfm_ui::dialogs::ExtractMsg),
    /// Тех. свойства архива из шапки `7z l -slt`.
    ArchiveProps {
        name: String,
        result: Result<Vec<(String, String)>, String>,
    },
}

/// Действие, ожидающее подтверждения в MessageBox (DeleteItems:241,
/// SplitConfirm: PanelSplitFile.cpp:293).
#[derive(Debug, Clone)]
enum PendingOp {
    Delete(Vec<String>),
    Split {
        src: std::path::PathBuf,
        out: std::path::PathBuf,
        sizes: Vec<u64>,
    },
    /// Перезапись при извлечении (Overwrite mode = «Ask»): готовые задачи.
    Extract(Vec<(Vec<String>, Option<PathBuf>)>),
}

#[derive(Debug, Clone)]
pub enum PanelMsg {
    /// Клик по строке списка (index = usize::MAX — пустое место).
    ListClick(usize, bool, bool),
    /// Двойной клик / активация строки.
    ListActivate(usize),
    /// Клик по заголовку колонки (OnColumnClick, PanelSort.cpp:248-252).
    ListHeader(ColId),
    /// Ресайз колонки: индекс FS_COLUMNS + новая ширина px (HDN_TRACK).
    ColWidth(usize, f32),
    AddressInput(String),
    AddressSubmit,
    /// Открыть/закрыть дропдаун крошек адресной строки.
    HistoryToggle,
    /// Выбор крошки в дропдауне (ComboBoxPaths, PanelFolderChange.cpp:620).
    CrumbPick(usize),
    /// ПКМ по заголовку колонки (x, y в координатах окна) →
    /// ShowColumnsContextMenu (Panel.cpp:721).
    HeaderCtx(f32, f32),
    /// Пункт меню заголовков — toggle видимости колонки (PanelItems.cpp:1400).
    ToggleColumn(ColId),
    /// Закрыть меню заголовков (клик вне / Esc).
    CloseColsMenu,
    /// ПКМ по списку (OnContextMenu, PanelMenu.cpp:1100): индекс строки
    /// (usize::MAX — пустое место) + позиция (x, y) в координатах окна.
    ContextMenu(usize, f32, f32),
}

impl Default for App {
    fn default() -> Self {
        let home = fs::startup_path();
        let mut app = Self {
            panels: [PanelState::default(), PanelState::default()],
            focused: 0,
            num_panels: 1,
            splitter_pos: 498.0, // ~половина окна 1000 px (см. NOTES)
            folder_history: FolderHistory::default(),
            prefs: Prefs::default(),
            fast_folders: vec![String::new(); 10], // MyLoadMenu.cpp:535 «-»
            status: String::new(),
            home: home.to_string_lossy().into_owned(),
            folders_dialog: None,
            add_dialog: None,
            m4: None,
            pending: None,
            m4_move_flag: None,
            combine_stem: None,
            email_after: None,
            view_temp: None,
            extract_dialog: None,
            archive_password: None,
            retry: None,
            last_op: None,
            op_panel: 0,
            nested_outer: None,
            nested_tmp: None,
            modifiers: keyboard::Modifiers::default(),
        };
        let path = home.clone();
        app.navigate(0, path);
        app.status = s::STATUS_READY.to_string(); // после navigate — как в 7zFM
        app
    }
}

impl App {
    /// Навигация панели + запись в глобальную историю
    /// (LoadFullPathAndShow, PanelFolderChange.cpp:406-409).
    fn navigate(&mut self, i: usize, path: PathBuf) {
        self.panels[i].navigate(path);
        let p = self.panels[i].path.clone();
        self.folder_history.add(p);
    }

    fn sort_request(&mut self, i: usize, prop: SortProp) {
        self.panels[i].sort.request(prop);
        self.panels[i].resort();
    }

    /// Переключение панелей F9 (CApp::SwitchOnOffOnePanel, App.cpp:358-380):
    /// прячется НЕфокусная; при включении вторая панель открывает
    /// стартовый путь (в оригинале — сохранённый из AppState).
    fn toggle_two_panels(&mut self) {
        if self.num_panels == 1 {
            self.num_panels = 2;
            let other = 1 - self.focused;
            if self.panels[other].path.as_os_str().is_empty() {
                let home = fs::startup_path();
                self.navigate(other, home);
            }
        } else {
            self.num_panels = 1;
        }
        self.prefs.two_panels = self.num_panels == 2;
    }

    fn handle_menu(&mut self, cmd: Cmd) -> Task<Message> {
        let i = self.focused;
        // Внутри архива ФС-мутации недоступны (как 7zFM для Split/Combine/…).
        if self.panels[i].archive.is_some()
            && matches!(
                cmd,
                Cmd::Split
                    | Cmd::Combine
                    | Cmd::Link
                    | Cmd::Comment
                    | Cmd::CreateFile
                    | Cmd::FileEdit
                    | Cmd::FlatView
                    | Cmd::AltStreams
            )
        {
            self.status = s::IDS_OPERATION_IS_NOT_SUPPORTED.to_string();
            return Task::none();
        }
        match cmd {
            Cmd::Exit => {
                // iced::exit() возвращает Task — обрабатывается в update_impl
            }
            Cmd::TwoPanels => self.toggle_two_panels(),
            Cmd::Refresh => {
                let path = self.panels[i].path.clone();
                if !path.as_os_str().is_empty() {
                    self.navigate(i, path);
                }
                self.status = s::STATUS_READY.to_string();
            }
            Cmd::OpenParentFolder => {
                if self.panels[i].archive.is_some() {
                    // В архиве: вверх по папкам; из корня вложенного — вернуться
                    // во внешний архив (цепочка, 7zFM); иначе — к файлу архива.
                    if !self.panels[i].archive_up() {
                        let outer = self.panels[i].archive.as_mut().and_then(|a| a.outer.take());
                        if let Some(outer) = outer {
                            self.panels[i].archive = Some(*outer);
                            let cwd = self.panels[i]
                                .archive
                                .as_ref()
                                .map(|a| a.cwd.clone())
                                .unwrap_or_default();
                            self.panels[i].archive_rebuild(&cwd);
                        } else if let Some(arc) = self.panels[i].archive.as_ref()
                            && let Some(parent) = fs::parent_path(&arc.arc_path.clone())
                        {
                            self.navigate(i, parent);
                        }
                    }
                } else if let Some(parent) = fs::parent_path(&self.panels[i].path) {
                    self.navigate(i, parent);
                }
            }
            Cmd::OpenRootFolder => {
                let root = fs::root_of(&self.panels[i].path);
                self.navigate(i, root);
            }
            Cmd::OpenBookmark(0) => {
                // M1: «Bookmark 1» → $HOME; настоящие закладки — super-mode.
                let home = PathBuf::from(self.home.clone());
                self.navigate(i, home);
            }
            Cmd::OpenBookmark(j) => {
                if let Some(p) = self.fast_folders.get(j as usize)
                    && !p.is_empty()
                {
                    self.navigate(i, PathBuf::from(p));
                }
            }
            // Сортировка — через SortItemsWithPropID (кнопка = повторное
            // нажатие переключает направление; размеры/даты — сначала
            // по убыванию) — PanelSort.cpp:220-245.
            Cmd::SortByName => self.sort_request(i, SortProp::Name),
            Cmd::SortByType => self.sort_request(i, SortProp::Extension),
            Cmd::SortByDate => self.sort_request(i, SortProp::MTime),
            Cmd::SortBySize => self.sort_request(i, SortProp::Size),
            Cmd::SortNone => self.sort_request(i, SortProp::NoProperty),
            Cmd::SelectAll => self.panels[i]
                .selection
                .select_all(self.panels[i].entries.len()),
            Cmd::DeselectAll => self.panels[i].selection.deselect_all(),
            Cmd::InvertSelection => self.panels[i]
                .selection
                .invert(self.panels[i].entries.len()),
            Cmd::Options => {
                self.m4 = Some(M4Dialog::Options(
                    zfm_ui::dialogs::OptionsState::from_prefs(&self.prefs),
                ));
            }
            Cmd::CopyTo | Cmd::MoveTo => {
                // OnCopy:565 (CCopyDialog: Title/Static/Info/Value).
                let move_mode = cmd == Cmd::MoveTo;
                let p = &self.panels[self.focused];
                if p.selected_names().is_empty() {
                    return Task::none();
                }
                let dest = if self.num_panels > 1 {
                    self.panels[1 - self.focused].path.clone()
                } else {
                    p.path.clone()
                };
                let info = self.items_info_string();
                self.m4_move_flag = Some(move_mode);
                self.m4 = Some(M4Dialog::CopyTo(zfm_ui::dialogs::CopyState {
                    move_mode,
                    dest: dest.to_string_lossy().into_owned(),
                    info,
                }));
            }
            Cmd::Delete => self.open_delete(),
            Cmd::Rename => self.start_rename(),
            Cmd::Split => self.open_split(),
            Cmd::Combine => self.open_combine(),
            Cmd::Properties => return self.open_props(),
            Cmd::About => {
                self.m4 = Some(M4Dialog::About(zfm_ui::dialogs::AboutState));
            }
            Cmd::OpenInside => return self.open_inside(None),
            Cmd::VerbTest => return self.run_test(),
            Cmd::VerbExtract => self.open_extract_dialog(),
            Cmd::VerbExtractHere => {
                let dest = self.panels[i].path.to_string_lossy().into_owned();
                let st = zfm_ui::dialogs::ExtractDialogState::new(
                    dest,
                    self.archive_password.clone().unwrap_or_default(),
                );
                return self.start_extract(&st);
            }
            Cmd::VerbExtractTo => return self.start_extract_to(),
            Cmd::VerbCompressTo7z => return self.start_quick_add("7z", false),
            Cmd::VerbCompressToZip => return self.start_quick_add("zip", false),
            Cmd::VerbCompressTo7zEmail => return self.start_quick_add("7z", true),
            Cmd::VerbCompressToZipEmail => return self.start_quick_add("zip", true),
            Cmd::VerbOpen => return self.open_inside(None),
            Cmd::VerbOpenAs(t) => return self.enter_archive(Some(t.to_string())),
            Cmd::VerbHashTest => return self.run_hash_test(),
            Cmd::VerbHashSha256File => self.run_sha256_file(),
            Cmd::HelpContents => self.run_help(),
            Cmd::Benchmark2 => return self.start_benchmark2(),
            Cmd::Crc32 => self.run_hash("CRC32"),
            Cmd::Crc64 => self.run_hash("CRC64"),
            Cmd::Xxh64 => self.run_hash("XXH64"),
            Cmd::Md5 => self.run_hash("MD5"),
            Cmd::Sha1 => self.run_hash("SHA1"),
            Cmd::Sha256 => self.run_hash("SHA256"),
            Cmd::Sha384 => self.run_hash("SHA384"),
            Cmd::Sha512 => self.run_hash("SHA512"),
            Cmd::Sha3_256 => self.run_hash("SHA3-256"),
            Cmd::Blake2sp => self.run_hash("BLAKE2sp"),
            Cmd::HashAll => self.run_hash("*"),
            Cmd::VerbHash(name) => self.run_hash(name),
            Cmd::VerbCompress | Cmd::VerbCompressEmail => {
                // EMailMode: после сжатия — отправка архива почтой (Update.cpp:1704).
                self.email_after = (cmd == Cmd::VerbCompressEmail).then(PathBuf::new);
                // AddToArchive (Panel.cpp:922): имя — CreateArchiveName
                // (ArchiveName.cpp:32) + расширение формата по умолчанию (.7z).
                let p = &self.panels[self.focused];
                let names = p.selected_names();
                if names.is_empty() {
                    // IDS_SELECT_FILES (укорочено): без выделения не открывается.
                    self.status = "Select some files".to_string();
                    return Task::none();
                }
                let any_dir = p
                    .selection
                    .items
                    .iter()
                    .any(|&i| p.entries.get(i).map(|e| e.is_dir) == Some(true));
                let folder_name = p
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let stem = compress::default_archive_stem(&names, any_dir, &folder_name);
                let name = compress::replace_arc_ext(&stem, "7z");
                let folder = p.path.to_string_lossy().into_owned();
                self.add_dialog = Some(AddArchiveState::new(folder, name));
            }
            Cmd::FoldersHistory => {
                // OnOpenFoldersHistory (PanelFolderChange.cpp:856-883):
                // список путей из CFolderHistory, SelectFirst.
                let items: Vec<String> = self
                    .folder_history
                    .entries
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                self.folders_dialog = Some(FoldersDialogState::new(items));
            }
            // Режим вида — per-panel (CListMode, App.cpp:316-318).
            Cmd::ViewLargeIcons => self.panels[i].view_mode = 0,
            Cmd::ViewSmallIcons => self.panels[i].view_mode = 1,
            Cmd::ViewList => self.panels[i].view_mode = 2,
            Cmd::ViewDetails => self.panels[i].view_mode = 3,
            // ───── M5: оставшиеся пункты меню ─────
            Cmd::Open => return self.open_focused(),
            Cmd::OpenInsideOne => return self.open_inside(Some("*".to_string())), // OpenItemInside("*")
            Cmd::OpenInsideParser => return self.open_inside(Some("#".to_string())), // OpenItemInside("#")
            Cmd::OpenOutside => self.open_outside_item(),
            Cmd::FileView => self.file_view(),
            Cmd::FileEdit => self.file_edit(),
            Cmd::Comment => self.open_prompt(zfm_ui::dialogs::PromptPurpose::Comment),
            Cmd::CreateFolder => self.open_prompt(zfm_ui::dialogs::PromptPurpose::CreateFolder),
            Cmd::CreateFile => self.open_prompt(zfm_ui::dialogs::PromptPurpose::CreateFile),
            Cmd::Select => self.open_prompt(zfm_ui::dialogs::PromptPurpose::Select),
            Cmd::Deselect => self.open_prompt(zfm_ui::dialogs::PromptPurpose::Deselect),
            Cmd::SelectByType => self.select_by_type(true),
            Cmd::DeselectByType => self.select_by_type(false),
            Cmd::Link => self.open_link(),
            Cmd::AltStreams => {} // серый всегда (NTFS-only, MyLoadMenu.cpp:677)
            Cmd::Diff => self.run_diff(),
            Cmd::VerEdit => self.run_ver(fs::VerCmd::Edit),
            Cmd::VerCommit => self.run_ver(fs::VerCmd::Commit),
            Cmd::VerRevert => self.run_ver(fs::VerCmd::Revert),
            Cmd::VerDiff => self.run_ver(fs::VerCmd::Diff),
            Cmd::FlatView => {
                let p = &mut self.panels[i];
                p.flat_view = !p.flat_view; // ChangeFlatMode (App.cpp)
                self.refresh_panel(i);
            }
            Cmd::TimeLevel(k) => {
                if let Some(level) = fs::TIME_LEVELS.get(k) {
                    fs::set_timestamp_level(*level);
                }
            }
            Cmd::TimeUtc => fs::set_timestamp_utc(!fs::timestamp_utc()), // MyLoadMenu.cpp:503-504
            Cmd::ToolbarArchive => {
                self.prefs.show_archive_toolbar = !self.prefs.show_archive_toolbar
            }
            Cmd::ToolbarStandard => {
                self.prefs.show_standard_toolbar = !self.prefs.show_standard_toolbar
            }
            Cmd::ToolbarLargeButtons => self.prefs.large_buttons = !self.prefs.large_buttons,
            Cmd::ToolbarShowText => self.prefs.show_buttons_text = !self.prefs.show_buttons_text,
            Cmd::AutoRefresh => self.prefs.auto_refresh = !self.prefs.auto_refresh,
            Cmd::SetBookmark(k) => self.set_bookmark(k as usize),
            Cmd::Benchmark => self.run_benchmark(),
            Cmd::TempDir => {
                let t = std::env::temp_dir(); // MyBrowseForTempFolder (BrowseDialog2.cpp:1853)
                self.navigate(i, t);
            }
            Cmd::ProgressTest => {
                // Dev-пункт проверки макета прогресс-диалога (super-mode).
                self.m4 = Some(M4Dialog::Progress(zfm_ui::dialogs::ProgressState {
                    title: "Progress".to_string(),
                    info: "Development preview (no operation).".to_string(),
                    started: std::time::Instant::now(),
                    pct: 0,
                    total: 0,
                    current: String::new(),
                }));
            }
            Cmd::Dismiss => {
                // Закрытие ПКМ-попапа списка (MenuOverlay публикует команду).
                for p in &mut self.panels {
                    p.context_menu = None;
                }
            }
        }
        Task::none()
    }

    /// События панели (OnCommand-поток, Panel.cpp).
    fn update_panel(&mut self, i: usize, msg: PanelMsg) -> Task<Message> {
        match msg {
            PanelMsg::ListClick(index, ctrl, shift) => {
                let n = self.panels[i].entries.len();
                let sel = &mut self.panels[i].selection;
                if index == usize::MAX {
                    sel.clear();
                } else if ctrl {
                    sel.toggle(index);
                } else if shift {
                    sel.select_range(index, n);
                } else {
                    sel.select_one(index);
                }
            }
            PanelMsg::ListActivate(index) => {
                let is_dir = self.panels[i].entries.get(index).map(|e| e.is_dir) == Some(true);
                if is_dir {
                    let mut p = self.panels[i].path.clone();
                    p.push(&self.panels[i].entries[index].name);
                    self.navigate(i, p);
                } else {
                    // Открытие файла/архива — OpenItem (M5: open_focused).
                    let sel = &mut self.panels[i].selection;
                    sel.select_one(index);
                    return self.open_focused();
                }
            }
            PanelMsg::ListHeader(col) => self.sort_request(i, col.sort_prop()),
            PanelMsg::AddressInput(v) => self.panels[i].address_input = v,
            PanelMsg::AddressSubmit => {
                let p = PathBuf::from(self.panels[i].address_input.trim());
                if p.is_dir() {
                    self.navigate(i, p);
                } else {
                    self.status = s::STATUS_READY.to_string();
                }
            }
            PanelMsg::HistoryToggle => self.panels[i].history_open = !self.panels[i].history_open,
            PanelMsg::CrumbPick(idx) => {
                let crumbs = self.panels[i].breadcrumbs();
                if let Some((_, _, p)) = crumbs.get(idx) {
                    let p = p.clone();
                    self.navigate(i, p);
                }
            }
            PanelMsg::HeaderCtx(x, y) => {
                // Контекстное меню колонок — только в режиме Details.
                if self.panels[i].view_mode == 3 {
                    self.panels[i].cols_menu = Some((x, y));
                }
            }
            PanelMsg::ColWidth(idx, w) => {
                // Ресайз границы колонки (HDN_TRACK): ширина фиксируется,
                // Name перестаёт быть гибкой (заполняет остаток).
                if idx < FS_COLUMNS.len() {
                    self.panels[i].col_w[idx] = w.max(30.0);
                }
            }
            PanelMsg::ToggleColumn(col) => {
                let Some(idx) = FS_COLUMNS.iter().position(|c| c.id == col) else {
                    return Task::none();
                };
                let p = &mut self.panels[i];
                p.cols_menu = None;
                if col == ColId::Name {
                    return Task::none(); // MF_GRAYED: Name не скрывается
                }
                p.visible_cols[idx] = !p.visible_cols[idx];
                if !p.visible_cols[idx] && p.sort.prop == col.sort_prop() {
                    // Скрытие сортируемой колонки → сброс kpidName asc
                    // (PanelItems.cpp:1430-1440).
                    p.sort.request(SortProp::Name);
                    p.resort();
                }
            }
            PanelMsg::CloseColsMenu => self.panels[i].cols_menu = None,
            PanelMsg::ContextMenu(index, x, y) => {
                // ПКМ активирует панель (WM_MOUSEACTIVATE в Win32).
                self.focused = i;
                // Win32: ПКМ по невыделенной строке — выделить её; по
                // выделенной — меню над текущим выделением.
                if index != usize::MAX && !self.panels[i].selection.contains(index) {
                    self.panels[i].selection.select_one(index);
                }
                self.panels[i].context_menu = Some((x, y));
            }
        }
        Task::none()
    }

    /// Обработка событий открытого диалога «Folders History».
    fn folders_dialog_update(&mut self, msg: FoldersDialogMsg) -> Task<Message> {
        let ctrl = self.modifiers.control();
        let Some(dlg) = self.folders_dialog.as_mut() else {
            return Task::none();
        };
        match msg {
            FoldersDialogMsg::Click(idx) => {
                if ctrl {
                    if !dlg.selected.remove(&idx) {
                        dlg.selected.insert(idx);
                    }
                } else {
                    dlg.selected.clear();
                    dlg.selected.insert(idx);
                }
                dlg.focus = Some(idx);
            }
            FoldersDialogMsg::Activate | FoldersDialogMsg::Ok => {
                // OK: пересборка истории при правках + BindToPathAndRefresh
                // (PanelFolderChange.cpp:867-881).
                let focus = dlg.focus;
                let changed = dlg.changed;
                let items = dlg.items.clone();
                self.folders_dialog = None;
                if changed {
                    self.folder_history.entries.clear();
                    for p in items.iter().rev() {
                        self.folder_history.add(PathBuf::from(p));
                    }
                }
                if let Some(idx) = focus
                    && let Some(p) = items.get(idx)
                {
                    let path = PathBuf::from(p);
                    if path.is_dir() {
                        self.navigate(self.focused, path);
                    }
                }
            }
            FoldersDialogMsg::Delete => {
                // DeleteIsAllowed: строки удаляются из списка
                // (пересборка истории — только при OK).
                let mut to_remove: Vec<usize> = dlg.selected.iter().copied().collect();
                to_remove.sort_unstable();
                for idx in to_remove.into_iter().rev() {
                    dlg.items.remove(idx);
                }
                dlg.selected.clear();
                dlg.changed = true;
                dlg.focus = if dlg.items.is_empty() { None } else { Some(0) };
                dlg.selected = dlg.focus.into_iter().collect();
            }
            FoldersDialogMsg::SelectAll => {
                dlg.selected = (0..dlg.items.len()).collect();
            }
            FoldersDialogMsg::Copy => {
                self.status = s::STATUS_READY.to_string();
            }
            FoldersDialogMsg::Cancel => {
                self.folders_dialog = None;
            }
            // Колесо по подложке — перехват, без действия.
            FoldersDialogMsg::Backdrop => {}
        }
        Task::none()
    }

    /// OnCopy:565 — Copy/Move To (F5/F6). dest: абсолютный или относительно
    /// текущей папки («Cannot copy files onto itself» при совпадении).
    fn do_copy(&mut self, dest: &str) -> Task<Message> {
        let move_mode = self.m4_move_flag.take().unwrap_or(false);
        let i = self.focused;
        let src_dir = self.panels[i].path.clone();
        let names = self.panels[i].selected_names();
        if names.is_empty() {
            return Task::none();
        }
        // Копирование/перемещение В архив (вторая панель открыта в архиве):
        // `7z a <arc> <имена>` из папки источника; move — с -sdel (Update.cpp).
        let other = 1 - i.min(1);
        if self.panels[i].archive.is_some() {
            // Из архива: CopyTo = извлечение в заданный путь (7zFM).
            let st = zfm_ui::dialogs::ExtractDialogState::new(
                dest.trim().to_string(),
                self.archive_password.clone().unwrap_or_default(),
            );
            return self.start_extract(&st);
        }
        if self.num_panels > 1 && self.panels[other].archive.is_some() {
            let arc_path = self.panels[other]
                .archive
                .as_ref()
                .unwrap()
                .arc_path
                .to_string_lossy()
                .into_owned();
            let mut args = vec!["a".to_string(), arc_path];
            args.extend(names.iter().cloned());
            if move_mode {
                args.push("-sdel".to_string());
            }
            self.op_panel = other;
            return self.start_7z("Add", vec![(args, Some(src_dir))]);
        }
        let mut dest_path = PathBuf::from(dest.trim());
        if !dest_path.is_absolute() {
            dest_path = src_dir.join(dest_path);
        }
        if dest_path == src_dir {
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: s::IDS_ERROR_CAPTION.to_string(),
                text: "Cannot copy files onto itself".to_string(),
                yes_no: false,
            }));
            return Task::none();
        }
        let mut ok = 0usize;
        let mut err = false;
        for name in &names {
            let from = src_dir.join(name);
            let to = dest_path.join(name);
            let r = if move_mode {
                fs::move_path(&from, &to)
            } else {
                fs::copy_recursively(&from, &to).map(|_| ())
            };
            match r {
                Ok(()) => ok += 1,
                Err(_) => err = true,
            }
        }
        self.refresh_panel(i);
        if self.num_panels > 1 {
            self.refresh_panel(1 - i);
        }
        self.status = if err {
            s::IDS_ERROR_DELETING.to_string()
        } else if move_mode {
            format!("Moved {ok} item(s)")
        } else {
            format!("Copied {ok} item(s)")
        };
        Task::none()
    }

    /// DeleteItems:112 — Del: подтверждение (тексты IDS) → удаление.
    fn open_delete(&mut self) {
        let i = self.focused;
        let names = self.panels[i].selected_names();
        if names.is_empty() {
            return;
        }
        let n = names.len();
        let first_dir = self.panels[i]
            .selection
            .items
            .iter()
            .next()
            .and_then(|&k| self.panels[i].entries.get(k))
            .map(|e| e.is_dir)
            == Some(true);
        let (title, text) = if n == 1 && first_dir {
            (
                s::IDS_CONFIRM_FOLDER_DELETE.to_string(),
                format!(
                    "Are you sure you want to delete the folder '{}' and all its contents?",
                    names[0]
                ),
            )
        } else if n == 1 {
            (
                s::IDS_CONFIRM_FILE_DELETE.to_string(),
                format!("Are you sure you want to delete '{}'?", names[0]),
            )
        } else {
            (
                s::IDS_CONFIRM_ITEMS_DELETE.to_string(),
                format!("Are you sure you want to delete these {n} items?"),
            )
        };
        self.pending = Some(PendingOp::Delete(names));
        self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
            title,
            text,
            yes_no: true,
        }));
    }

    /// Реальное удаление (std::fs; внутри архива — `7z d`: удаляет папку
    /// вместе с детьми, проверено живьём).
    fn do_delete(&mut self, names: &[String]) -> Task<Message> {
        let i = self.focused;
        if self.panels[i].archive.is_some() {
            let (arc_path, rels) = {
                let arc = self.panels[i].archive.as_ref().unwrap();
                (
                    arc.arc_path.to_string_lossy().into_owned(),
                    names.iter().map(|n| arc.rel_of(n)).collect::<Vec<_>>(),
                )
            };
            let mut args = vec!["d".to_string(), arc_path];
            args.extend(rels);
            self.op_panel = i;
            return self.start_7z("Delete", vec![(args, None)]);
        }
        let base = self.panels[i].path.clone();
        let mut ok = 0usize;
        let mut err = false;
        for name in names {
            match fs::delete_recursively(&base.join(name)) {
                Ok(()) => ok += 1,
                Err(_) => err = true,
            }
        }
        self.refresh_panel(i);
        self.status = if err {
            s::IDS_ERROR_DELETING.to_string()
        } else {
            format!("Deleted {ok} item(s)")
        };
        Task::none()
    }

    /// F2 — inline-редактор имени (RenameFile:478 → EditLabel).
    fn start_rename(&mut self) {
        let i = self.focused;
        let Some(k) = self.op_indices().into_iter().next() else {
            return;
        };
        let Some(e) = self.panels[i].entries.get(k) else {
            return;
        };
        let name = e.name.clone();
        self.panels[i].rename = Some((k, name));
    }

    /// SplitDialog (PanelSplitFile.cpp:242): один файл → диалог.
    fn open_split(&mut self) {
        let i = self.focused;
        let names = self.panels[i].selected_names();
        if names.len() != 1 {
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: s::IDS_SPLIT.to_string(),
                text: s::IDS_SELECT_ONE_FILE.to_string(),
                yes_no: false,
            }));
            return;
        }
        let dest = if self.num_panels > 1 {
            self.panels[1 - i].path.clone()
        } else {
            self.panels[i].path.clone()
        };
        self.m4 = Some(M4Dialog::Split(zfm_ui::dialogs::SplitState {
            file_name: names[0].clone(),
            path: dest.to_string_lossy().into_owned(),
            volume: String::new(),
            error: String::new(),
        }));
    }

    /// SplitDialog OK → проверки GetNumberOfVolumes (PanelSplitFile.cpp:281).
    fn split_request(&mut self, out: &str, volume: &str, name: &str) {
        let Some(sizes) = fs::parse_volume_sizes(volume) else {
            return;
        };
        let p = &self.panels[self.focused];
        let src = p.path.join(name);
        let meta = std::fs::metadata(&src);
        let Ok(meta) = meta else {
            return;
        };
        let n = fs::number_of_volumes(meta.len(), &sizes);
        if n <= 1 {
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: s::IDS_SPLIT.to_string(),
                text: s::IDS_SPLIT_VOL_MUST_BE_SMALLER.to_string(),
                yes_no: false,
            }));
            return;
        }
        let out_path = PathBuf::from(out.trim());
        let out_path = if out_path.is_absolute() {
            out_path
        } else {
            p.path.join(out_path)
        };
        if n >= 100 {
            self.pending = Some(PendingOp::Split {
                src,
                out: out_path,
                sizes,
            });
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: s::IDS_SPLIT_CONFIRM_TITLE.to_string(),
                text: format!("Are you sure you want to split file into {n} volumes?"),
                yes_no: true,
            }));
            return;
        }
        self.do_split(&src, &out_path, &sizes);
    }

    fn do_split(&mut self, src: &std::path::Path, out: &std::path::Path, sizes: &[u64]) {
        match fs::split_file(src, out, sizes) {
            Ok(parts) => {
                self.refresh_panel(self.focused);
                self.status = format!("Split into {} volumes", parts.len());
            }
            Err(e) => {
                self.status = format!("Error: {e}");
            }
        }
    }

    /// Combine (PanelSplitFile.cpp:433): выбор .001 → ComboDialog.
    fn open_combine(&mut self) {
        let i = self.focused;
        let names = self.panels[i].selected_names();
        if names.len() != 1 {
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: s::IDS_COMBINE.to_string(),
                text: s::IDS_COMBINE_SELECT_ONE_FILE.to_string(),
                yes_no: false,
            }));
            return;
        }
        let name = names[0].clone();
        let confirm = |app: &mut Self, text: &str| {
            app.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: s::IDS_COMBINE.to_string(),
                text: text.to_string(),
                yes_no: false,
            }));
        };
        let Some((stem, part)) = fs::parse_part_name(&name) else {
            confirm(self, s::IDS_COMBINE_CANT_DETECT_SPLIT_FILE);
            return;
        };
        if part != 1 {
            confirm(self, s::IDS_COMBINE_SELECT_ONE_FILE);
            return;
        }
        let second = self.panels[i].path.join(fs::part_name(&stem, 2));
        if !second.exists() {
            confirm(self, s::IDS_COMBINE_CANT_FIND_MORE_THAN_ONE_PART);
            return;
        }
        self.combine_stem = Some(stem.clone());
        self.m4 = Some(M4Dialog::Combo(zfm_ui::dialogs::ComboState {
            title: s::IDS_COMBINE.to_string(),
            label: s::IDS_COMBINE_TO.to_string(),
            value: stem,
        }));
    }

    /// Combo OK → склейка частей (combine_parts).
    fn do_combine(&mut self, out: &str) {
        let i = self.focused;
        self.combine_stem = None;
        let Some(name) = self.panels[i].selected_names().first().cloned() else {
            return;
        };
        let first = self.panels[i].path.join(&name);
        let out_path = PathBuf::from(out.trim());
        let out_path = if out_path.is_absolute() {
            out_path
        } else {
            self.panels[i].path.join(out_path)
        };
        match fs::combine_parts(&first, &out_path) {
            Ok(n) => {
                self.refresh_panel(i);
                self.status = format!("Combined {n} bytes");
            }
            Err(e) => {
                self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                    title: s::IDS_COMBINE.to_string(),
                    text: e.to_string(),
                    yes_no: false,
                }));
            }
        }
    }

    /// Properties (PanelMenu.cpp:172): список Name/Value.
    fn open_props(&mut self) -> Task<Message> {
        let i = self.focused;
        let Some(k) = self.op_indices().into_iter().next() else {
            return Task::none();
        };
        let Some(e) = self.panels[i].entries.get(k) else {
            return Task::none();
        };
        let in_arc = self.panels[i].archive.is_some();
        let path = self.panels[i].path.join(&e.name);
        // Архив как файл: тех. свойства из шапки `7z l -slt`
        // (Type/Physical Size/Headers Size/Method/Solid/Blocks — 7zFM).
        if !in_arc && zfm_core::menu::is_archive_ext(&e.name) {
            let name = e.name.clone();
            if let Some(exe) = compress::find_7z() {
                let arc = path.clone();
                let pwd = self.archive_password.clone();
                return Task::perform(
                    async move {
                        let (tx, rx) = iced::futures::channel::oneshot::channel();
                        std::thread::spawn(move || {
                            let r = compress::list_archive(&exe, &arc, None, pwd.as_deref())
                                .map(|l| l.header)
                                .map_err(|e| e.to_string());
                            let _ = tx.send(r);
                        });
                        rx.await
                            .unwrap_or_else(|_| Err("7z: operation interrupted".to_string()))
                    },
                    move |result| Message::ArchiveProps { name, result },
                );
            }
        }
        let meta = if in_arc {
            None
        } else {
            std::fs::metadata(&path).ok()
        };
        let mut rows = vec![
            (
                "Path".to_string(),
                if in_arc {
                    self.panels[i].address_input.clone()
                } else {
                    self.panels[i].path.to_string_lossy().into_owned()
                },
            ),
            (
                "Folder".to_string(),
                self.panels[i]
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ),
            ("Name".to_string(), e.name.clone()),
            (
                "Extension".to_string(),
                e.name
                    .rsplit_once('.')
                    .map(|(_, x)| x.to_string())
                    .unwrap_or_default(),
            ),
        ];
        if let Some(m) = &meta {
            rows.push(("Size".to_string(), fs::format_size(m.len())));
            if let Ok(t) = m.modified() {
                rows.push((
                    "Modified".to_string(),
                    fs::format_datetime_level(t, fs::timestamp_level(), fs::timestamp_utc()),
                ));
            }
            if let Ok(t) = m.created() {
                rows.push((
                    "Created".to_string(),
                    fs::format_datetime_level(t, fs::timestamp_level(), fs::timestamp_utc()),
                ));
            }
            if let Ok(t) = m.accessed() {
                rows.push((
                    "Accessed".to_string(),
                    fs::format_datetime_level(t, fs::timestamp_level(), fs::timestamp_utc()),
                ));
            }
        } else if in_arc {
            // Запись внутри архива: размер/время из листинга (без ФС-метаданных).
            rows.push(("Size".to_string(), fs::format_size(e.size)));
            if let Some(t) = e.modified {
                rows.push((
                    "Modified".to_string(),
                    fs::format_datetime_level(t, fs::timestamp_level(), fs::timestamp_utc()),
                ));
            }
        }
        self.m4 = Some(M4Dialog::Props(zfm_ui::dialogs::ListState {
            title: s::IDS_PROPERTIES.to_string(),
            rows,
        }));
        Task::none()
    }

    /// Тех. свойства архива: шапка `7z l -slt` → диалог Properties.
    fn on_archive_props(
        &mut self,
        name: String,
        result: Result<Vec<(String, String)>, String>,
    ) -> Task<Message> {
        match result {
            Ok(header) => {
                let mut rows = vec![("Name".to_string(), name.clone())];
                rows.extend(header);
                self.m4 = Some(M4Dialog::Props(zfm_ui::dialogs::ListState {
                    title: s::IDS_PROPERTIES.to_string(),
                    rows,
                }));
            }
            Err(text) => {
                self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                    title: s::IDS_PROPERTIES.to_string(),
                    text,
                    yes_no: false,
                }));
            }
        }
        Task::none()
    }

    /// CalculateCrc/Hash (HashGUI.cpp:179): диалог «Checksum information».
    fn run_hash(&mut self, method: &str) {
        let i = self.focused;
        let idxs = self.op_indices();
        if self.panels[i].entries.is_empty() {
            return;
        }
        let mut files: Vec<PathBuf> = Vec::new();
        if self.panels[i].archive.is_some() {
            // В архиве: извлечь выделенное во временную папку (7z x) и хешировать.
            let cwd = self.panels[i]
                .archive
                .as_ref()
                .map(|a| a.cwd.clone())
                .unwrap_or_default();
            let arc_path = self.panels[i]
                .archive
                .as_ref()
                .map(|a| a.arc_path.clone())
                .unwrap_or_default();
            let rels: Vec<String> = idxs
                .iter()
                .filter_map(|&k| self.panels[i].entries.get(k))
                .map(|e| format!("{cwd}{}", e.name))
                .collect();
            let Some(exe) = compress::find_7z() else {
                self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                    title: "Hash".to_string(),
                    text: s::IDS_7Z_NOT_FOUND.to_string(),
                    yes_no: false,
                }));
                return;
            };
            let temp = std::env::temp_dir().join(format!("zfm_hash_{}", std::process::id()));
            let mut args = vec![
                "x".to_string(),
                arc_path.to_string_lossy().into_owned(),
                format!("-o{}", temp.to_string_lossy()),
            ];
            args.extend(rels.iter().cloned());
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let ok = compress::run_7z(&exe, &refs, None).is_ok_and(|o| o.status.success());
            if !ok {
                self.status = s::IDS_OPERATION_IS_NOT_SUPPORTED.to_string();
                return;
            }
            files = rels.iter().map(|r| temp.join(r)).collect();
        } else {
            for &k in &idxs {
                let Some(e) = self.panels[i].entries.get(k) else {
                    continue;
                };
                let path = self.panels[i].path.join(&e.name);
                if e.is_dir {
                    let mut out = Vec::new();
                    if hash::collect_files(&path, &path, &mut out).is_ok() {
                        files.extend(out);
                    }
                } else {
                    files.push(path);
                }
            }
        }
        if files.is_empty() {
            return;
        }
        let mut rows = vec![];
        if files.len() == 1 {
            let name = files[0]
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            rows.push(("Name".to_string(), name));
            if let Ok(m) = std::fs::metadata(&files[0]) {
                rows.push(("Size".to_string(), fs::format_size(m.len())));
            }
        } else {
            rows.push(("Files".to_string(), files.len().to_string()));
        }
        for m in hash::methods_for(method) {
            let hex = if files.len() == 1 {
                hash::hash_file(m, &files[0]).ok()
            } else {
                let mut hasher = hash::FileHasher::new(m);
                for f in &files {
                    if let Ok(data) = std::fs::read(f) {
                        hasher.update(&data);
                    }
                }
                Some(hasher.finish())
            };
            if let Some(hex) = hex {
                rows.push((m.to_string(), hex));
            }
        }
        self.m4 = Some(M4Dialog::Checksum(zfm_ui::dialogs::ListState {
            title: s::IDS_CHECKSUM_INFORMATION.to_string(),
            rows,
        }));
    }

    /// Test archive (7z t): выбранные архивы — консольному 7z; внутри архива —
    /// тест самого архива (как в7zFM).
    fn run_test(&mut self) -> Task<Message> {
        let i = self.focused;
        if let Some(arc) = self.panels[i].archive.as_ref() {
            let p = arc.arc_path.to_string_lossy().into_owned();
            return self.start_7z("Test", vec![(vec!["t".to_string(), p], None)]);
        }
        let mut jobs = Vec::new();
        for k in self.op_indices() {
            if let Some(e) = self.panels[i].entries.get(k) {
                let path = self.panels[i].path.join(&e.name);
                jobs.push((
                    vec!["t".to_string(), path.to_string_lossy().into_owned()],
                    None,
                ));
            }
        }
        if jobs.is_empty() {
            return Task::none();
        }
        self.start_7z("Test", jobs)
    }

    /// Запуск консольного 7z: прогресс-диалог + worker-поток + oneshot.
    /// jobs — последовательные запуски (аргументы + рабочая папка).
    fn start_7z(
        &mut self,
        op: &'static str,
        mut jobs: Vec<(Vec<String>, Option<PathBuf>)>,
    ) -> Task<Message> {
        // Пароль: у каждой задачи свой -p (пустой = не спрашивать — консольный
        // 7z без -p виснет на запросе пароля из tty). Свой -p (создание архива
        // с паролем) не трогаем. Stash — ДО добавления -p: повтор с новым
        // паролем заново подставит -p. ВАЖНО: на КОМАНДАХ ЗАПИСИ пустой -p
        // включает шифрование вывода → «Enter password:» и вечный вис
        // (живьём на 7z 25.01) — см. apply_password.
        self.last_op = Some(RetryOp::Jobs {
            op,
            jobs: jobs.clone(),
        });
        apply_password(&mut jobs, self.archive_password.as_deref().unwrap_or(""));
        let Some(exe) = compress::find_7z() else {
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: op.to_string(),
                text: s::IDS_7Z_NOT_FOUND.to_string(),
                yes_no: false,
            }));
            return Task::none();
        };
        let cmdline = jobs
            .iter()
            .map(|(args, _)| format!("7z {}", args.join(" ")))
            .collect::<Vec<_>>()
            .join("  &&  ");
        self.m4 = Some(M4Dialog::Progress(zfm_ui::dialogs::ProgressState {
            title: op.to_string(),
            info: cmdline,
            started: std::time::Instant::now(),
            pct: 0,
            total: 0,
            current: String::new(),
        }));
        let worker = Task::perform(
            async move {
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(compress::run_7z_jobs_progress(&exe, &jobs));
                });
                rx.await
                    .unwrap_or((false, "7z: operation interrupted".to_string()))
            },
            move |(ok, summary)| Message::ArchiveOpDone { op, ok, summary },
        );
        // Тик 250 мс для прогресс-диалога; поток сам завершается, когда
        // задание становится неактивным (без глобальных подписок).
        let ticker = Task::stream(iced::futures::stream::unfold((), |_| async {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let active = compress::PROGRESS.lock().map(|p| p.active).unwrap_or(false);
            if active {
                Some((Message::ProgressTick, ()))
            } else {
                None
            }
        }));
        Task::batch(vec![worker, ticker])
    }

    /// Итог операции: закрыть прогресс, обновить панель/статус или ошибку.
    fn on_archive_done(&mut self, op: &'static str, ok: bool, summary: String) -> Task<Message> {
        self.m4 = None;
        if op == "MkDir" {
            let _ = std::fs::remove_dir_all(
                std::env::temp_dir().join(format!("zfm_mkdir_{}", std::process::id())),
            );
        }
        if ok {
            // Вложенный архив: открыть извлечённый файл как архив.
            if op == "Nested" {
                self.last_op = None;
                if let Some(p) = self.nested_tmp.take() {
                    return self.start_archive_list(self.op_panel, p, None);
                }
                return Task::none();
            }
            // Обновление в архиве: перелистать содержимое заново (re-list).
            let p = self.op_panel;
            let mut task = Task::none();
            if matches!(op, "Delete" | "Rename" | "MkDir" | "Add")
                && self.num_panels > p
                && self.panels[p].archive.is_some()
            {
                let (arc, hint) = {
                    let a = self.panels[p].archive.as_ref().unwrap();
                    (a.arc_path.clone(), a.type_hint.clone())
                };
                task = self.start_archive_list(p, arc, hint);
            } else if matches!(
                op,
                "Extract" | "Compress" | "Delete" | "Rename" | "MkDir" | "Add"
            ) {
                self.refresh_panel(p);
                if self.num_panels > 1 {
                    self.refresh_panel(1 - p.min(1));
                }
            }
            self.status = summary;
            // Просмотр из архива: извлечённый файл открыть ассоциацией ОС.
            if op == "View"
                && let Some(temp) = self.view_temp.take()
                && fs::open_outside(&temp).is_err()
            {
                self.status = s::IDS_OPERATION_IS_NOT_SUPPORTED.to_string();
            }
            // EMailMode: после успешного сжатия — отправка архива (Update.cpp:1704).
            if op == "Compress"
                && let Some(arc) = self.email_after.take()
                && !arc.as_os_str().is_empty()
            {
                match fs::send_mail_attach(&[arc]) {
                    Ok(()) => self.status = format!("{}; mail sent", self.status),
                    Err(e) => {
                        self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                            title: "Mail".to_string(),
                            text: e.to_string(),
                            yes_no: false,
                        }));
                    }
                }
            }
            self.last_op = None;
            return task;
        }
        self.view_temp = None;
        // Отмена пользователем: без ошибки, панели освежить.
        if summary.trim() == "Cancelled" {
            self.last_op = None;
            let p = self.op_panel;
            self.refresh_panel(p);
            if self.num_panels > 1 {
                self.refresh_panel(1 - p.min(1));
            }
            self.status = "Cancelled".to_string();
            return Task::none();
        }
        // Вложенный архив не открылся — вернуть состояние внешнего.
        if op == "Nested" {
            self.nested_tmp = None;
            if let Some(outer) = self.nested_outer.take() {
                self.panels[self.op_panel].archive = Some(outer);
            }
        }
        // Ошибка пароля → запрос пароля → повтор операции.
        if compress::is_password_error(&summary)
            && let Some(last) = self.last_op.take()
        {
            self.retry = Some(last);
            self.m4 = Some(M4Dialog::Prompt(zfm_ui::dialogs::PromptState {
                title: op.to_string(),
                label: "Enter password:".to_string(),
                value: self.archive_password.clone().unwrap_or_default(),
                purpose: zfm_ui::dialogs::PromptPurpose::Password,
            }));
            return Task::none();
        }
        self.last_op = None;
        self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
            title: op.to_string(),
            text: summary,
            yes_no: false,
        }));
        Task::none()
    }

    /// Каталог назначения по умолчанию для Extract: <папка>\<stem архива>
    /// (или имя папки при множественном выделении) — ContextMenu.cpp.
    /// Внутри архива — рядом с файлом архива.
    fn extract_dest(&self) -> String {
        let i = self.focused;
        if let Some(arc) = self.panels[i].archive.as_ref() {
            let names = self.panels[i].selected_names();
            let to_name = if names.len() == 1 {
                zfm_core::menu::strip_known_archive_ext(&names[0])
            } else {
                arc.arc_path
                    .file_stem()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            };
            return arc
                .arc_path
                .parent()
                .unwrap_or_else(|| std::path::Path::new(""))
                .join(to_name)
                .to_string_lossy()
                .into_owned();
        }
        let names = self.panels[i].selected_names();
        let to_name = if names.len() == 1 {
            zfm_core::menu::strip_known_archive_ext(&names[0])
        } else {
            self.panels[i]
                .path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        self.panels[i]
            .path
            .join(to_name)
            .to_string_lossy()
            .into_owned()
    }

    /// Создание папки внутри архива (F7): `7z a <arc> <имя>` пустого каталога
    /// из временной базы zfm_mkdir_<pid> (имя в архиве = имя каталога).
    fn mkdir_in_archive(&mut self, value: &str) -> Task<Message> {
        let i = self.focused;
        let Some(arc) = self.panels[i].archive.as_ref() else {
            return Task::none();
        };
        let name = value.trim();
        if name.is_empty() || name.contains('/') || name.contains('\\') {
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: s::IDS_CREATE_FOLDER.to_string(),
                text: s::IDS_CREATE_FOLDER_ERROR.to_string(),
                yes_no: false,
            }));
            return Task::none();
        }
        let arc_path = arc.arc_path.to_string_lossy().into_owned();
        let base = std::env::temp_dir().join(format!("zfm_mkdir_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        if std::fs::create_dir_all(base.join(name)).is_err() {
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: s::IDS_CREATE_FOLDER.to_string(),
                text: s::IDS_CREATE_FOLDER_ERROR.to_string(),
                yes_no: false,
            }));
            return Task::none();
        }
        self.op_panel = i;
        self.start_7z(
            "MkDir",
            vec![(
                vec!["a".to_string(), arc_path, name.to_string()],
                Some(base),
            )],
        )
    }

    /// Extract (7z x/e) из диалога Extract: path mode (x/e/-spf), overwrite
    /// (-ao*; «Ask» — пред-опрос конфликта), -spe, фильтр имён, -sni.
    /// Пароль подставляет start_7z (из поля Password диалога → archive_password).
    fn start_extract(&mut self, st: &zfm_ui::dialogs::ExtractDialogState) -> Task<Message> {
        let i = self.focused;
        let dest = st.path.trim().to_string();
        if dest.is_empty() {
            return Task::none();
        }
        // Path mode: Full → x, No paths → e, Abs → x -spf.
        let mut base_args: Vec<String> = if st.path_mode == 1 {
            vec!["e".to_string()]
        } else {
            vec!["x".to_string()]
        };
        if st.path_mode == 2 {
            base_args.push("-spf".to_string());
        }
        if st.elim_dup {
            base_args.push("-spe".to_string());
        }
        if st.nt_security {
            base_args.push("-sni".to_string());
        }
        let filter = if st.name_enable && !st.name.trim().is_empty() {
            Some(st.name.trim().to_string())
        } else {
            None
        };
        // Overwrite: 0=Ask (pre-scan), 1..4 → -aoa/-aos/-aou/-aot.
        let ao = match st.overwrite_mode {
            1 => Some("-aoa"),
            2 => Some("-aos"),
            3 => Some("-aou"),
            4 => Some("-aot"),
            _ => None,
        };
        let mut jobs: Vec<(Vec<String>, Option<PathBuf>)> = Vec::new();
        if let Some(arc) = self.panels[i].archive.as_ref() {
            // Из архива: выбранные rel-пути (или фильтр).
            let arc_path = arc.arc_path.to_string_lossy().into_owned();
            let mut args = base_args.clone();
            args.push(arc_path);
            args.push(format!("-o{dest}"));
            if let Some(f) = &filter {
                args.push(f.clone());
            } else {
                args.extend(
                    self.panels[i]
                        .selected_names()
                        .iter()
                        .map(|n| arc.rel_of(n)),
                );
            }
            jobs.push((args, None));
        } else {
            for name in self.panels[i].selected_names() {
                let arc_file = self.panels[i].path.join(&name);
                let mut args = base_args.clone();
                args.push(arc_file.to_string_lossy().into_owned());
                args.push(format!("-o{dest}"));
                if let Some(f) = &filter {
                    args.push(f.clone());
                }
                jobs.push((args, None));
            }
        }
        if jobs.is_empty() {
            return Task::none();
        }
        if let Some(ao) = ao {
            for (args, _) in &mut jobs {
                args.push(ao.to_string());
            }
            return self.start_7z("Extract", jobs);
        }
        // «Ask before overwrite»: пред-опрос конфликтов (консольный 7z без -ao
        // виснет на tty-промпте — проверено).
        let conflicts = self.extract_conflicts(st, &dest, self.panels[i].archive.is_some());
        if conflicts > 0 {
            self.pending = Some(PendingOp::Extract(jobs));
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: "Extract".to_string(),
                text: format!("{conflicts} file(s) already exist. Overwrite them?"),
                yes_no: true,
            }));
            return Task::none();
        }
        // Конфликтов нет — перезаписывать нечего.
        for (args, _) in &mut jobs {
            args.push("-aoa".to_string());
        }
        self.start_7z("Extract", jobs)
    }

    /// Число конфликтов перезаписи для Extract («Ask»): в архиве — по записям
    /// (rel → dest-путь согласно path mode); снаружи — dest существует и непуст.
    fn extract_conflicts(
        &self,
        st: &zfm_ui::dialogs::ExtractDialogState,
        dest: &str,
        in_archive: bool,
    ) -> usize {
        let dest_path = PathBuf::from(dest);
        if in_archive {
            let i = self.focused;
            let arc = self.panels[i].archive.as_ref().unwrap();
            let names = self.panels[i].selected_names();
            let rels: Vec<String> = if names.is_empty() {
                arc.items.iter().map(|it| it.rel.clone()).collect()
            } else {
                names.iter().map(|n| arc.rel_of(n)).collect()
            };
            rels.iter()
                .filter(|rel| {
                    let target = if st.path_mode == 1 {
                        dest_path.join(rel.rsplit('/').next().unwrap_or(rel))
                    } else {
                        dest_path.join(rel)
                    };
                    target.exists()
                })
                .count()
        } else if dest_path.is_dir() {
            std::fs::read_dir(&dest_path)
                .map(|mut d| d.next().is_some())
                .unwrap_or(false) as usize
        } else {
            0
        }
    }

    /// Extract to <stem>\ (команда меню без диалога) — тот же диалог, но
    /// сразу запуск: 7zFM «Extract to <имя>» идёт мимо диалога.
    fn start_extract_to(&mut self) -> Task<Message> {
        let st = zfm_ui::dialogs::ExtractDialogState::new(
            self.extract_dest(),
            self.archive_password.clone().unwrap_or_default(),
        );
        self.start_extract(&st)
    }

    /// Открыть диалог Extract (IDD_EXTRACT).
    fn open_extract_dialog(&mut self) {
        let dest = self.extract_dest();
        let pwd = self.archive_password.clone().unwrap_or_default();
        self.extract_dialog = Some(zfm_ui::dialogs::ExtractDialogState::new(dest, pwd));
    }

    /// События диалога Extract.
    fn extract_dialog_update(&mut self, msg: zfm_ui::dialogs::ExtractMsg) -> Task<Message> {
        let outcome = {
            let Some(dlg) = self.extract_dialog.as_mut() else {
                return Task::none();
            };
            zfm_ui::dialogs::extract_update(dlg, msg)
        };
        match outcome {
            zfm_ui::dialogs::Outcome::None | zfm_ui::dialogs::Outcome::Invalid => {}
            zfm_ui::dialogs::Outcome::Cancel => self.extract_dialog = None,
            zfm_ui::dialogs::Outcome::Ok { .. } => {
                let Some(st) = self.extract_dialog.take() else {
                    return Task::none();
                };
                if !st.password.is_empty() {
                    self.archive_password = Some(st.password.clone());
                }
                self.status = format!("Extracting to {}", st.path);
                return self.start_extract(&st);
            }
        }
        Task::none()
    }

    /// Add to «X.7z»/«X.zip» (один клик, без диалога) — 7z a -t… ;
    /// email — отправить архив почтой после создания (EMailMode).
    fn start_quick_add(&mut self, t: &str, email: bool) -> Task<Message> {
        let i = self.focused;
        if self.panels[i].archive.is_some() {
            self.status = s::IDS_OPERATION_IS_NOT_SUPPORTED.to_string();
            return Task::none();
        }
        let names = self.panels[i].selected_names();
        if names.is_empty() {
            return Task::none();
        }
        let stem = if names.len() == 1 {
            zfm_core::menu::strip_known_archive_ext(&names[0])
        } else {
            self.panels[i]
                .path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Archive".to_string())
        };
        let arc = self.panels[i].path.join(format!("{stem}.{t}"));
        let type_name = if t == "7z" { "7z" } else { "Zip" };
        let mut args = vec![
            "a".to_string(),
            format!("-t{type_name}"),
            arc.to_string_lossy().into_owned(),
        ];
        args.extend(names);
        let cwd = self.panels[i].path.clone();
        self.email_after = email.then(|| arc.clone());
        self.start_7z("Compress", vec![(args, Some(cwd))])
    }

    /// Open Inside (Ctrl+PgDn, App.cpp OpenItemInside): папка → вход,
    /// архив → листинг как папка (`7z l -slt`); type_hint — «Open as archive».
    fn open_inside(&mut self, type_hint: Option<String>) -> Task<Message> {
        let i = self.focused;
        let Some(k) = self.op_indices().into_iter().next() else {
            return Task::none();
        };
        let Some(e) = self.panels[i].entries.get(k) else {
            return Task::none();
        };
        let (is_dir, name) = (e.is_dir, e.name.clone());
        if is_dir {
            if self.panels[i].archive.is_some() {
                self.panels[i].archive_cd(&name);
            } else {
                let mut path = self.panels[i].path.clone();
                path.push(&name);
                self.navigate(i, path);
            }
            return Task::none();
        }
        if self.panels[i].archive.is_some() {
            // Вложенный архив: извлечь файл во временную папку и открыть его
            // как архив (выход из корня — возврат во внешний, цепочка 7zFM).
            if zfm_core::menu::is_archive_ext(&name) {
                return self.open_nested();
            }
            self.status = s::IDS_OPERATION_IS_NOT_SUPPORTED.to_string();
            return Task::none();
        }
        self.enter_archive(type_hint)
    }

    /// Вложенный архив: `7z x <arc> -o<tmp> <rel>` → листинг temp-файла;
    /// текущее состояние архива — в outer (возврат из корня).
    fn open_nested(&mut self) -> Task<Message> {
        let i = self.focused;
        let Some(k) = self.op_indices().into_iter().next() else {
            return Task::none();
        };
        let Some(e) = self.panels[i].entries.get(k) else {
            return Task::none();
        };
        let name = e.name.clone();
        let (arc_path_s, rel) = {
            let arc = self.panels[i].archive.as_ref().unwrap();
            (
                arc.arc_path.to_string_lossy().into_owned(),
                arc.rel_of(&name),
            )
        };
        let tmp = std::env::temp_dir().join(format!("zfm_nested_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        if std::fs::create_dir_all(&tmp).is_err() {
            self.status = s::IDS_OPERATION_IS_NOT_SUPPORTED.to_string();
            return Task::none();
        }
        self.nested_outer = self.panels[i].archive.clone();
        self.nested_tmp = Some(tmp.join(&rel));
        self.op_panel = i;
        let args = vec![
            "x".to_string(),
            arc_path_s,
            format!("-o{}", tmp.to_string_lossy()),
            rel,
        ];
        self.start_7z("Nested", vec![(args, None)])
    }

    /// Enter/открытие архива как папки (async-листинг консольным 7z).
    fn enter_archive(&mut self, type_hint: Option<String>) -> Task<Message> {
        let i = self.focused;
        let Some(k) = self.op_indices().into_iter().next() else {
            return Task::none();
        };
        let Some(e) = self.panels[i].entries.get(k) else {
            return Task::none();
        };
        let arc_path = self.panels[i].path.join(&e.name);
        self.start_archive_list(i, arc_path, type_hint)
    }

    /// Листинг архива в worker-потоке (UI не блокируется).
    fn start_archive_list(
        &mut self,
        panel: usize,
        arc_path: PathBuf,
        type_hint: Option<String>,
    ) -> Task<Message> {
        let Some(exe) = compress::find_7z() else {
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: "Open archive".to_string(),
                text: s::IDS_7Z_NOT_FOUND.to_string(),
                yes_no: false,
            }));
            return Task::none();
        };
        let arc_for_msg = arc_path.clone();
        let hint = type_hint.clone();
        let pwd = self.archive_password.clone();
        Task::perform(
            async move {
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let r =
                        compress::list_archive(&exe, &arc_path, hint.as_deref(), pwd.as_deref())
                            .map(|l| l.items)
                            .map_err(|e| e.to_string());
                    let _ = tx.send(r);
                });
                rx.await
                    .unwrap_or_else(|_| Err("7z: operation interrupted".to_string()))
            },
            move |result| Message::ArchiveListed {
                panel,
                arc_path: arc_for_msg,
                type_hint,
                result,
            },
        )
    }

    /// Итог листинга: панель переключается в архив или ошибка.
    fn on_archive_listed(
        &mut self,
        panel: usize,
        arc_path: PathBuf,
        type_hint: Option<String>,
        result: Result<Vec<compress::ArcEntry>, String>,
    ) -> Task<Message> {
        match result {
            Ok(items) => {
                self.panels[panel].enter_archive(zfm_core::model::ArchiveState {
                    arc_path: arc_path.clone(),
                    type_hint,
                    items,
                    cwd: String::new(),
                    outer: self.nested_outer.take().map(Box::new),
                });
                self.status = arc_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
            }
            Err(text) => {
                // Ошибка пароля → запрос пароля → повтор листинга.
                if compress::is_password_error(&text) {
                    self.retry = Some(RetryOp::List {
                        panel,
                        arc_path,
                        type_hint,
                    });
                    self.m4 = Some(M4Dialog::Prompt(zfm_ui::dialogs::PromptState {
                        title: "Open archive".to_string(),
                        label: "Enter password:".to_string(),
                        value: self.archive_password.clone().unwrap_or_default(),
                        purpose: zfm_ui::dialogs::PromptPurpose::Password,
                    }));
                    return Task::none();
                }
                self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                    title: "Open archive".to_string(),
                    text,
                    yes_no: false,
                }));
            }
        }
        Task::none()
    }

    /// Открытие выделенного/фокусного элемента (IDM_OPEN, App.cpp OpenItem):
    /// папка → вход; архив → Open Inside; файл → ассоциация ОС. Внутри архива:
    /// папка → вход; файл → извлечь во временную папку и открыть ассоциацией.
    fn open_focused(&mut self) -> Task<Message> {
        let i = self.focused;
        let Some(k) = self.op_indices().into_iter().next() else {
            return Task::none();
        };
        let Some(e) = self.panels[i].entries.get(k) else {
            return Task::none();
        };
        let (is_dir, name) = (e.is_dir, e.name.clone());
        if is_dir {
            return self.open_inside(None);
        }
        if self.panels[i].archive.is_some() {
            return self.view_from_archive();
        }
        if fs::is_archive(&name) {
            return self.open_inside(None);
        }
        let path = self.panels[i].path.join(&name);
        match fs::open_outside(&path) {
            Ok(()) => self.status = s::STATUS_READY.to_string(),
            Err(_) => self.status = s::IDS_OPERATION_IS_NOT_SUPPORTED.to_string(),
        }
        Task::none()
    }

    /// Файл из архива: `7z x -o<temp>` → открыть ассоциацией ОС (OpenItemOutside).
    fn view_from_archive(&mut self) -> Task<Message> {
        let i = self.focused;
        let Some(k) = self.op_indices().into_iter().next() else {
            return Task::none();
        };
        let Some(e) = self.panels[i].entries.get(k) else {
            return Task::none();
        };
        let (is_dir, name) = (e.is_dir, e.name.clone());
        if is_dir {
            self.panels[i].archive_cd(&name);
            return Task::none();
        }
        let Some(arc) = self.panels[i].archive.as_ref() else {
            return Task::none();
        };
        let rel = arc.rel_of(&name);
        let temp = std::env::temp_dir().join(format!("zfm_view_{}", std::process::id()));
        let out = temp.join(&rel);
        let args = vec![
            "x".to_string(),
            arc.arc_path.to_string_lossy().into_owned(),
            format!("-o{}", temp.to_string_lossy()),
            rel,
        ];
        self.view_temp = Some(out);
        self.start_7z("View", vec![(args, None)])
    }

    /// Open Outside (Shift+Enter, App.cpp OpenItemOutside): ассоциация ОС.
    fn open_outside_item(&mut self) {
        let i = self.focused;
        let mut ok = 0usize;
        for k in self.op_indices() {
            if let Some(e) = self.panels[i].entries.get(k) {
                let path = self.panels[i].path.join(&e.name);
                if fs::open_outside(&path).is_ok() {
                    ok += 1;
                }
            }
        }
        self.status = if ok > 0 {
            s::STATUS_READY.to_string()
        } else {
            s::IDS_OPERATION_IS_NOT_SUPPORTED.to_string()
        };
    }

    /// View F3 (PanelItems.cpp:1043 EditItem(false)): для папок — реальный
    /// подсчёт размера (CalcItemFullSize); для файла — просмотрщик.
    fn file_view(&mut self) {
        let i = self.focused;
        let idxs = self.op_indices();
        let mut need_refresh = false;
        for &k in &idxs {
            if self.panels[i].entries.get(k).map(|e| e.is_dir) == Some(true) {
                let p = self.panels[i].path.join(&self.panels[i].entries[k].name);
                let sz = fs::dir_size(&p);
                self.panels[i].entries[k].size = sz;
                need_refresh = true;
            }
        }
        if need_refresh {
            self.status = s::STATUS_READY.to_string();
            return;
        }
        let Some(k) = idxs.into_iter().next() else {
            return;
        };
        let Some(e) = self.panels[i].entries.get(k) else {
            return;
        };
        let path = self.panels[i].path.join(&e.name);
        let viewer = self.prefs.viewer_path.trim().to_string();
        let r = if viewer.is_empty() {
            fs::open_outside(&path)
        } else {
            fs::spawn_tool(&viewer, std::slice::from_ref(&path.as_path()))
        };
        if r.is_err() {
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: s::IDS_ERROR_CAPTION.to_string(),
                text: s::IDS_CANNOT_START_EDITOR.to_string(),
                yes_no: false,
            }));
        }
    }

    /// Edit F4 (PanelItems.cpp:1043 EditItem(true)): запуск редактора
    /// (EditorPath из Options → Editor).
    fn file_edit(&mut self) {
        let i = self.focused;
        let Some(k) = self.op_indices().into_iter().next() else {
            return;
        };
        let Some(e) = self.panels[i].entries.get(k) else {
            return;
        };
        let path = self.panels[i].path.join(&e.name);
        let editor = self.prefs.editor_path.trim().to_string();
        let r = if editor.is_empty() {
            Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "no editor",
            ))
        } else {
            fs::spawn_tool(&editor, std::slice::from_ref(&path.as_path()))
        };
        if r.is_err() {
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: s::IDS_ERROR_CAPTION.to_string(),
                text: s::IDS_CANNOT_START_EDITOR.to_string(),
                yes_no: false,
            }));
        }
    }

    /// CComboDialog для Create/Select/Deselect/Comment
    /// (BrowseDialog.cpp:1121, PanelSelect.cpp:154, PanelOperations.cpp:426, 487).
    fn open_prompt(&mut self, purpose: zfm_ui::dialogs::PromptPurpose) {
        use zfm_ui::dialogs::PromptPurpose as P;
        let i = self.focused;
        let (title, label, value) = match purpose {
            P::Select => (
                s::IDS_SELECT.to_string(),
                s::IDS_SELECT_MASK.to_string(),
                "*".to_string(),
            ),
            P::Deselect => (
                s::IDS_DESELECT.to_string(),
                s::IDS_SELECT_MASK.to_string(),
                "*".to_string(),
            ),
            P::CreateFolder => (
                s::IDS_CREATE_FOLDER.to_string(),
                s::IDS_CREATE_FOLDER_NAME.to_string(),
                s::IDS_CREATE_FOLDER_DEFAULT_NAME.to_string(),
            ),
            P::CreateFile => (
                s::IDS_CREATE_FILE.to_string(),
                s::IDS_CREATE_FILE_NAME.to_string(),
                s::IDS_CREATE_FILE_DEFAULT_NAME.to_string(),
            ),
            P::Comment => {
                let Some(k) = self.op_indices().into_iter().next() else {
                    return;
                };
                let Some(e) = self.panels[i].entries.get(k) else {
                    return;
                };
                let comment = fs::read_comment(&self.panels[i].path, &e.name);
                (
                    format!("{} : {}", e.name, s::IDS_COMMENT),
                    s::IDS_COMMENT2.to_string(),
                    comment,
                )
            }
            P::Password => (
                "Password".to_string(),
                "Enter password:".to_string(),
                self.archive_password.clone().unwrap_or_default(),
            ),
        };
        self.m4 = Some(M4Dialog::Prompt(zfm_ui::dialogs::PromptState {
            title,
            label,
            value,
            purpose,
        }));
    }

    /// OK Prompt-диалога (SelectSpec:154, CreateFolder:363, CreateFile:426,
    /// ChangeComment:487).
    fn do_prompt(&mut self, purpose: zfm_ui::dialogs::PromptPurpose, value: &str) -> Task<Message> {
        use zfm_ui::dialogs::PromptPurpose as P;
        let i = self.focused;
        match purpose {
            P::Select | P::Deselect => {
                let select = purpose == P::Select;
                let p = &mut self.panels[i];
                for (k, e) in p.entries.iter().enumerate() {
                    if fs::wildcard_match(value, &e.name) {
                        if select {
                            p.selection.items.insert(k);
                        } else {
                            p.selection.items.remove(&k);
                        }
                    }
                }
                self.status = format!("{}: {}", if select { "Select" } else { "Deselect" }, value);
            }
            P::CreateFolder => {
                // Внутри архива: пустая папка добавляется `7z a <arc> <имя>`
                // (каталог-затравка с тем же именем во временной базе).
                if self.panels[i].archive.is_some() {
                    return self.mkdir_in_archive(value);
                }
                match fs::create_dir(&self.panels[i].path, value) {
                    Ok(()) => {
                        self.refresh_panel(i);
                        self.focus_name(i, value);
                        self.status = s::STATUS_READY.to_string();
                    }
                    Err(_) => {
                        self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                            title: s::IDS_CREATE_FOLDER.to_string(),
                            text: s::IDS_CREATE_FOLDER_ERROR.to_string(),
                            yes_no: false,
                        }));
                    }
                }
            }
            P::CreateFile => match fs::create_file(&self.panels[i].path, value) {
                Ok(()) => {
                    self.refresh_panel(i);
                    self.focus_name(i, value);
                    self.status = s::STATUS_READY.to_string();
                }
                Err(_) => {
                    self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                        title: s::IDS_CREATE_FILE.to_string(),
                        text: s::IDS_CREATE_FILE_ERROR.to_string(),
                        yes_no: false,
                    }));
                }
            },
            P::Comment => {
                // kpidComment → descript.ion (FSFolder.cpp:1126-1150).
                let Some(k) = self.op_indices().into_iter().next() else {
                    return Task::none();
                };
                let Some(e) = self.panels[i].entries.get(k) else {
                    return Task::none();
                };
                let name = e.name.clone();
                match fs::write_comment(&self.panels[i].path, &name, value) {
                    Ok(()) => self.status = s::STATUS_READY.to_string(),
                    Err(_) => {
                        self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                            title: s::IDS_COMMENT.to_string(),
                            text: s::IDS_OPERATION_IS_NOT_SUPPORTED.to_string(),
                            yes_no: false,
                        }));
                    }
                }
            }
            P::Password => {
                self.archive_password = Some(value.trim().to_string());
                if let Some(r) = self.retry.take() {
                    return match r {
                        RetryOp::Jobs { op, jobs } => self.start_7z(op, jobs),
                        RetryOp::List {
                            panel,
                            arc_path,
                            type_hint,
                        } => self.start_archive_list(panel, arc_path, type_hint),
                    };
                }
            }
        }
        Task::none()
    }

    /// Выделение имени после создания (state.FocusedName, PanelOperations.cpp:407-416).
    fn focus_name(&mut self, i: usize, name: &str) {
        let p = &mut self.panels[i];
        if let Some(k) = p.entries.iter().position(|e| e.name == name.trim()) {
            p.selection.select_one(k);
        }
    }

    /// SelectByType (PanelSelect.cpp:169): по типу фокусного элемента.
    fn select_by_type(&mut self, select: bool) {
        let i = self.focused;
        let Some(k) = self.op_indices().into_iter().next() else {
            return;
        };
        let Some(e) = self.panels[i].entries.get(k) else {
            return;
        };
        let is_dir = e.is_dir;
        let ext = e.name.rsplit_once('.').map(|(_, x)| x.to_string());
        let p = &mut self.panels[i];
        for (j, e2) in p.entries.iter().enumerate() {
            let hit = if is_dir {
                e2.is_dir
            } else if let Some(x) = &ext {
                !e2.is_dir
                    && e2
                        .name
                        .rsplit_once('.')
                        .map(|(_, y)| y.eq_ignore_ascii_case(x))
                        .unwrap_or(false)
            } else {
                !e2.is_dir && !e2.name.contains('.')
            };
            if hit {
                if select {
                    p.selection.items.insert(j);
                } else {
                    p.selection.items.remove(&j);
                }
            }
        }
    }

    /// Link (LinkDialog.cpp:353): диалог from/to + тип.
    fn open_link(&mut self) {
        let i = self.focused;
        let idxs = self.op_indices();
        if idxs.len() != 1 {
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: s::IDS_LINK.to_string(),
                text: s::IDS_SELECT_ONE_FILE.to_string(),
                yes_no: false,
            }));
            return;
        }
        let k = idxs[0];
        let Some(e) = self.panels[i].entries.get(k) else {
            return;
        };
        let from = self.panels[i].path.join(&e.name);
        let to_dir = if self.num_panels > 1 {
            self.panels[1 - i].path.clone()
        } else {
            self.panels[i].path.clone()
        };
        let to = to_dir.join(&e.name);
        self.m4 = Some(M4Dialog::Link(zfm_ui::dialogs::LinkState {
            from: from.to_string_lossy().into_owned(),
            to: to.to_string_lossy().into_owned(),
            kind: 0,
            error: String::new(),
        }));
    }

    fn do_link(&mut self, from: &str, to: &str, kind: usize) {
        let r = fs::create_link(std::path::Path::new(from), std::path::Path::new(to), kind);
        match r {
            Ok(()) => {
                self.refresh_panel(self.focused);
                self.status = s::STATUS_READY.to_string();
            }
            Err(e) => {
                self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                    title: s::IDS_LINK.to_string(),
                    text: e.to_string(),
                    yes_no: false,
                }));
            }
        }
    }

    /// Diff (PanelItemOpen.cpp:747): внешний diff-инструмент (super-mode).
    fn run_diff(&mut self) {
        let tool = self.prefs.diff_path.trim().to_string();
        if tool.is_empty() {
            return;
        }
        let left = self
            .panels
            .first()
            .and_then(|p| {
                p.selection
                    .items
                    .iter()
                    .next()
                    .map(|&k| p.path.join(&p.entries[k].name))
            })
            .unwrap_or_default();
        let right = self
            .panels
            .get(1)
            .and_then(|p| {
                p.selection
                    .items
                    .iter()
                    .next()
                    .map(|&k| p.path.join(&p.entries[k].name))
            })
            .unwrap_or_default();
        let r = fs::spawn_tool(&tool, &[left.as_path(), right.as_path()]);
        self.status = if r.is_ok() {
            s::STATUS_READY.to_string()
        } else {
            format!("Cannot start diff tool {tool}")
        };
    }

    /// VerCtrl (VerCtrl.cpp:141): Edit/Commit/Revert/Diff на теневых копиях.
    fn run_ver(&mut self, cmd: fs::VerCmd) {
        let i = self.focused;
        let verc = self.prefs.verctrl_path.trim().to_string();
        if verc.is_empty() {
            return;
        }
        let Some(k) = self.op_indices().into_iter().next() else {
            return;
        };
        let Some(e) = self.panels[i].entries.get(k) else {
            return;
        };
        let path = self.panels[i].path.join(&e.name);
        match fs::verctrl(cmd, std::path::Path::new(&verc), &path) {
            Ok(Some(shadow)) => {
                // Diff: внешний инструмент (как IDM_DIFF).
                let tool = self.prefs.diff_path.trim().to_string();
                if tool.is_empty() {
                    self.status = "Cannot start diff tool".to_string();
                    return;
                }
                let r = fs::spawn_tool(&tool, &[shadow.as_path(), path.as_path()]);
                self.status = if r.is_ok() {
                    s::STATUS_READY.to_string()
                } else {
                    format!("Cannot start diff tool {tool}")
                };
            }
            Ok(None) => {
                self.refresh_panel(i);
                self.status = s::STATUS_READY.to_string();
            }
            Err(text) => {
                self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                    title: "VerCtrl".to_string(),
                    text,
                    yes_no: false,
                }));
            }
        }
    }

    /// SHA-256 -> <stem>.sha256 (kHash_Generate_SHA256, ContextMenu.cpp:1085-1118).
    fn run_sha256_file(&mut self) {
        let i = self.focused;
        if self.panels[i].archive.is_some() {
            self.status = s::IDS_OPERATION_IS_NOT_SUPPORTED.to_string();
            return;
        }
        let names = self.panels[i].selected_names();
        if names.is_empty() {
            return;
        }
        let any_dir = self.panels[i]
            .selection
            .items
            .iter()
            .any(|&k| self.panels[i].entries.get(k).map(|e| e.is_dir) == Some(true));
        let folder_name = self.panels[i]
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let stem = compress::default_archive_stem(&names, any_dir, &folder_name);
        let out = self.panels[i].path.join(format!("{stem}.sha256"));
        match fs::write_sha256_file(&self.panels[i].path, &names, &out) {
            Ok(n) => {
                self.refresh_panel(i);
                self.status = format!("{n} file(s) -> {stem}.sha256");
            }
            Err(text) => {
                self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                    title: "SHA-256".to_string(),
                    text,
                    yes_no: false,
                }));
            }
        }
    }

    /// «Test archive : Checksum» (kHash_TestArc): `7z t -thash` по контрольным
    /// суммам (.sha256/.md5/.sfv) — cwd = папка, имена относительные.
    fn run_hash_test(&mut self) -> Task<Message> {
        let i = self.focused;
        if self.panels[i].archive.is_some() {
            self.status = s::IDS_OPERATION_IS_NOT_SUPPORTED.to_string();
            return Task::none();
        }
        let names = self.panels[i].selected_names();
        if names.is_empty() {
            return Task::none();
        }
        let mut args = vec!["t".to_string(), "-thash".to_string()];
        args.extend(names);
        let cwd = self.panels[i].path.clone();
        self.start_7z("Test", vec![(args, Some(cwd))])
    }

    /// Help Contents (F1): 7zFM открывает 7-zip.chm — у нас встроенный текст
    /// во временном файле, открытый просмотрщиком/ассоциацией ОС.
    fn run_help(&mut self) {
        let path = std::env::temp_dir().join("zfm_help.txt");
        if std::fs::write(&path, s::HELP_TEXT).is_err() {
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: s::IDS_ERROR_CAPTION.to_string(),
                text: s::IDS_CANNOT_START_EDITOR.to_string(),
                yes_no: false,
            }));
            return;
        }
        let viewer = self.prefs.viewer_path.trim().to_string();
        let r = if viewer.is_empty() {
            fs::open_outside(&path)
        } else {
            fs::spawn_tool(&viewer, std::slice::from_ref(&path.as_path()))
        };
        if r.is_err() {
            self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                title: s::IDS_ERROR_CAPTION.to_string(),
                text: s::IDS_CANNOT_START_EDITOR.to_string(),
                yes_no: false,
            }));
        } else {
            self.status = s::STATUS_READY.to_string();
        }
    }

    /// Benchmark 2 (super-mode, MyLoadMenu.cpp:918): `7z b -mm=*` —
    /// настоящий бенчмарк 7z по всем методам.
    fn start_benchmark2(&mut self) -> Task<Message> {
        self.start_7z(
            "Benchmark",
            vec![(vec!["b".to_string(), "-mm=*".to_string()], None)],
        )
    }

    /// Benchmark (MyBenchmark, MyLoadMenu.cpp:830-835): реальные замеры
    /// записи/чтения/хеша на временном файле (без фейковых цифр).
    fn run_benchmark(&mut self) {
        use std::io::{Read, Write};
        let size = 8usize * 1024 * 1024;
        let tmp = std::env::temp_dir().join(format!("zfm_bench_{}.bin", std::process::id()));
        let block = vec![0xA5u8; 64 * 1024];
        let t0 = std::time::Instant::now();
        let mut written = 0u64;
        let write_ok = std::fs::File::create(&tmp).and_then(|mut f| {
            while written < size as u64 {
                f.write_all(&block)?;
                written += block.len() as u64;
            }
            Ok(())
        });
        let write_secs = t0.elapsed().as_secs_f64();
        let t1 = std::time::Instant::now();
        let mut read_bytes = 0u64;
        let read_ok = std::fs::File::open(&tmp).and_then(|mut f| {
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                read_bytes += n as u64;
            }
            Ok(())
        });
        let read_secs = t1.elapsed().as_secs_f64();
        let t2 = std::time::Instant::now();
        let crc_ok = hash::hash_file("CRC32", std::path::Path::new(&tmp)).map(|_| ());
        let crc_secs = t2.elapsed().as_secs_f64();
        let t3 = std::time::Instant::now();
        let sha_ok = hash::hash_file("SHA256", std::path::Path::new(&tmp)).map(|_| ());
        let sha_secs = t3.elapsed().as_secs_f64();
        let _ = std::fs::remove_file(&tmp);
        let mb = |bytes: u64, secs: f64| {
            if secs > 0.0 {
                format!("{:.1} MB/s", bytes as f64 / 1_048_576.0 / secs)
            } else {
                "-".to_string()
            }
        };
        let mut rows = vec![];
        if write_ok.is_ok() {
            rows.push(("Write".to_string(), mb(written, write_secs)));
        }
        if read_ok.is_ok() {
            rows.push(("Read".to_string(), mb(read_bytes, read_secs)));
        }
        if crc_ok.is_ok() {
            rows.push(("CRC32".to_string(), mb(read_bytes, crc_secs)));
        }
        if sha_ok.is_ok() {
            rows.push(("SHA256".to_string(), mb(read_bytes, sha_secs)));
        }
        if rows.is_empty() {
            rows.push(("Error".to_string(), "Cannot create temp file".to_string()));
        }
        self.m4 = Some(M4Dialog::Checksum(zfm_ui::dialogs::ListState {
            title: s::IDS_BENCHMARK.to_string(),
            rows,
        }));
    }

    /// Закладка текущей папки (PanelFolderChange.cpp:335 SetBookmark).
    fn set_bookmark(&mut self, index: usize) {
        let path = self.panels[self.focused]
            .path
            .to_string_lossy()
            .into_owned();
        if let Some(slot) = self.fast_folders.get_mut(index) {
            *slot = path;
        }
        self.status = format!("{} {}", s::IDS_BOOKMARK, index);
    }

    /// Построение дерева меню (view + матчинг акселераторов).
    pub fn build_menus(&self) -> Vec<menu::TopMenu> {
        let p = &self.panels[self.focused];
        let names = p.selected_names();
        let first_is_dir = p
            .selection
            .items
            .iter()
            .next()
            .and_then(|&i| p.entries.get(i))
            .map(|e| e.is_dir)
            .unwrap_or(false);
        let folder_name = p
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let one_fs_file = names.len() == 1 && !first_is_dir;
        let read_only = std::fs::metadata(&p.path)
            .map(|m| m.permissions().readonly())
            .unwrap_or(false);
        let ctx = MenuCtx {
            prefs: &self.prefs,
            selected_names: &names,
            first_is_dir,
            folder_name: &folder_name,
            view_mode: p.view_mode,
            sort_id: p.sort.prop.sort_id(),
            fast_folders: &self.fast_folders,
            num_selected: names.len(),
            one_fs_file,
            read_only,
            flat_view: p.flat_view,
            time_level: match fs::timestamp_level() {
                fs::TimeLevel::Day => 0,
                fs::TimeLevel::Min => 1,
                fs::TimeLevel::Sec => 2,
                fs::TimeLevel::Ntfs => 3,
                fs::TimeLevel::Ns => 4,
            },
            time_utc: fs::timestamp_utc(),
            super_mode: self.prefs.super_mode(),
            verctrl: !self.prefs.verctrl_path.is_empty(),
        };
        menu::build(&ctx)
    }

    /// Акселератор главного меню (Win32 ACCELERATOR): вызывается для
    /// не перехваченных виджетами клавиш.
    fn menu_shortcut(
        &self,
        key: &keyboard::Key,
        location: keyboard::Location,
        modifiers: keyboard::Modifiers,
    ) -> Option<Cmd> {
        let menus = self.build_menus();
        zfm_ui::menu_bar::find_shortcut(&menus, key, location, modifiers)
    }

    /// M4-диалоги: итог → действие (OnCopy/OnOK-пути).
    fn m4_update(&mut self, msg: M4Msg) -> Task<Message> {
        // Отмена операции 7z: флаг в PROGRESS (worker убьёт процесс).
        if matches!(msg, M4Msg::CancelOp) {
            if let Ok(mut p) = compress::PROGRESS.lock() {
                p.cancel = true;
            }
            self.m4 = None;
            return Task::none();
        }
        let Some(dlg) = self.m4.as_mut() else {
            return Task::none();
        };
        let action = zfm_ui::dialogs::m4_update(dlg, msg);
        match action {
            zfm_ui::dialogs::Action::None | zfm_ui::dialogs::Action::Invalid => {}
            zfm_ui::dialogs::Action::Close => {
                // Закрытие без действия (в т.ч. клик по подложке) отменяет и
                // отложенную операцию — как ConfirmNo.
                self.m4 = None;
                self.pending = None;
            }
            zfm_ui::dialogs::Action::ConfirmYes => {
                self.m4 = None;
                let pending = self.pending.take();
                match pending {
                    Some(PendingOp::Delete(names)) => return self.do_delete(&names),
                    Some(PendingOp::Split { src, out, sizes }) => self.do_split(&src, &out, &sizes),
                    Some(PendingOp::Extract(mut jobs)) => {
                        // «Ask» → Да: перезаписывать (-aoa).
                        for (args, _) in &mut jobs {
                            args.push("-aoa".to_string());
                        }
                        return self.start_7z("Extract", jobs);
                    }
                    None => {}
                }
            }
            zfm_ui::dialogs::Action::ConfirmNo => {
                self.m4 = None;
                if let Some(PendingOp::Extract(mut jobs)) = self.pending.take() {
                    // «Ask» → Нет: пропускать существующие (-aos).
                    for (args, _) in &mut jobs {
                        args.push("-aos".to_string());
                    }
                    return self.start_7z("Extract", jobs);
                }
                self.pending = None;
            }
            zfm_ui::dialogs::Action::CopyOk(dest) => {
                self.m4 = None;
                return self.do_copy(&dest);
            }
            zfm_ui::dialogs::Action::SplitOk(path, volume, name) => {
                self.m4 = None;
                self.split_request(&path, &volume, &name);
            }
            zfm_ui::dialogs::Action::ComboOk(value) => {
                self.m4 = None;
                self.do_combine(&value);
            }
            zfm_ui::dialogs::Action::OptionsOk => {
                if let Some(M4Dialog::Options(s)) = self.m4.take() {
                    s.apply(&mut self.prefs);
                }
            }
            zfm_ui::dialogs::Action::PromptOk(purpose, value) => {
                self.m4 = None;
                return self.do_prompt(purpose, &value);
            }
            zfm_ui::dialogs::Action::LinkOk(from, to, kind) => {
                self.m4 = None;
                self.do_link(&from, &to, kind);
            }
        }
        Task::none()
    }

    /// Клавиши inline-редактора F2 (OnEndLabelEdit): Enter — commit, Esc —
    /// отмена, Backspace — удалить символ, printable — ввод.
    fn rename_key(&mut self, message: &Message) -> Task<Message> {
        let Message::DialogEvent(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat,
            text,
            ..
        }) = message
        else {
            return Task::none();
        };
        if *repeat {
            return Task::none();
        }
        let p = &mut self.panels[self.focused];
        match key {
            keyboard::Key::Named(keyboard::key::Named::Escape) => {
                p.rename = None;
            }
            keyboard::Key::Named(keyboard::key::Named::Enter) => {
                let i = self.focused;
                let Some((idx, text)) = self.panels[i].rename.take() else {
                    return Task::none();
                };
                let old = self.panels[i]
                    .entries
                    .get(idx)
                    .map(|e| e.name.clone())
                    .unwrap_or_default();
                // Внутри архива: `7z rn <arc> <rel> <rel_new>` (переименование
                // папки тянет детей — проверено живьём).
                if let Some(arc) = self.panels[i].archive.as_ref() {
                    let args = vec![
                        "rn".to_string(),
                        arc.arc_path.to_string_lossy().into_owned(),
                        arc.rel_of(&old),
                        arc.cwd.clone() + text.trim(),
                    ];
                    self.op_panel = i;
                    return self.start_7z("Rename", vec![(args, None)]);
                }
                let dir = self.panels[i].path.clone();
                match fs::rename_item(&dir, &old, text.trim()) {
                    Ok(()) => {
                        let path = dir.clone();
                        self.panels[i].navigate(path);
                        self.status = format!("Renamed '{old}' to '{}'", text.trim());
                    }
                    Err(_) => {
                        self.m4 = Some(M4Dialog::Confirm(zfm_ui::dialogs::ConfirmState {
                            title: s::IDS_ERROR_RENAMING.to_string(),
                            text: format!("Cannot rename '{old}'"),
                            yes_no: false,
                        }));
                    }
                }
            }
            keyboard::Key::Named(keyboard::key::Named::Backspace) => {
                if let Some((_, text)) = p.rename.as_mut() {
                    text.pop();
                }
            }
            _ => {
                if let Some(t) = text
                    && !modifiers.control()
                    && !modifiers.alt()
                {
                    for c in t.chars() {
                        if !c.is_control()
                            && let Some((_, text)) = p.rename.as_mut()
                        {
                            text.push(c);
                        }
                    }
                }
            }
        }
        Task::none()
    }

    /// Индексы под операцию (Get_ItemIndices_OperSmart): выделенные, иначе
    /// сфокусированный.
    fn op_indices(&self) -> Vec<usize> {
        let p = &self.panels[self.focused];
        if p.selection.count() > 0 {
            p.selection.items.iter().copied().collect()
        } else if !p.entries.is_empty() {
            vec![0]
        } else {
            Vec::new()
        }
    }

    fn refresh_panel(&mut self, i: usize) {
        if self.panels[i].archive.is_some() {
            let cwd = self.panels[i]
                .archive
                .as_ref()
                .map(|a| a.cwd.clone())
                .unwrap_or_default();
            self.panels[i].archive_rebuild(&cwd);
            return;
        }
        let p = self.panels[i].path.clone();
        self.panels[i].navigate(p);
    }

    /// Info-строка CopyDialog (GetItemsInfoString, App.cpp:500).
    fn items_info_string(&self) -> String {
        let p = &self.panels[self.focused];
        let mut num_dirs = 0u64;
        let mut num_files = 0u64;
        let mut dirs_size = 0u64;
        let mut files_size = 0u64;
        let mut names = Vec::new();
        for &i in &p.selection.items {
            if let Some(e) = p.entries.get(i) {
                if e.is_dir {
                    num_dirs += 1;
                    dirs_size += e.size;
                } else {
                    num_files += 1;
                    files_size += e.size;
                }
                names.push(e.name.clone());
            }
        }
        let mut info = String::new();
        if num_dirs > 0 {
            info += &format!(
                "Folders: {num_dirs}    ( {} )\n",
                compress::mem_size_display(dirs_size)
            );
        }
        if num_files > 0 {
            info += &format!(
                "Files: {num_files}    ( {} )\n",
                compress::mem_size_display(files_size)
            );
        }
        info += &format!(
            "Size: {}\n\n{}\n",
            compress::mem_size_display(files_size + dirs_size),
            p.path.display()
        );
        for n in names.iter().take(6) {
            info += n;
            info.push('\n');
        }
        info
    }

    /// Обработка событий диалога «Add to Archive».
    fn add_dialog_update(&mut self, msg: AddMsg) -> Task<Message> {
        let outcome = {
            let Some(dlg) = self.add_dialog.as_mut() else {
                return Task::none();
            };
            zfm_ui::dialogs::add_update(dlg, msg)
        };
        match outcome {
            zfm_ui::dialogs::Outcome::None | zfm_ui::dialogs::Outcome::Invalid => {}
            zfm_ui::dialogs::Outcome::Cancel => self.add_dialog = None,
            zfm_ui::dialogs::Outcome::Ok { arc_path } => {
                // OK → закрыть диалог и запустить консольный 7z (async).
                let state = self.add_dialog.take();
                let names = self.panels[self.focused].selected_names();
                let args = state
                    .as_ref()
                    .map(|st| build_add_args(st, &arc_path, &names))
                    .unwrap_or_default();
                let cwd = self.panels[self.focused].path.clone();
                self.status = format!("Compressing to {arc_path}");
                if self.email_after.is_some() {
                    self.email_after = Some(PathBuf::from(&arc_path));
                }
                return self.start_7z("Compress", vec![(args, Some(cwd))]);
            }
        }
        Task::none()
    }

    pub fn update_impl(&mut self, message: Message) -> Task<Message> {
        // Слои (Win32 EnableWindow): модальный диалог или inline-rename не
        // оставляют попапов меню/колонок поверх себя.
        if self.m4.is_some()
            || self.add_dialog.is_some()
            || self.folders_dialog.is_some()
            || self.panels[self.focused].rename.is_some()
        {
            for p in &mut self.panels {
                p.context_menu = None;
                p.cols_menu = None;
            }
        }
        // Трекинг модификаторов — всегда (Ctrl/Shift+клик в диалогах).
        if let Message::DialogEvent(keyboard::Event::ModifiersChanged(m)) = &message {
            self.modifiers = *m;
            return Task::none();
        }
        // Результат консольного 7z — до модальных guard'ов (мог быть Esc).
        if let Message::ProgressTick = message {
            if let Some(M4Dialog::Progress(s)) = &mut self.m4
                && let Ok(p) = compress::PROGRESS.lock()
            {
                s.pct = p.pct;
                s.total = p.total;
                s.current = p.current.clone();
            }
            return Task::none();
        }
        if let Message::ArchiveOpDone { op, ok, summary } = message {
            return self.on_archive_done(op, ok, summary);
        }
        // Тех. свойства архива — тоже до guard'ов.
        if let Message::ArchiveProps { name, result } = message {
            return self.on_archive_props(name, result);
        }
        // Листинг архива — тоже до guard'ов.
        if let Message::ArchiveListed {
            panel,
            arc_path,
            type_hint,
            result,
        } = message
        {
            return self.on_archive_listed(panel, arc_path, type_hint, result);
        }
        // Inline-rename F2: клавишный поток идёт в редактор имени.
        if self.panels[self.focused].rename.is_some() {
            return self.rename_key(&message);
        }
        // Модальность (Win32): пока открыт диалог — глушим всё, кроме него.
        if self.extract_dialog.is_some() {
            return match message {
                Message::Extract(msg) => self.extract_dialog_update(msg),
                Message::DialogEvent(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(keyboard::key::Named::Escape),
                    ..
                }) => {
                    self.extract_dialog = None;
                    Task::none()
                }
                _ => Task::none(),
            };
        }
        if self.m4.is_some() {
            return match message {
                Message::M4(msg) => self.m4_update(msg),
                Message::DialogEvent(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(keyboard::key::Named::Escape),
                    repeat: false,
                    ..
                }) => {
                    self.m4 = None;
                    Task::none()
                }
                _ => Task::none(),
            };
        }
        if self.add_dialog.is_some() {
            return match message {
                Message::AddArchive(msg) => self.add_dialog_update(msg),
                Message::DialogEvent(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(keyboard::key::Named::Escape),
                    repeat: false,
                    ..
                }) => {
                    self.add_dialog = None;
                    Task::none()
                }
                _ => Task::none(),
            };
        }
        if self.folders_dialog.is_some() {
            return match message {
                Message::FoldersDialog(msg) => self.folders_dialog_update(msg),
                Message::DialogEvent(ev) => dialog_key_msg(&ev)
                    .map(|msg| self.folders_dialog_update(msg))
                    .unwrap_or_else(Task::none),
                _ => Task::none(),
            };
        }
        // Esc — закрытие контекстного меню заголовков (TrackPopupMenu).
        if let Message::DialogEvent(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            repeat: false,
            ..
        }) = &message
        {
            for p in &mut self.panels {
                let had_cols = p.cols_menu.take().is_some();
                let had_ctx = p.context_menu.take().is_some();
                if had_cols || had_ctx {
                    break;
                }
            }
        }
        match message {
            Message::SplitterMoved(pos) => self.splitter_pos = pos,
            Message::Panel(i, msg) => {
                if i < 2 {
                    self.focused = i;
                    return self.update_panel(i, msg);
                }
            }
            Message::Menu(Cmd::Exit) => return iced::exit(),
            Message::Menu(cmd) => return self.handle_menu(cmd),
            Message::DialogEvent(keyboard::Event::KeyPressed {
                key,
                location,
                modifiers,
                repeat: false,
                ..
            }) => {
                // Акселераторы (Win32 ACCELERATOR) — для клавиш, не забранных
                // виджетами (keyboard::listen): не мешает вводу в поля текста.
                if let Some(cmd) = self.menu_shortcut(&key, location, modifiers) {
                    if cmd == Cmd::Exit {
                        return iced::exit();
                    }
                    return self.handle_menu(cmd);
                }
            }
            _ => {}
        }
        Task::none()
    }

    pub fn view_impl(&self) -> Element<'_, Message> {
        let menus = self.build_menus();

        // Модальность (Win32 EnableWindow): меню заблокировано при любом
        // модальном диалоге и inline-редакторе F2 (клавиши не перехватываются).
        let menu_enabled = self.folders_dialog.is_none()
            && self.m4.is_none()
            && self.add_dialog.is_none()
            && self.extract_dialog.is_none()
            && self.panels[self.focused].rename.is_none();
        let menubar = Element::new(
            MenuBar::new(menus, Message::Menu)
                .context_popup(
                    self.panels[self.focused]
                        .context_menu
                        .map(|(x, y)| iced::Point::new(x, y)),
                )
                .enabled(menu_enabled),
        );
        let toolbars = toolbar(&self.prefs, Message::Menu);

        let body: Element<'_, Message> = if self.num_panels == 2 {
            row![
                container(panel_view(self, 0)).width(Length::Fixed(self.splitter_pos)),
                Element::from(Splitter::new(self.splitter_pos, Message::SplitterMoved)),
                container(panel_view(self, 1)).width(Length::Fill),
            ]
            .height(Length::Fill)
            .into()
        } else {
            row![panel_view(self, self.focused)]
                .height(Length::Fill)
                .into()
        };

        let base = container(column![menubar, toolbars, body])
            .width(Length::Fill)
            .height(Length::Fill);

        let mut layer: Element<'_, Message> = base.into();

        // Контекстное меню заголовков колонок (ПКМ по шапке списка).
        if let Some((i, x, y)) = self
            .panels
            .iter()
            .enumerate()
            .find_map(|(i, p)| p.cols_menu.map(|(x, y)| (i, x, y)))
        {
            layer = iced::widget::stack![
                layer,
                cols_menu::view(
                    &self.panels[i].visible_cols,
                    (x, y),
                    move |c| Message::Panel(i, PanelMsg::ToggleColumn(c)),
                    Message::Panel(i, PanelMsg::CloseColsMenu),
                ),
            ]
            .into();
        }

        // Модальный слой диалога поверх окна (stack: события — сверху вниз).
        if let Some(dlg) = &self.folders_dialog {
            layer = iced::widget::stack![
                layer,
                zfm_ui::dialogs::folders_view(dlg, Message::FoldersDialog),
            ]
            .into();
        }
        if let Some(dlg) = &self.add_dialog {
            layer =
                iced::widget::stack![layer, zfm_ui::dialogs::add_view(dlg, Message::AddArchive),]
                    .into();
        }
        if let Some(dlg) = &self.extract_dialog {
            layer =
                iced::widget::stack![layer, zfm_ui::dialogs::extract_view(dlg, Message::Extract),]
                    .into();
        }
        if let Some(dlg) = &self.m4 {
            layer = iced::widget::stack![layer, zfm_ui::dialogs::m4_view(dlg, Message::M4),].into();
        }
        layer
    }
}

/// Вид панели: адресная строка + список + статус-бар (Panel.cpp:605-641).
fn panel_view<'a>(app: &'a App, i: usize) -> Element<'a, Message> {
    let p = &app.panels[i];
    let crumbs: Vec<(usize, String)> = p
        .breadcrumbs()
        .into_iter()
        .map(|(d, l, _)| (d, l))
        .collect();

    let addr = address_bar(
        &p.address_input,
        crumbs,
        p.history_open,
        Message::Menu,
        move |v| Message::Panel(i, PanelMsg::AddressInput(v)),
        move || Message::Panel(i, PanelMsg::AddressSubmit),
        move || Message::Panel(i, PanelMsg::HistoryToggle),
        move |k| Message::Panel(i, PanelMsg::CrumbPick(k)),
    );
    let list = details_list::details_list(
        &p.entries,
        &p.selection,
        &p.sort,
        &app.prefs,
        p.view_mode,
        &p.visible_cols,
        &p.col_w,
        move |k: usize, ctrl: bool, shift: bool| {
            Message::Panel(i, PanelMsg::ListClick(k, ctrl, shift))
        },
        move |k| Message::Panel(i, PanelMsg::ListActivate(k)),
        move |c| Message::Panel(i, PanelMsg::ListHeader(c)),
        move |x, y| Message::Panel(i, PanelMsg::HeaderCtx(x, y)),
        move |c: usize, w: f32| Message::Panel(i, PanelMsg::ColWidth(c, w)),
        move |k, x, y| Message::Panel(i, PanelMsg::ContextMenu(k, x, y)),
        p.rename.clone(),
    );
    let status = panel_status(
        p.selection.count(),
        p.entries.len(),
        p.selected_size(),
        p.focused_entry().map(|e| e.size),
        p.focused_entry().map(|e| e.modified_text()),
        &app.status,
    );

    column![addr, list, status]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

#[allow(dead_code)] // используется из main.rs; в test-крейте — нет
pub fn run() -> iced::Result {
    // Отладочный билд живёт в папке бинарника (target/…), а не в папке
    // пользователя — безопасность на этапе отладки (2026-11-24).
    #[cfg(debug_assertions)]
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let _ = std::env::set_current_dir(dir);
    }
    iced::application(App::default, update, view)
        .title("7-Zip")
        .window(iced::window::Settings {
            size: Size::new(1000.0, 700.0),
            ..Default::default()
        })
        .scale_factor(|_| 1.0)
        .subscription(subscribe)
        .theme(iced::Theme::Light)
        .style(|_state, _theme| iced::theme::Style {
            background_color: theme::CHROME_BG,
            text_color: theme::TEXT,
        })
        .run()
}

/// Клавиши модального диалога (Enter/Esc/Delete/Ctrl+A/Ctrl+C).
fn dialog_key_msg(ev: &keyboard::Event) -> Option<FoldersDialogMsg> {
    let keyboard::Event::KeyPressed {
        key,
        modifiers,
        repeat,
        ..
    } = ev
    else {
        return None;
    };
    if *repeat {
        return None;
    }
    use iced::keyboard::key;
    match key {
        keyboard::Key::Named(key::Named::Enter) => Some(FoldersDialogMsg::Activate),
        keyboard::Key::Named(key::Named::Escape) => Some(FoldersDialogMsg::Cancel),
        keyboard::Key::Named(key::Named::Delete) => Some(FoldersDialogMsg::Delete),
        keyboard::Key::Character(c) if modifiers.control() && c.eq_ignore_ascii_case("a") => {
            Some(FoldersDialogMsg::SelectAll)
        }
        keyboard::Key::Character(c) if modifiers.control() && c.eq_ignore_ascii_case("c") => {
            Some(FoldersDialogMsg::Copy)
        }
        _ => None,
    }
}

/// Подписка на клавиатуру (keyboard::listen — события, не пойманные
/// виджетами): клавиши диалогов + трекинг модификаторов.
pub fn subscribe(_state: &App) -> Subscription<Message> {
    keyboard::listen().map(Message::DialogEvent)
}

// Свободные функции — для HRTB `for<'a> ViewFn<'a, …>` builder'а iced.
pub fn update(state: &mut App, message: Message) -> Task<Message> {
    state.update_impl(message)
}

pub fn view(state: &App) -> Element<'_, Message> {
    state.view_impl()
}

// ─────────────── Аргументы консольного 7z для Add-диалога ───────────────

/// Команды 7z, которым `-p{пароль}` нужен всегда: чтение архива.
/// Пустой пароль (`-p`) = fail-fast на зашифрованном архиве (без запроса).
const READ_CMDS: &[&str] = &["l", "x", "e", "t"];

/// Подстановка `-p{пароль}` в задачи запуска 7z (правило tty):
/// * команды чтения (`l/x/e/t`) — всегда, пустой пароль = `-p` (fail-fast);
/// * команды записи (`a/u/d/rn`) — ТОЛЬКО с непустым паролем: пустой `-p`
///   включает шифрование вывода → 7z печатает «Enter password:» и ВИСНЕТ
///   вечно (живьём проверено на 7z 25.01 — баг «архив не создаётся»);
/// * уже заданный свой `-p` (создание архива с шифрованием) не трогаем.
pub fn apply_password(jobs: &mut [(Vec<String>, Option<PathBuf>)], password: &str) {
    for (args, _) in jobs.iter_mut() {
        if args.iter().any(|a| a.starts_with("-p")) {
            continue;
        }
        // Команда — первый не-флаг (7z: `7z <command> [<switches>…] …`);
        // защита от перестановок — read-команда без -p виснет на запросе.
        let cmd = args
            .iter()
            .find(|a| !a.starts_with('-'))
            .map(String::as_str)
            .unwrap_or("");
        if !READ_CMDS.contains(&cmd) && password.is_empty() {
            continue;
        }
        args.push(format!("-p{password}"));
    }
}

/// Соответствия резолверов диалога → свитчи 7z: `a`/`u`, `-t`, `-mx`, `-mm`,
/// `-md`, `-ms`, `-mmt`, `-p`/`-mhe`, `-mem=AES256`, `-v`, `-sfx`, `-sdel`,
/// доп. params (split_whitespace); files — имена относительно cwd панели.
pub fn build_add_args(
    state: &zfm_ui::dialogs::AddArchiveState,
    arc_path: &str,
    files: &[String],
) -> Vec<String> {
    use zfm_core::compress as c;
    let info = state.info();
    let level = c::level_items(info)
        .get(state.level)
        .map(|(l, _)| *l)
        .unwrap_or(5);
    // update_mode ≠ 0 → «Add and update files» и др. = режим u.
    let mut args = vec![
        if state.update_mode == 0 { "a" } else { "u" }.to_string(),
        format!("-t{}", info.name.to_lowercase()),
        format!("-mx={level}"),
    ];
    if let Some(name) = state
        .effective_method()
        .filter(|_| !(level == 0 && info.format != c::Format::Tar))
        .or_else(|| (level == 0 && info.format != c::Format::Tar).then_some(c::Method::Copy))
        .and_then(cli_method_name)
    {
        args.push(format!("-mm={name}"));
    }
    args.push(format!("-md={}", cli_size(state.resolved_dict())));
    let solid = match state.solid_items().get(state.solid) {
        Some(Some(v)) => *v,
        Some(None) => c::auto_solid(info, state.effective_method(), state.resolved_dict()),
        None => c::K_SOLID_FULL,
    };
    match solid {
        c::K_SOLID_NO => args.push("-ms=off".to_string()),
        c::K_SOLID_FULL => args.push("-ms=on".to_string()),
        v => args.push(format!("-ms={}", cli_size(v))),
    }
    args.push(format!("-mmt={}", state.resolved_threads()));
    if !state.password1.is_empty() {
        args.push(format!("-p{}", state.password1));
        if state.enc_names && info.format == c::Format::SevenZip {
            args.push("-mhe=on".to_string());
        }
    }
    if info.format == c::Format::Zip && state.enc_method == 1 {
        args.push("-mem=AES256".to_string());
    }
    if !state.volume.trim().is_empty() {
        args.push(format!("-v{}", state.volume.trim()));
    }
    if state.sfx {
        args.push("-sfx".to_string());
    }
    if state.del_after {
        args.push("-sdel".to_string());
    }
    args.extend(state.params.split_whitespace().map(str::to_string));
    args.push(arc_path.to_string());
    args.extend(files.iter().cloned());
    args
}

/// Метод → имя свитча -mm= (None — не передавать: auto или тар-специфика).
fn cli_method_name(m: zfm_core::compress::Method) -> Option<&'static str> {
    use zfm_core::compress::Method as M;
    Some(match m {
        M::Copy => "Copy",
        M::Lzma => "LZMA",
        M::Lzma2 => "LZMA2",
        M::Ppmd | M::PpmdZip => "PPMd",
        M::BZip2 => "BZip2",
        M::Deflate => "Deflate",
        M::Deflate64 => "Deflate64",
        M::Gnu | M::Posix => return None,
    })
}

/// Байты → вид свитча 7z (64m / 8g / 4096).
fn cli_size(bytes: u64) -> String {
    const M: u64 = 1024 * 1024;
    if bytes == 0 {
        "0".to_string()
    } else if bytes.is_multiple_of(M) {
        format!("{}m", bytes / M)
    } else if bytes.is_multiple_of(1024) {
        format!("{}k", bytes / 1024)
    } else {
        bytes.to_string()
    }
}

/// Последовательный запуск jobs консольным 7z (в worker-потоке): (ok, summary).
/// success → хвост последнего вывода; ошибка → последние строки + останов.
pub fn run_7z_jobs(
    exe: &std::path::Path,
    jobs: &[(Vec<String>, Option<PathBuf>)],
) -> (bool, String) {
    let mut ok = true;
    let mut summary = String::new();
    for (args, cwd) in jobs {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        match compress::run_7z(exe, &refs, cwd.as_deref()) {
            Ok(out) => {
                let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
                text.push_str(&String::from_utf8_lossy(&out.stderr));
                if out.status.success() {
                    summary = text
                        .lines()
                        .rev()
                        .find(|l| !l.trim().is_empty())
                        .unwrap_or("Everything is Ok")
                        .to_string();
                } else {
                    ok = false;
                    let tail: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
                    let start = tail.len().saturating_sub(6);
                    summary = tail[start..].join("\n");
                    break;
                }
            }
            Err(e) => {
                ok = false;
                summary = format!("7z: {e}");
                break;
            }
        }
    }
    (ok, summary)
}
