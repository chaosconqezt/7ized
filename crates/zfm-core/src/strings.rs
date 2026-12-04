//! Все подписи UI. Каждая строка сопровождается ссылкой на источник
//! (`файл:строка` в `ref/7zip`). Придуманных строк быть не должно.
//! Сами тексты пунктов меню живут в `ui/menu_model.rs` (тоже со ссылками).

// Константы из .rc: часть войдёт в диалоги/тултипы M2-M5 (инвентарь §8).
// ——— Главное окно ———
// resourceGui.h:3001 / resourceGui.rc:5 — в оригинале «There are no errors» (диагностика).
// Статус-бар 7zFM: IDS_N_SELECTED_ITEMS, resource.rc:192.
pub const N_SELECTED_ITEMS: &str = "{0} object(s) selected"; // resource.rc:192
pub const STATUS_READY: &str = ""; // по умолчанию статус пуст (как в оригинале)

// ——— Тулбары (тексты кнопок) ———
pub const BUTTON_COPY: &str = "Copy"; // IDS_BUTTON_COPY, resource.rc:239
pub const BUTTON_MOVE: &str = "Move"; // IDS_BUTTON_MOVE, resource.rc:240
pub const BUTTON_DELETE: &str = "Delete"; // IDS_BUTTON_DELETE, resource.rc:241
pub const BUTTON_INFO: &str = "Info"; // IDS_BUTTON_INFO, resource.rc:242
pub const BUTTON_ADD: &str = "Add"; // IDS_ADD, resource.rc:235
pub const BUTTON_EXTRACT: &str = "Extract"; // IDS_EXTRACT, resource.rc:236
pub const BUTTON_TEST: &str = "Test"; // IDS_TEST, resource.rc:237

// ——— Адресная строка / навигация ———
pub const UP_ONE_LEVEL: &str = "Up One Level"; // resource.rc:125 (View menu text reused for tooltip)
pub const OPEN_ROOT_FOLDER: &str = "Open Root Folder"; // resource.rc:124

// ——— Список файлов: имена колонок (PropertyName.rc) ———
pub const COL_NAME: &str = "Name"; // IDS_PROP_NAME, PropertyName.rc:8
pub const COL_SIZE: &str = "Size"; // IDS_PROP_SIZE, PropertyName.rc:11
pub const COL_MODIFIED: &str = "Modified"; // IDS_PROP_MTIME, PropertyName.rc:16
pub const COL_CREATED: &str = "Created"; // IDS_PROP_CTIME, PropertyName.rc:14
pub const COL_ACCESSED: &str = "Accessed"; // IDS_PROP_ATIME, PropertyName.rc:15
pub const COL_ATTRIBUTES: &str = "Attributes"; // IDS_PROP_ATTRIBUTES, PropertyName.rc:13
pub const COL_PACKED: &str = "Packed Size"; // IDS_PROP_PACKED_SIZE, PropertyName.rc:12
pub const COL_CRC: &str = "CRC"; // IDS_PROP_CRC, PropertyName.rc:23
pub const COL_METHOD: &str = "Method"; // IDS_PROP_METHOD, PropertyName.rc:26
pub const COL_BLOCK: &str = "Block"; // IDS_PROP_BLOCK, PropertyName.rc:31
pub const COL_COMMENT: &str = "Comment"; // IDS_PROP_COMMENT, PropertyName.rc:32
pub const COL_ENCRYPTED: &str = "Encrypted"; // IDS_PROP_ENCRYPTED, PropertyName.rc:19
pub const COL_SPLIT_BEFORE: &str = "Split Before"; // IDS_PROP_SPLIT_BEFORE, PropertyName.rc:20
pub const COL_SPLIT_AFTER: &str = "Split After"; // IDS_PROP_SPLIT_AFTER, PropertyName.rc:21
pub const COL_FOLDER: &str = "Folder"; // IDS_PROP_IS_FOLDER, PropertyName.rc:10
pub const COL_FILES: &str = "Files"; // IDS_PROP_FILES, PropertyName.rc:36
pub const COL_FOLDERS: &str = "Folders"; // IDS_PROP_FOLDERS, PropertyName.rc:35
pub const COL_PATH_PREFIX: &str = "Path Prefix"; // IDS_PROP_PREFIX, PropertyName.rc:34
pub const COL_TOTAL_SIZE: &str = "Total Size"; // IDS_PROP_TOTAL_SIZE, PropertyName.rc:60
pub const COL_SOLID: &str = "Solid"; // IDS_PROP_SOLID, PropertyName.rc:17
pub const COL_ERROR: &str = "Error"; // IDS_PROP_ERROR, PropertyName.rc:59

// ── M4 (STRINGTABLE resource.rc:205-256, resourceGui.rc:11-12) ──
pub const IDS_CONFIRM_FILE_DELETE: &str = "Confirm File Delete";
pub const IDS_CONFIRM_FOLDER_DELETE: &str = "Confirm Folder Delete";
pub const IDS_CONFIRM_ITEMS_DELETE: &str = "Confirm Multiple File Delete";
pub const IDS_ERROR_RENAMING: &str = "Error Renaming File or Folder";
pub const IDS_ERROR_DELETING: &str = "Error Deleting File or Folder";
pub const IDS_SELECT_ONE_FILE: &str = "You must select one file";
pub const IDS_PROPERTIES: &str = "Properties";
pub const IDS_SPLIT: &str = "Split File";
pub const IDS_SPLIT_CONFIRM_TITLE: &str = "Confirm Splitting";
pub const IDS_SPLIT_VOL_MUST_BE_SMALLER: &str =
    "Volume size must be smaller than size of original file";
pub const IDS_COMBINE: &str = "Combine Files";
pub const IDS_COMBINE_TO: &str = "Combine to:";
pub const IDS_COMBINE_SELECT_ONE_FILE: &str = "Select only first part of split file";
pub const IDS_COMBINE_CANT_DETECT_SPLIT_FILE: &str = "Cannot detect file as split file";
pub const IDS_COMBINE_CANT_FIND_MORE_THAN_ONE_PART: &str =
    "Cannot find more than one part of split file";
pub const IDS_CHECKSUM_INFORMATION: &str = "Checksum information";
pub const IDS_OPERATION_IS_NOT_SUPPORTED: &str = "Operation is not supported.";
pub const IDS_7Z_NOT_FOUND: &str =
    "Console 7-Zip not found: put 7z.exe / 7zz next to the program or set ZFM_7Z.";

// ───── M5: Create/Select/Comment/Link (resource.rc STRINGTABLE) ─────
pub const IDS_CREATE_FOLDER: &str = "Create Folder";
pub const IDS_CREATE_FOLDER_NAME: &str = "Folder name:";
pub const IDS_CREATE_FOLDER_DEFAULT_NAME: &str = "New Folder";
pub const IDS_CREATE_FOLDER_ERROR: &str = "Error Creating Folder";
pub const IDS_CREATE_FILE: &str = "Create File";
pub const IDS_CREATE_FILE_NAME: &str = "File Name:";
pub const IDS_CREATE_FILE_DEFAULT_NAME: &str = "New File";
pub const IDS_CREATE_FILE_ERROR: &str = "Error Creating File";
pub const IDS_COMMENT: &str = "Comment";
pub const IDS_COMMENT2: &str = "Comment:";
pub const IDS_SELECT: &str = "Select";
pub const IDS_DESELECT: &str = "Deselect";
pub const IDS_SELECT_MASK: &str = "Mask:";
pub const IDS_FOLDERS_HISTORY: &str = "Folders History";
pub const IDS_CANNOT_START_EDITOR: &str = "Cannot start editor.";
pub const IDS_LINK: &str = "Link";
pub const IDS_LINK_FROM: &str = "Link from:";
pub const IDS_LINK_TO: &str = "Link to:";
pub const IDS_LINK_TYPE: &str = "Link Type";
pub const IDS_LINK_TYPE_HARD: &str = "Hard Link";
pub const IDS_LINK_TYPE_SYM_FILE: &str = "File Symbolic Link";
pub const IDS_LINK_TYPE_SYM_DIR: &str = "Directory Symbolic Link";
pub const IDS_LINK_TYPE_JUNCTION: &str = "Directory Junction";
pub const IDS_LINK_TYPE_WSL: &str = "WSL";
pub const IDS_BOOKMARK: &str = "Bookmark";
// Собственные строки (не из .rc) — помечены.
pub const IDS_HELP_NOT_AVAILABLE: &str = "Help file is not included in this build.";
pub const IDS_ERROR_CAPTION: &str = "Error";
pub const IDS_BENCHMARK: &str = "Benchmark";

// Help Contents (F1): 7zFM открывает 7-zip.chm — встроенная справка.
pub const HELP_TEXT: &str = "\
7-Zip File Manager — help
========================

File menu
  Open (Enter)            Open folder / archive / file (association)
  Open Inside (Ctrl+PgDn) Show archive as folder
  Open as archive         Open forcing type (7z, zip, cab, rar, ...)
  View / Edit (F3 / F4)   Viewer / editor (Options)
  Extract files...        Extract archive (7z x)
  Test archive            Test integrity (7z t)
  Add to archive...       Create archive (7z a)
  Compress and email...   Create archive and attach to a new message
  SHA-256 -> file.sha256  Write checksum file (md5sum format)
  Test archive : Checksum Verify checksum file (7z t -thash)

Inside an archive
  Enter                   Go into folder
  Backspace / Alt+Up      Go up; from root - leave the archive
  Extract / Test          Work on the open archive
  F3                      Extract to temp and open

Version control (Options: VerCtrl path)
  Ver Edit                Make file writable, save shadow copy
  Ver Commit              Make file read-only
  Ver Revert              Restore from shadow copy
  Ver Diff                Compare with shadow copy (Diff tool)

Tools
  Benchmark               Disk read/write speed
  Benchmark 2             7-Zip benchmark, all methods (super-mode)

Archive operations require the console 7-Zip (7z.exe / 7zz) next to
the program or in PATH; ZFM_7Z overrides the location.
";
