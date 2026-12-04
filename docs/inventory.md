# Инвентаризация UI 7-Zip File Manager (M0)

**Источник истины:** <https://github.com/ip7z/7zip>, ветка `main`, клон в `/home/user/ref/7zip`.
**Коммит:** `d3296e39e1f1f92c7b41c0c3848e65640428d42d` (2026-11-07, тег 26.06).
**Версия продукта:** 26.06 (`C/7zVersion.h:1-5`, `MY_DATE "2026-11-06"`).

**Конвенция ссылок.** Короткий путь означает файл внутри `ref/7zip/CPP/7zip/UI/` (или иной корень, явно указанный). Формат `файл:строка`. Все строки взяты из исходников; ничего не додумано. Расхождения с ТЗ вынесены в раздел 9, открытые вопросы — в раздел 10.

| Короткое имя | Полный путь |
|---|---|
| `resource.rc`, `resource.h` | `CPP/7zip/UI/FileManager/` |
| `MyLoadMenu.cpp/.h`, `App.cpp/.h`, `Panel*.cpp`, `PanelItems.cpp`, `PanelMenu.cpp`, `ViewSettings.cpp`, `FSFolder.cpp/.h`, `SplitUtils.cpp`, `MenuPage.cpp`, `OptionsDialog.cpp`, `PanelFolderChange.cpp`, `PanelSplitFile.cpp`, `PanelCrc.cpp` | `CPP/7zip/UI/FileManager/` |
| `CompressDialog.rc/.cpp`, `CompressDialogRes.h`, `ExtractDialog.rc/.cpp`, `ExtractDialogRes.h`, `Extract.rc`, `BenchmarkDialog.rc`, `CompressOptionsDialog.rc`, `resource2.rc`, `resource3.rc`, `UpdateGUI.cpp` | `CPP/7zip/UI/GUI/` |
| `resource2.rc` (строки shell-глаголов), `ContextMenu.cpp/.h`, `ContextMenuFlags.h` | `CPP/7zip/UI/Explorer/` |
| `GuiCommon.rc` | `CPP/7zip/` |
| `PropertyID` (`kpid*`) | `CPP/7zip/PropID.h` (семантика), имена колонок — `FileManager/PropertyName.rc` |

**Глобальные макросы раскладки** (`GuiCommon.rc:12-56`): `m=8` (отступ), `bxs=64`/`bys=16` (кнопка), `bxsDots=20` (кнопка «...»), `xs=xc+2m`, `ys=yc+2m`, `bx1=xs-m-bxs`, `bx2=bx1-m-bxs`, `bx3=bx2-m-bxs`, `by=ys-m-bys`, `by2=by-m-bys`, `MY_MODAL_DIALOG_STYLE` = `DS_MODALFRAME|DS_CENTER|WS_POPUP|WS_CAPTION|WS_SYSMENU`, `MY_FONT` = `MS Shell Dlg 8`. `OK_CANCEL` = «OK»(`IDOK`, `bx2`) + «Cancel»(`IDCANCEL`, `bx1`) (`GuiCommon.rc:57-60`). Шрифт всего UI — 8pt MS Shell Dlg (≈ Tahoma 8 в Win32).

---

## 1. Главное окно

### 1.1 Каркас

Окно `7zFM` (`FM.cpp`, `App.cpp`): сверху — **меню-бар** (§2), под ним **два тулбара** (§1.2), **адресная строка** с комбобоксом истории и кнопками навигации, рабочая область: **дерево папок** слева (опционально) + **одна/две панели** списка файлов (F9), снизу **статус-бар**. Размеры/расположение панелей — по `App.cpp`/`Panel.cpp` (уточняется в M1/M2).

- Клавиши: `F9` — 2 Panels (`resource.rc:109`), `Backspace` — Up One Level (`:125`), `\\` — Open Root Folder (`:124`), `Alt+F4` — Exit (`:78`).
- Статус-бар: строка выделения `"{0} object(s) selected"` (`IDS_N_SELECTED_ITEMS`, `resource.rc:192`), статусы операций (`IDS_COPYING` "Copying...", `IDS_RENAMING`, `IDS_DELETING`, `IDS_SPLITTING`, `IDS_COMBINING`, `IDS_CHECKSUM_CALCULATING` "Checksum calculating..." — `resourceGui.rc:11`).

### 1.2 Тулбары

Кнопки описаны таблицами `g_StandardButtons` и `g_ArchiveButtons` (`App.cpp:173-197`); тексты кнопок — из строк (`resource.rc:235-242`, `resourceGui.rc`). Режимы: Large Buttons / Show Buttons Text (`App.cpp:192-197`, пункты меню `View → Toolbars`). Битмапы: `Add.bmp`, `Extract.bmp`, `Test.bmp`, `Copy.bmp`, `Move.bmp`, `Delete.bmp`, `Info.bmp` (+ `*2.bmp` — второй набор/pressed) (`resource.rc:165-178`).

| Тулбар | Кнопка | Command ID | Битмап | Строка |
|---|---|---|---|---|
| Archive (`g_ArchiveButtons`) | Add | `kMenuCmdID_Toolbar_Add`=1070 (`App.h:22-30`) | `IDB_ADD`/`IDB_ADD2` | `IDS_ADD` "Add" |
| Archive | Extract | `kMenuCmdID_Toolbar_Extract`=1071 | `IDB_EXTRACT`/`IDB_EXTRACT2` | `IDS_EXTRACT` "Extract" |
| Archive | Test | `kMenuCmdID_Toolbar_Test`=1072 | `IDB_TEST`/`IDB_TEST2` | `IDS_TEST` "Test" |
| Standard (`g_StandardButtons`) | Copy | `IDM_COPY_TO`=546 | `IDB_COPY`/`IDB_COPY2` | `IDS_BUTTON_COPY` "Copy" |
| Standard | Move | `IDM_MOVE_TO`=547 | `IDB_MOVE`/`IDB_MOVE2` | `IDS_BUTTON_MOVE` "Move" |
| Standard | Delete | `IDM_DELETE`=548 | `IDB_DELETE`/`IDB_DELETE2` | `IDS_BUTTON_DELETE` "Delete" |
| Standard | Info | `IDM_PROPERTIES`=551 | `IDB_INFO`/`IDB_INFO2` | `IDS_BUTTON_INFO` "Info" |

Пункты `View → Toolbars`: Archive Toolbar (`IDM_VIEW_ARCHIVE_TOOLBAR`=750), Standard Toolbar (`IDM_VIEW_STANDARD_TOOLBAR`=751), separator, Large Buttons (`752`), Show Buttons Text (`753`) (`resource.rc:116-123`). Начальные галочки ставятся по `g_App.ShowArchiveToolbar/ShowStandardToolbar/LargeButtons/ShowButtonsLables` (`MyLoadMenu.cpp:435-438`).

---

## 2. Меню

Ресурс меню: `IDM_MENU MENUEX` (`resource.rc:33-161`). ID пунктов — `resource.h:23-119` (`IDM_*`), ID меню-баров `IDM_FILE=500 … IDM_HELP=505` (`resource.h:35-40`).

### 2.0. Механика (обязательна для фиделити)

1. При открытии любого пункта меню-бара вызывается `OnMenuActivating` (`MyLoadMenu.cpp:383-…`): File перестраивается целиком (§2.1), View получает галочки (§2.3), Favorites перестраивается (§2.4).
2. **Меню File — динамическое.** Шаблон `g_FileMenu` копируется из ресурса при старте (`MyLoadMenu.cpp:257`, `370-377`). При активации: `menu.RemoveAllItems(); CreateFileMenu(hMenu)` (`MyLoadMenu.cpp:387-389`) → `CPanel::CreateFileMenu` (`PanelMenu.cpp:787-793`, `921-968`):
   - в начало добавляются глаголы shell-контекстного меню 7-Zip (`CreateSevenZipMenu`, `PanelMenu.cpp:792-…`) и, если `g_App.ShowSystemMenu`, системного shell-меню (`CreateSystemMenu`, `PanelMenu.cpp:688`); **по скоупу — присутствуют как нефункциональные/серые**;
   - далее `CFileMenu::Load` (`MyLoadMenu.cpp:583-715`) вставляет пункты шаблона с правилами §2.7.
3. `ExecuteFileCommand` (`MyLoadMenu.cpp:741-800`) + `OnMenuCommand` (`MyLoadMenu.cpp:812-960`) — маршрутизация (§3).
4. `Esc`/стрелки/`Alt`+mnemonic — стандартное поведение Win32-меню, воспроизводится в кастомном `menu_bar`.

### 2.1. File — образцовый формат

POPUP `&File` (`IDM_FILE`) `resource.rc:35-79`. Перед шаблонными пунктами динамически вставляется блок shell-глаголов (см. 2.0.2; строки: `Explorer/resource2.rc:5-15` — "Open archive", "Extract files...", "Add to archive...", "Test archive", "Extract Here", "Extract to {0}", "Add to {0}", "Compress and email...", "Compress to {0} and email"; hash-глаголы — `Explorer/ContextMenu.cpp:295-309`).

| # | Текст (как в .rc) | Акцел. | ID | Ссылка | Состояние / правило (источник) | Действие |
|---|---|---|---|---|---|---|
| 1 | `&Open` | Enter | `IDM_OPEN` 540 | `resource.rc:37` | всегда; серый в hash-папке (`MyLoadMenu.cpp:654`) | `g_App.OpenItem()` |
| 2 | `Open &Inside` | Ctrl+PgDn | `IDM_OPEN_INSIDE` 541 | `:38` | то же | `OpenItemInside(NULL)` |
| 3 | `Open Inside *` | — | `IDM_OPEN_INSIDE_ONE` 590 | `:39` | виден всегда (проверка «super mode» закомментирована, `MyLoadMenu.cpp:617-623`) | `OpenItemInside(L"*")` |
| 4 | `Open Inside #` | — | `IDM_OPEN_INSIDE_PARSER` 591 | `:40` | то же | `OpenItemInside(L"#")` |
| 5 | `Open O&utside` | Shift+Enter | `IDM_OPEN_OUTSIDE` 542 | `:41` | серый в hash-папке | `OpenItemOutside()` |
| 6 | `&View` | F3 | `IDM_FILE_VIEW` 543 | `:42` | серый в hash-папке | `EditItem(false)` |
| 7 | `&Edit` | F4 | `IDM_FILE_EDIT` 544 | `:43` | серый в hash-папке | `EditItem(true)` |
| — | separator | | | `:44` | на маленьком экране скрывается вместе с серыми (`MyLoadMenu.cpp:681-682`) | |
| 8 | `Rena&me` | F2 | `IDM_RENAME` 545 | `:45` | серый в read-only папке (`MyLoadMenu.cpp:640-646`) | `Rename()` |
| 9 | `&Copy To...` | F5 | `IDM_COPY_TO` 546 | `:46` | серый в hash-папке | `CopyTo()` |
| 10 | `&Move To...` | F6 | `IDM_MOVE_TO` 547 | `:47` | серый в read-only и hash | `MoveTo()` |
| 11 | `&Delete` | Del | `IDM_DELETE` 548 | `:48` | серый в read-only | `Delete(!Shift)` (`MyLoadMenu.cpp:761`) |
| — | separator | | | `:49` | | |
| 12 | `&Split file...` | — | `IDM_SPLIT` 549 | `:50` | активен только если выбран ровно 1 файл ФС (`MyLoadMenu.cpp:633-634`) | `Split()` |
| 13 | `Com&bine files...` | — | `IDM_COMBINE` 550 | `:51` | то же правило | `Combine()` |
| — | separator | | | `:52` | | |
| 14 | `P&roperties` | Alt+Enter | `IDM_PROPERTIES` 551 | `:53` | всегда | `Properties()` (§7.9) |
| 15 | `Comme&nt...` | Ctrl+Z | `IDM_COMMENT` 552 | `:54` | серый в read-only и hash | `Comment()` |
| — | *(закомментировано)* `Calculate checksum` `IDM_CRC` 553 | | | `:55` | не показывается | — |
| 16 | POPUP **`CRC`** | — | popup id=0 | `:56-69` | подменю (см. ниже) | |
| 17 | `Di&ff` | — | `IDM_DIFF` 554 | `:70` | **скрыт**, если не задан Diff-путь (реестр) (`MyLoadMenu.cpp:606-607`) | `DiffFiles()` |
| — | separator | | | `:71` | | |
| 18 | `Create Folder` | F7 | `IDM_CREATE_FOLDER` 555 | `:72` | серый в read-only и hash | `CreateFolder()` |
| 19 | `Create File` | Ctrl+N | `IDM_CREATE_FILE` 556 | `:73` | серый в read-only и hash | `CreateFile()` |
| — | separator | | | `:74` | | |
| 20 | `&Link...` | — | `IDM_LINK` 558 | `:75` | активен только при выбранном 1 элементе (`MyLoadMenu.cpp:675-676`); серый в hash | `Link()` |
| 21 | `&Alternate streams` | — | `IDM_ALT_STREAMS` 559 | `:76` | серой, если alt-streams не поддерживаются (`MyLoadMenu.cpp:678-679`) | `OpenAltStreams()` |
| — | separator | | | `:77` | | |
| 22 | `E&xit` | Alt+F4 | `IDCLOSE` | `:78` | скрыт в контекстном меню (`!programMenu`, `MyLoadMenu.cpp:603-604`) | `WM_CLOSE` (`MyLoadMenu.cpp:817-821`) |

**Подменю CRC** (`resource.rc:56-69`, заголовок ресурса «CRC», `IDM_CRC=553` не используется):

| Текст | ID | Ссылка | Действие |
|---|---|---|---|
| `CRC-32` | `IDM_CRC32` 102 | `:58` | `CalculateCrc("CRC32")` (`MyLoadMenu.cpp:764`) |
| `CRC-64` | `IDM_CRC64` 103 | `:59` | `CalculateCrc("CRC64")` |
| `XXH64` | `IDM_XXH64` 120 | `:60` | `CalculateCrc("XXH64")` |
| `MD5` | `IDM_MD5` 122 | `:61` | `CalculateCrc("MD5")` |
| `SHA-1` | `IDM_SHA1` 104 | `:62` | `CalculateCrc("SHA1")` |
| `SHA-256` | `IDM_SHA256` 105 | `:63` | `CalculateCrc("SHA256")` |
| `SHA-384` | `IDM_SHA384` 106 | `:64` | `CalculateCrc("SHA384")` |
| `SHA-512` | `IDM_SHA512` 107 | `:65` | `CalculateCrc("SHA512")` |
| `SHA3-256` | `IDM_SHA3_256` 108 | `:66` | `CalculateCrc("SHA3-256")` |
| `BLAKE2sp` | `IDM_BLAKE2SP` 121 | `:67` | `CalculateCrc("BLAKE2sp")` |
| `*` | `IDM_HASH_ALL` 101 | `:68` | `CalculateCrc("*")` |

**Динамические пункты File (не из .rc):** при заданном Diff-пути + один выбранный файл ФС в конец добавляются `Ver Edit (&1)` / `Ver Commit` / `Ver Revert` / `Ver Diff (&0)` (`IDM_VER_EDIT` 580 … `IDM_VER_DIFF` 583, `resource.h:63-66`; строки-заглушки `MyLoadMenu.cpp:573-580`, логика `698-727`). По скоупу — воспроизводим как присутствующие/серые только при включённом super-mode (Diff-путь), иначе отсутствуют (как в оригинале).

### 2.2. Edit

POPUP `&Edit` (`IDM_EDIT` 501) `resource.rc:80-94`. Пункты Cut/Copy/Paste закомментированы (`:82-85`) — в меню их нет.

| Текст | Акцел. | ID | Ссылка | Действие |
|---|---|---|---|---|
| `Select &All` | Shift+[Grey +] | `IDM_SELECT_ALL` 600 | `:86` | `SelectAll(true)` |
| `Deselect All` | Shift+[Grey -] | `IDM_DESELECT_ALL` 601 | `:87` | `SelectAll(false)` |
| `&Invert Selection` | Grey * | `IDM_INVERT_SELECTION` 602 | `:88` | `InvertSelection()` |
| `Select...` | Grey + | `IDM_SELECT` 603 | `:89` | `SelectSpec(true)` — диалог маски (`IDS_SELECT`/`IDS_SELECT_MASK` "Mask:", `resource.rc:213-215`) |
| `Deselect...` | Grey - | `IDM_DESELECT` 604 | `:90` | `SelectSpec(false)` |
| `MENUITEM "", 0, MENUBARBREAK` | — | — | `:91` | вертикальный разделитель колонок (MENUBARBREAK) |
| `Select by Type` | Alt+[Grey+] | `IDM_SELECT_BY_TYPE` 605 | `:92` | `SelectByType(true)` |
| `Deselect by Type` | Alt+[Grey -] | `IDM_DESELECT_BY_TYPE` 606 | `:93` | `SelectByType(false)` |

Все действия после вызова обновляют статус-бар (`MyLoadMenu.cpp:830-851`).

### 2.3. View

POPUP `&View` (`IDM_VIEW` 502) `resource.rc:95-133`.

| Текст | Акцел. | ID | Ссылка | Галочка / действие |
|---|---|---|---|---|
| `Lar&ge Icons` | Ctrl+1 | `IDM_VIEW_LARGE_ICONS` 700 | `:97` | radio-группа режимов (`MyLoadMenu.cpp:417-419`) |
| `S&mall Icons` | Ctrl+2 | `IDM_VIEW_SMALL_ICONS` 701 | `:98` | |
| `&List` | Ctrl+3 | `IDM_VIEW_LIST` 702 | `:99` | |
| `&Details` | Ctrl+4 | `IDM_VIEW_DETAILS` 703 | `:100` | **CHECKED в ресурсе** (`MY_MFS_CHECKED`, `:100`, `resource.rc:20/29`) |
| separator | | | `:101` | |
| `Name` | Ctrl+F3 | `IDM_VIEW_ARANGE_BY_NAME` 710 | `:102` | radio сортировки (`MyLoadMenu.cpp:421-424`, `GetSortControlID` `:71-83`: Name→kpidName, Type→kpidExtension, Date→kpidMTime, Size→kpidSize, Unsorted→kpidNoProperty) |
| `Type` | Ctrl+F4 | `IDM_VIEW_ARANGE_BY_TYPE` 711 | `:103` | |
| `Date` | Ctrl+F5 | `IDM_VIEW_ARANGE_BY_DATE` 712 | `:104` | |
| `Size` | Ctrl+F6 | `IDM_VIEW_ARANGE_BY_SIZE` 713 | `:105` | |
| `Unsorted` | Ctrl+F7 | `IDM_VIEW_ARANGE_NO_SORT` 730 | `:106` | |
| separator | | | `:107` | |
| `Flat View` | — | `IDM_VIEW_FLAT_VIEW` 731 | `:108` | check `g_App.GetFlatMode()` (`MyLoadMenu.cpp:431`) |
| `&2 Panels` | F9 | `IDM_VIEW_TWO_PANELS` 732 | `:109` | check `NumPanels==2` (`:430`) |
| **POPUP «2017»** | — | `IDM_VIEW_TIME_POPUP` 760 | `:111-114` | **заголовок заменяется динамически** текущей датой (формат `kTimestampPrintLevel_DAY`, `MyLoadMenu.cpp:443-462`); распознаётся по префиксу «20» (`Is_MenuItem_TimePopup`, `:120-124`). Внутри — пункты-примеры времени в 5 уровнях DAY/MIN/SEC/NTFS/NS (ID `IDM_VIEW_TIME`=761 + i, `:464-493`), radio-check текущего уровня, плюс `UTC` (`IDM_VIEW_TIME_UTC` 799, check `g_Timestamp_Show_UTC`, `:503-504`) |
| **POPUP `Toolbars`** | — | `IDM_VIEW_TOOLBARS` 733 | `:116-123` | см. §1.2 |
| `Open Root Folder` | \\ | `IDM_OPEN_ROOT_FOLDER` 734 | `:124` | `OpenRootFolder()` |
| `Up One Level` | Backspace | `IDM_OPEN_PARENT_FOLDER` 735 | `:125` | `OpenParentFolder()` |
| `Folders History...` | Alt+F12 | `IDM_FOLDERS_HISTORY` 736 | `:126` | `FoldersHistory()` (§7.11) |
| `&Refresh` | Ctrl+R | `IDM_VIEW_REFRESH` 737 | `:127` | `RefreshView()` |
| `Auto Refresh` | — | `IDM_VIEW_AUTO_REFRESH` 738 | `:128` | check `g_App.Get_AutoRefresh_Mode()` (`:439`) |

Закомментировано (`:130-131`): `Show NTFS streams`, `Show deleted files` — в меню не показываются.

### 2.4. Favorites (динамическое)

POPUP `F&avorites` (`IDM_FAVORITES` 503) `resource.rc:134-141`. Ресурс содержит только POPUP `&Add folder to Favorites as` (`IDM_ADD_TO_FAVORITES` 800) с разделителем внутри (`:136-139`) и разделитель после (`:140`). При активации (`MyLoadMenu.cpp:508-555`):
- подменю `&Add folder to Favorites as` очищается и заполняется 10 пунктами `Bookmark N\tAlt+Shift+N` (N=0..9, ID `810..819` = `k_MenuID_SetBookmark+i`, строка `IDS_BOOKMARK` "Bookmark" + `resource.rc:188`);
- пункты начиная с 2-го удаляются (`menu.RemoveAllItemsFrom(2)`) и добавляются 10 пунктов быстрых папок: `путь\tAlt+0..9` (ID `830..839` = `k_MenuID_OpenBookmark+i`), пустая → `-`, длинный путь усечён до 100 символов с ` ... ` посередине (`:523-541`).

### 2.5. Tools

POPUP `&Tools` (`IDM_TOOLS` 504) `resource.rc:142-153`.

| Текст | Акцел. | ID | Ссылка | Действие |
|---|---|---|---|---|
| `&Options...` | — | `IDM_OPTIONS` 900 | `:144` | `OptionsDialog` (`MyLoadMenu.cpp:915`) — §7.6 |
| separator | | | `:145` | |
| `&Benchmark` | — | `IDM_BENCHMARK` 901 | `:146` | `MyBenchmark(false)` (`:917`) — §7.13 |
| `Benchmark 2` | — | `IDM_BENCHMARK2` 902 | `:148` | только `UNDER_CE`; на десктопе отсутствует; скрытый режим total (`MyBenchmark(true)`, `:918`) |
| separator | | | `:150` | |
| `Delete Temporary Files...` | — | `IDM_TEMP_DIR` 910 | `:151` | `MyBrowseForTempFolder` → диалог «7-Zip: Browse Temp Files» (`BrowseDialog2`) (`:931-938`) |

### 2.6. Help

POPUP `&Help` (`IDM_HELP` 505) `resource.rc:154-160` (структура с `#ifdef`: на десктопе — Contents, separator, About).

| Текст | Акцел. | ID | Ссылка | Действие |
|---|---|---|---|---|
| `&Contents...` | F1 | `IDM_HELP_CONTENTS` 960 | `:156` | `ShowHelpWindow("FM/index.htm")` (`MyLoadMenu.cpp:921-923`) — по скоупу: Help-кнопки диалогов и этот пункт открывают локальную справку; если справки нет — пункт серый/заглушка (решение в M4) |
| separator | | | `:158` | |
| `&About 7-Zip...` | — | `IDM_ABOUT` 961 | `:159` | `CAboutDialog` (`:924-928`) — §7.12 |

### 2.7. Сводная таблица enable/disable меню File

Источник: `CFileMenu::Load` (`MyLoadMenu.cpp:583-715`) + `CFileMenu` (`MyLoadMenu.h:13-34`).

| Условие | Что происходит | Ссылка |
|---|---|---|
| `!programMenu` (контекстное меню) | `Exit` (IDCLOSE) скрыт | `:603-604` |
| Diff-путь не задан | `Diff` скрыт; `Benchmark 2` скрыт | `:606-607`, `:615-618` |
| не (ФС && ровно 1 && файл) | `Split file...`, `Combine files...` — серые | `:633-634` |
| read-only папка | `Rename`, `Move To...`, `Delete`, `Comment...`, `Create Folder`, `Create File` — серые | `:636-647` |
| hash-папка (режим checksum) | `Open*` (все 4), `Open Outside`, `View`, `Edit`, `Copy To...`, `Move To...`, `Comment...`, `Create Folder`, `Create File`, `Link...`, `Diff` — серые | `:650-670` |
| выбрано ≠ 1 элемента | `Link...` — серый | `:675-676` |
| alt-streams не поддерживаются | `Alternate streams` — серой | `:678-679` |
| маленький экран (`IsDialogSizeOK(40,200)`) | серые пункты и разделители **скрываются полностью** | `:681-682`, `:592` |

**Расхождение с ТЗ** (см. §9.6): ТЗ требует «нет выделения → Rename, Copy To…, Delete серые». В исходниках такого правила для File-меню нет — команды при пустом выделении вызываются и сообщают об ошибке (`IDS_SELECT_ONE_FILE` "You must select one file", `resource.rc:202`; напр., `PanelSplitFile.cpp:255-264`).

---

## 3. Маршрутизация команд (полная)

`ExecuteFileCommand` (`MyLoadMenu.cpp:741-800`) и `OnMenuCommand` (`:812-960`):

| ID | Действие | ID | Действие |
|---|---|---|---|
| `IDM_OPEN` | `OpenItem()` | `IDM_VIEW_LARGE/SMALL/LIST/DETAILS` | `SetListViewMode(id-700)` |
| `IDM_OPEN_INSIDE` | `OpenItemInside(NULL)` | `IDM_VIEW_ARANGE_BY_NAME/TYPE/DATE/SIZE/NO_SORT` | `SortItemsWithPropID(kpidName/kpidExtension/kpidMTime/kpidSize/kpidNoProperty)` |
| `IDM_OPEN_INSIDE_ONE/PARSER` | `OpenItemInside("*"/"#")` | `IDM_OPEN_ROOT_FOLDER` | `OpenRootFolder()` |
| `IDM_OPEN_OUTSIDE` | `OpenItemOutside()` | `IDM_OPEN_PARENT_FOLDER` | `OpenParentFolder()` |
| `IDM_FILE_VIEW/EDIT` | `EditItem(false/true)` | `IDM_FOLDERS_HISTORY` | `FoldersHistory()` |
| `IDM_RENAME` | `Rename()` | `IDM_VIEW_FLAT_VIEW` | `ChangeFlatMode()` |
| `IDM_COPY_TO` / `IDM_MOVE_TO` | `CopyTo()` / `MoveTo()` | `IDM_VIEW_REFRESH` | `RefreshView()` |
| `IDM_DELETE` | `Delete(!Shift)` | `IDM_VIEW_AUTO_REFRESH` | `Change_AutoRefresh_Mode()` |
| `IDM_CRC32…IDM_HASH_ALL` | `CalculateCrc("CRC32"…"*")` (`:763-774`) | `IDM_VIEW_TWO_PANELS` | `SwitchOnOffOnePanel()` |
| `IDM_DIFF` | `DiffFiles()` | `IDM_VIEW_STANDARD/ARCHIVE_TOOLBAR` | `SwitchStandardToolbar()/SwitchArchiveToolbar()` |
| `IDM_VER_EDIT/COMMIT/REVERT/DIFF` | `VerCtrl(id)` | `IDM_VIEW_TOOLBARS_SHOW_BUTTONS_TEXT / LARGE_BUTTONS` | `SwitchButtonsLables()/SwitchLargeButtons()` |
| `IDM_SPLIT` / `IDM_COMBINE` | `Split()` / `Combine()` | `IDM_VIEW_TIME_UTC` | toggle `g_Timestamp_Show_UTC`, redraw |
| `IDM_PROPERTIES` | `Properties()` | `IDM_OPTIONS` | `OptionsDialog` |
| `IDM_COMMENT` | `Comment()` | `IDM_BENCHMARK` / `IDM_BENCHMARK2` | `Benchmark(false/true)` |
| `IDM_CREATE_FOLDER/FILE` | `CreateFolder()/CreateFile()` | `IDM_HELP_CONTENTS` | `ShowHelpWindow` |
| `IDM_LINK` / `IDM_ALT_STREAMS` | `Link()` / `OpenAltStreams()` | `IDM_ABOUT` | `CAboutDialog` |
| `IDCLOSE` | `WM_CLOSE` | `IDM_TEMP_DIR` | `MyBrowseForTempFolder` |
| `830..839` | `OpenBookmark(i)` | `810..819` | `SetBookmark(i)` |
| `761..761+n` | `SetTimestampLevel(...)` | | |

---

## 4. Список файлов (колонки, сортировка, контекст меню колонок)

**Свойства папки ФС** (`FSFolder.cpp:94-115`, `kProps[]`): `kpidName`, `kpidSize`, `kpidMTime`, `kpidCTime`, `kpidATime`, `kpidChangeTime`*, `kpidAttrib`, `kpidPackSize`, `kpidINode`*, `kpidLinks`*, `kpidComment`, `kpidNumSubDirs`, `kpidNumSubFiles`, `kpidPrefix` (* — под `FS_SHOW_LINKS_INFO`, определён всегда, `FSFolder.h:20`). Плюс raw-свойства `kpidNtReparse` (`FSFolder.cpp:647`).

**Видимость по умолчанию** (`GetColumnVisible`, `PanelItems.cpp:25-41`): для папки ФС скрыты `kpidATime`, `kpidChangeTime`, `kpidAttrib`, `kpidPackSize`, `kpidINode`, `kpidLinks`, `kpidNtReparse`; остальные свойства папки видимы. **Ширина** (`GetColumnWidth`, `:44-49`): `kpidName` = 160, остальные = 100. Выравнивание (`GetColumnAlign`, `:52-83`): числа/bool — вправо; даты/строки — влево. `kpidIsDir` колонкой не показывается (`:152-153`). Порядок: Name первый, затем порядок из сохранённого ListViewInfo либо порядок свойств (`InitColumns`, `:96-236`).

**Имена колонок** (`PropertyName.rc:7-…`, ID в `PropertyNameRes.h`): `Name`, `Size`, `Packed Size`, `Attributes`, `Created`, `Accessed`, `Modified`, `Solid`, `Commented`, `Encrypted`, `Split Before`, `Split After`, `Dictionary`, `CRC`, `Type`, `Anti`, `Method`, `Host OS`, `File System`, `User`, `Group`, `Block`, `Comment`, `Position`, `Path Prefix`, `Folders`, `Files`, `Version`, `Volume`, `Multivolume`, `Offset`, `Links`, `Blocks`, `Volumes`, … (полный список — в файле). Колонки архива (`Packed`, `CRC`, `Method`, `Block`, `Encrypted`, …) существуют в модели (§5/архивный контекст), для папки пустые.

**Сортировка:** дефолт `kpidName` для ФС/alt-streams/архива (`PanelItems.cpp:262-266`); меню сортировки §2.3.

**Контекстное меню заголовков колонок** (`ShowColumnsContextMenu`, `PanelItems.cpp:1397-1440`): список всех свойств с check видимости, первый столбец (Name) всегда `MF_GRAYED` (`:1411`) — воспроизвести в M2.

**Строки статуса/прогресса списка:** `"{0} object(s) selected"` (`resource.rc:192`), `IDS_FILE_SIZE` "{0} bytes" (`OverwriteDialog.rc:73-76`).

---

## 5. «Add to Archive» (CompressDialog) — главный диалог

**Ресурсы:** `GUI/CompressDialog.rc:58-155` (десктоп `IDD_COMPRESS` 4000 — `CompressDialogRes.h:1`), `:162-213` (UNDER_CE), STRINGTABLE `:217-248`, логика `GUI/CompressDialog.cpp` (~3600 строк), вызов `UpdateGUI.cpp:385-…`. Диалог модальный, размер по `xc=400`,`yc=320` (`CompressDialog.rc:4-5`) → 416×336 dlu.

### 5.1. Контролы (десктоп)

Макросы секции: `gSize=192`,`gSpace=24`,`g1xs=88`,`g0xs=104`,`g1x=112`,`g3xs=52`,`g2xs=140`,`g3x=148`,`g4x=224`,`g4x2=232`,`g4xs=184`,`g4xs2=168`,`yOpt=80`,`GROUP_Y_SIZE=64`,`GROUP_Y_SIZE_ENCRYPT=128`,`yPsw=152`,`xArcFolderOffs=40` (`CompressDialog.rc:7-53`). Кнопки: **OK** (`IDOK`) на `bx3`, **Cancel** на `bx2`, **Help** (`IDHELP`) на `bx1` (`:152-154`) — порядок слева направо: OK, Cancel, Help.

| Контрол | Текст/тип | ID | Координаты (x,y,w,h) | Ссылка |
|---|---|---|---|---|
| LTEXT | `""` (папка архива, путь) | `IDT_COMPRESS_ARCHIVE_FOLDER` 130 | 48,8,360,8 | `:61` |
| LTEXT | `&Archive:` | `IDT_COMPRESS_ARCHIVE` 4001 | 8,12,40,8 | `:62` |
| COMBOBOX (edit) | имя архива | `IDC_COMPRESS_ARCHIVE` 100 | 48,18,308,126 | `:63` |
| PUSHBUTTON | `...` | `IDB_COMPRESS_SET_ARCHIVE` 101 | 388,16,20,16 | `:64` |
| LTEXT | `Archive &format:` | `IDT_COMPRESS_FORMAT` 4003 | 8,41,104,8 | `:66` |
| COMBOBOX (sorted!) | формат | `IDC_COMPRESS_FORMAT` 104 | 112,39,88,80 | `:67` (`CBS_SORT`) |
| LTEXT | `Compression &level:` | `IDT_COMPRESS_LEVEL` 4004 | 8,62,104,8 | `:69` |
| COMBOBOX | уровень | `IDC_COMPRESS_LEVEL` 102 | 112,60,88,80 | `:70` |
| LTEXT | `Compression &method:` | `IDT_COMPRESS_METHOD` 4005 | 8,83,104,8 | `:72` |
| COMBOBOX | метод | `IDC_COMPRESS_METHOD` 106 | 112,81,88,80 | `:73` |
| LTEXT | `&Dictionary size:` | `IDT_COMPRESS_DICTIONARY` 4006 | 8,104,104,8 | `:75` |
| COMBOBOX | словарь | `IDC_COMPRESS_DICTIONARY` 107 | 112,102,88,167 | `:76` |
| LTEXT | `&Word size:` | `IDT_COMPRESS_ORDER` 4007 | 8,125,104,8 | `:79` |
| COMBOBOX | word size | `IDC_COMPRESS_ORDER` 108 | 112,123,88,140 | `:80` |
| LTEXT | `&Solid Block size:` | `IDT_COMPRESS_SOLID` 4008 | 8,146,104,8 | `:82` |
| COMBOBOX | solid | `IDC_COMPRESS_SOLID` 109 | 112,144,88,140 | `:83` |
| LTEXT | `Number of CPU &threads:` | `IDT_COMPRESS_THREADS` 4009 | 8,167,104,8 | `:85` |
| COMBOBOX | потоки | `IDC_COMPRESS_THREADS` 110 | 112,165,48,140 | `:86` |
| RTEXT | `""` (кол-во HW потоков) | `IDT_COMPRESS_HARDWARE_THREADS` 112 | 160,167,40,16 | `:87` |
| LTEXT | `Memory usage for Compressing:` | `IDT_COMPRESS_MEMORY` 4017 | 8,184,140,8 | `:90` |
| COMBOBOX | лимит памяти | `IDC_COMPRESS_MEM_USE` 117 | 148,188,52,140 | `:91` |
| LTEXT | `""` (расчёт: требуемо / лимит / RAM) | `IDT_COMPRESS_MEMORY_VALUE` 113 | 8,194,140 | `:92` |
| LTEXT | `Memory usage for Decompressing:` | `IDT_COMPRESS_MEMORY_DE` 4018 | 8,208,140,8 | `:94` |
| RTEXT | `""` | `IDT_COMPRESS_MEMORY_DE_VALUE` 114 | 148,208,52 | `:95` |
| LTEXT | `Split to &volumes, bytes:` | `IDT_SPLIT_TO_VOLUMES` 7302 | 8,225,192,8 | `:98` |
| COMBOBOX (edit) | тома | `IDC_COMPRESS_VOLUME` 105 | 8,237,192,73 | `:99` |
| LTEXT | `Parameters:` | `IDT_COMPRESS_PARAMETERS` 4010 | 8,256,192,8 | `:101` |
| EDITTEXT | доп. параметры | `IDE_COMPRESS_PARAMETERS` 111 | 8,268,192,14 | `:102` |
| PUSHBUTTON | `Options` (к диалогу CompressOptions) | `IDB_COMPRESS_OPTIONS` 2100 | 8,292,64,16 | `:104` |
| LTEXT | `""` (сводка опций) | `IDT_COMPRESS_OPTIONS` 141 | 80,294,… | `:105` |
| LTEXT | `&Update mode:` | `IDT_COMPRESS_UPDATE_MODE` 4002 | 224,41,80,8 | `:108` |
| COMBOBOX | режим обновления | `IDC_COMPRESS_UPDATE_MODE` 103 | 308,39,100,80 | `:109` |
| LTEXT | `Path mode:` | `IDT_COMPRESS_PATH_MODE` 3410 | 224,61,80,8 | `:111` |
| COMBOBOX | режим путей | `IDC_COMPRESS_PATH_MODE` 116 | 308,59,100,80 | `:112` |
| GROUPBOX | `Options` | `IDG_COMPRESS_OPTIONS` 4011 | 224,80,184,64 | `:115` |
| CHECKBOX | `Create SF&X archive` | `IDX_COMPRESS_SFX` 4012 | 232,94,168,10 | `:117-118` |
| CHECKBOX | `Compress shared files` | `IDX_COMPRESS_SHARED` 4013 | 232,110,168,10 | `:119-120` |
| CHECKBOX | `Delete files after compression` | `IDX_COMPRESS_DEL` 4019 | 232,126,168,10 | `:121-122` |
| GROUPBOX | `Encryption` | `IDG_COMPRESS_ENCRYPTION` 4014 | 224,152,184,128 | `:125` |
| LTEXT | `Enter &password:` | `IDT_PASSWORD_ENTER` 3801 | 232,166,168,8 | `:127` |
| EDITTEXT (pwd) | пароль 1 | `IDE_COMPRESS_PASSWORD1` 120 | 232,178,168,14 | `:128` |
| LTEXT | `Reenter password:` | `IDT_PASSWORD_REENTER` 3802 | 232,198,168,8 | `:129` |
| EDITTEXT (pwd) | пароль 2 | `IDE_COMPRESS_PASSWORD2` 121 | 232,210,168,14 | `:130` |
| CHECKBOX | `Show Password` | `IDX_PASSWORD_SHOW` 3803 | 232,231,168,10 | `:132-133` |
| LTEXT | `&Encryption method:` | `IDT_COMPRESS_ENCRYPTION_METHOD` 4015 | 232,247,100,8 | `:135` |
| COMBOBOX | метод шифрования | `IDC_COMPRESS_ENCRYPTION_METHOD` 122 | 332,245,68,198 | `:136` |
| CHECKBOX | `Encrypt file &names` | `IDX_COMPRESS_ENCRYPT_FILE_NAMES` 4016 | 232,263,168,10 | `:138-139` |

### 5.2. Матрица форматов (`CompressDialog.cpp`)

**Уровни** `g_Levels` (`:110-122`): 10 уровней 0..9; именованные: 0 `IDS_METHOD_STORE` "Store" (4050), 1 `FASTEST` "Fastest" (4051), 3 `FAST` "Fast" (4052), 5 `NORMAL` "Normal" (4053), 7 `MAXIMUM` "Maximum" (4054), 9 `ULTRA` "Ultra" (4055) (`CompressDialog.rc:231-237`); уровни 2,4,6,8 безымянные (показываются числом `-mx=` / как в оригинале — см. `SetNearestSelectComboBox`/отображение уровня, `CompressDialog.cpp:1560-1570`).

**Методы** `EMethodID` (`:124-141`) + имена `kMethodsNames` (`:143-160`): `Copy`, `LZMA`, `LZMA2`, `PPMd`, `BZip2`, `Deflate`, `Deflate64`, `PPMd` (для zip — `kPPMdZip`), `SHA256`, `SHA1`, `CRC32`, `CRC64`, `GNU`, `POSIX`.

| Формат (`g_Formats`, `:271-357`) | Имя в реестре кодеков (комбо) | LevelsMask (бит i = уровень i) | Методы (порядок комбо) | Флаги |
|---|---|---|---|---|
| `""` (fallback для внешних) | — | 0..9 все | нет | MultiThread, MemUse |
| `7z` (`:278-288`) | `7z` (`7z/7zRegister.cpp:15`) | 0..9 все (`(1<<10)-1`) | **LZMA2, LZMA, PPMd, BZip2, Deflate, Deflate64, Copy** (`g_7zMethods`, `:162-172`) | Filter, Solid, MultiThread, Encrypt, EncryptFileNames, MemUse, SFX |
| `Zip` (`:289-296`) | `zip` (`Zip/ZipRegister.cpp:20`) | 0,1,3,5,7,9 | **Deflate, Deflate64, BZip2, LZMA, PPMd** (`g_ZipMethods`, `:182-190`; Copy НЕТ) | MultiThread, Encrypt, MemUse |
| `GZip` (`:297-302`) | `gzip` (`GzHandler.cpp:1191`) | 1,5,7,9 | **Deflate** (`:192-195`) | MemUse |
| `BZip2` (`:303-308`) | `bzip2` (`Bz2Handler.cpp:475`) | 1,3,5,7,9 | **BZip2** (`:197-200`) | MultiThread, MemUse |
| `xz` (`:309-317`) | `xz` (`XzHandler.cpp:1445-1451`) | 1..9 (без Store) | **LZMA2** (`:202-205`) | Solid, MultiThread, MemUse |
| `Tar` (`:328-334`) | `tar` (`Tar/TarRegister.cpp:15`) | только 0 (Store) | **GNU, POSIX** (`g_TarMethods`, `:222-225`) | нет |
| `wim` (`:335-341`) | `wim` (`Wim/WimRegister.cpp:13`) | только 0 | нет методов (`NumMethods=0`) | нет |
| `Hash` (`:342-348`) | `Hash` (обработчик checksum) | — | SHA256, SHA1 (`g_HashMethods`, `:228-233`) | нет; **в комбо Add to Archive не попадает** (исключён: `UpdateGUI.cpp:406-408` `Flags_HashHandler`) |

**Список форматов в комбо**: только `UpdateEnabled` форматы (`UpdateGUI.cpp:398-413`), т.е. `7z, bzip2, gzip, tar, wim, xz, zip` (отображаются как зарегистрировано: все строчными), сортировка `CBS_SORT` (`CompressDialog.rc:67`) → алфавит: `7z, bzip2, gzip, tar, wim, xz, zip`. Дефолт — первый (7z) либо последний использованный (`m_RegistryInfo.ArcType`, `CompressDialog.cpp:503-520`).

**SFX-методы** (`g_7zSfxMethods`, `:174-180`): Copy, LZMA, LZMA2, PPMd (`IsMethodSupportedBySfx`, `:359-365`) — при включённом `Create SFX archive` методы вне списка недоступны, расширение `.exe` (`kExeExt`, `:108`, `:892-897`).

**Update mode** (`k_UpdateMode_Vals/IDs`, `:373-393`): `Add and replace files` (4060), `Update and add files` (4061), `Freshen existing files` (4062), `Synchronize files` (4063) (`CompressDialog.rc:239-242`). **4 значения** (без «Delete files», см. §9.7).

**Path mode** (`k_PathMode_Vals/IDs`, `:395-405`): `Relative pathnames` (`IDS_PATH_MODE_RELAT`), `Full pathnames` (`IDS_EXTRACT_PATHS_FULL`), `Absolute pathnames` (`IDS_EXTRACT_PATHS_ABS`) — строки `Extract.rc:38-41`.

**Volume presets** (`AddVolumeItems`, `SplitUtils.cpp:58-71`, общий для Add to Archive и Split): `10M`, `100M`, `1000M`, `650M - CD`, `700M - CD`, `4092M - FAT`, `4480M - DVD`, `8128M - DVD DL`, `23040M - BD`. Разбор ввода `b/k/m/g` — `ParseVolumeSizes` (`SplitUtils.cpp:20-56`). Ошибка `IDS_INCORRECT_VOLUME_SIZE` "Incorrect volume size" (7307, `resourceGui.rc:31`), подтверждение `IDS_SPLIT_CONFIRM` "Specified volume size: {0} bytes.\nAre you sure you want to split archive into such volumes?" (`CompressDialog.rc:253`).

**Шифрование**: `Encryption method` — для 7z `AES-256`, для zip `ZipCrypto`/`AES-256` (список `IDC_COMPRESS_ENCRYPTION_METHOD` формируется в `CompressDialog.cpp` по формату — реализация в M3); `Encrypt file names` — только 7z (`EncryptFileNames` флаг). Пароли: валидация `IDS_PASSWORD_NOT_MATCH` "Passwords do not match" (3804), `IDS_PASSWORD_USE_ASCII` "Use only English letters, numbers and special characters (!, #, $, ...) for password." (3805), `IDS_PASSWORD_TOO_LONG` "Password is too long" (3806) (`CompressDialog.rc:218-220`).

**Память** (`IDT_COMPRESS_MEMORY_VALUE`/`_DE_VALUE`): расчёт по методу+словарю+потокам — `CompressDialog.cpp` (функции `GetMemUsage`-подобные, уточняются в M3 по коду `:2232-2600`); лимит `IDC_COMPRESS_MEM_USE` (auto / N GB); предупреждение `IDS_MEM_OPERATION_BLOCKED` "The operation was blocked by 7-Zip." (7810) и блокировка OK при превышении (M3).

**Options-кнопка** → диалог `IDD_COMPRESS_OPTIONS` 14001 (`CompressOptionsDialog.rc:21-…`, caption "Options"): группа `NTFS` (`IDG_COMPRESS_NTFS` 115) — `Store symbolic links` (4040), `Store hard links` (4041), `Store alternate data streams` (4042), `Store file security` (4043); группа `Time` (`IDG_COMPRESS_TIME` 4080) — `Timestamp precision:` (`IDT_COMPRESS_TIME_PREC` 4081 + `IDC_COMPRESS_TIME_PREC` 190: "sec"/"ns"), чекбоксы-двоеточия `IDX_COMPRESS_PREC_SET` 201, `IDX_COMPRESS_MTIME_SET` 202 + `Store modification time` (4082), `IDX_COMPRESS_CTIME_SET` 203 + `Store creation time` (4083), `IDX_COMPRESS_ATIME_SET` 204 + `Store last access time` (4084), `IDX_COMPRESS_ZTIME_SET` 205 + `Set archive time to latest file time` (4085), `Do not change source files last access time` (4086); кнопки OK/Cancel/Help.

**Валидация** (M3, по `CompressDialog.cpp`): пустой путь архива, несовпадение паролей, невалидный размер тома, невалидные числа → сообщение, OK заблокирован.

---

## 6. «Extract» (ExtractDialog)

**Ресурсы:** `GUI/ExtractDialog.rc:28-63` (`IDD_EXTRACT` 3400 — `ExtractDialogRes.h:1`; `xc=336`,`yc=168`), строки `GUI/Extract.rc:5-…`, логика `GUI/ExtractDialog.cpp`. Кнопки OK/Cancel/Help как в Add to Archive (`bx3/bx2/bx1`). Подмножество для `UNDER_CE` (`IDD_EXTRACT_2` 13400) не нужно.

| Контрол | Текст | ID | Координаты | Ссылка |
|---|---|---|---|---|
| LTEXT | `E&xtract to:` | `IDT_EXTRACT_EXTRACT_TO` 3401 | 8,8,336,8 | `:32` |
| COMBOBOX (edit) | путь назначения | `IDC_EXTRACT_PATH` 100 | 8,20,308,100 | `:33` |
| PUSHBUTTON | `...` | `IDB_EXTRACT_SET_PATH` 101 | 388,18,20,16 | `:34` |
| CHECKBOX (пустой) + EDITTEXT | фильтр имён («Extract selected files») | `IDX_EXTRACT_NAME_ENABLE` 131 / `IDE_EXTRACT_NAME` 130 | 8,42,12,10 / 22,40,146,14 | `:36-37` |
| LTEXT | `Path mode:` | `IDT_EXTRACT_PATH_MODE` 3410 | 8,60,160,8 | `:39` |
| COMBOBOX | режим путей | `IDC_EXTRACT_PATH_MODE` 102 | 8,72,160,140 | `:40` |
| CHECKBOX | `Eliminate duplication of root folder` | `IDX_EXTRACT_ELIM_DUP` 3430 | 8,92,160,10 | `:42-43` |
| LTEXT | `Overwrite mode:` | `IDT_EXTRACT_OVERWRITE_MODE` 3420 | 8,112,160,8 | `:45` |
| COMBOBOX | режим перезаписи | `IDC_EXTRACT_OVERWRITE_MODE` 103 | 8,124,160,140 | `:46` |
| GROUPBOX | `Password` | `IDG_PASSWORD` 3807 | 188,44,140,56 | `:49` |
| EDITTEXT (pwd) | пароль | `IDE_EXTRACT_PASSWORD` 120 | 196,58,124,14 | `:50` |
| CHECKBOX | `Show Password` | `IDX_PASSWORD_SHOW` 3803 | 196,80,124,10 | `:51` |
| CHECKBOX | `Restore file security` | `IDX_EXTRACT_NT_SECUR` 3431 | 188,112,140,10 | `:54-55` |
| CHECKBOX | ~~`Restore alternate data streams`~~ | `IDX_EXTRACT_ALT_STREAMS` 3432 | — | **закомментирован** `:52-53` (в десктопе не показывается) |

**Path mode** (`ExtractDialog.cpp:33-38`, `:52-57`): `Full pathnames` / `No pathnames` / `Absolute pathnames` (`IDS_EXTRACT_PATHS_FULL/NO/ABS`, `Extract.rc:36-38`); сохранённый `kCurPaths` трактуется как `kFullPaths` (`ExtractDialog.cpp:172-173`).
**Overwrite mode** (`ExtractDialog.cpp:41-47`): `Ask before overwrite` (`OVERWRITE_ASK`), `Overwrite without prompt`, `Skip existing files`, `Auto rename`, `Auto rename existing files` (`Extract.rc:44-48`).
Строки ошибок распаковки (`Extract.rc:10-…`): `IDS_EXTRACT_MESSAGE_*`, `IDS_OPEN_MSG_*` и др.

---

## 7. Остальные диалоги

| # | Диалог | Caption | Ресурс | Логика |
|---|---|---|---|---|
| 7.1 | Copy / Move To | `Copy` (`IDD_COPY` 2600*) | `CopyDialog.rc:9-24` | `CopyDialog.cpp` |
| 7.2 | Rename / имя (комбо-диалог) | `Combo` (`IDD_COMBO`) | `ComboDialog.rc:7-16` | `ComboDialog.cpp` |
| 7.3 | Delete (подтверждение) | `Confirm File Delete` и др. | строки `resource.rc:225-233` | `PanelOperations.cpp` |
| 7.4 | Split file | `Split File` (`IDD_SPLIT` 7300*) | `SplitDialog.rc:7-18` | `PanelSplitFile.cpp` |
| 7.5 | Combine files | `Combine Files` | `IDS_COMBINE` `resource.rc:259` | `PanelSplitFile.cpp` |
| 7.6 | Options | лист `IDD_OPTIONS` + страницы | `OptionsDialog.cpp:32-39` | постранично |
| 7.7 | Progress | `Progress` (`IDD_PROGRESS`) | `ProgressDialog2.rc` + `ProgressDialog2a.rc:43-…` | `ProgressDialog2.cpp` |
| 7.8 | Overwrite | `Confirm File Replace` (`IDD_OVERWRITE` 2200*) | `OverwriteDialog.rc:21-58` | `OverwriteDialog.cpp` |
| 7.9 | Properties | `ListView` (`IDD_LISTVIEW`) | `ListViewDialog.rc:7-17` | `PanelMenu.cpp:152-…` (`CPanel::Properties`) |
| 7.10 | Comment | `Edit` (`IDD_EDIT_DLG`) | `EditDialog.rc:7-18` | `PanelMenu`/`App` (`Comment`) |
| 7.11 | Folders History | `Folders History` | `ListViewDialog` + `IDS_FOLDERS_HISTORY` (`resource.rc:217`) | `PanelFolderChange.cpp:866-…` |
| 7.12 | About | `About 7-Zip` (`IDD_ABOUT` 130*) | `AboutDialog.rc:16-29` | `AboutDialog.cpp` |
| 7.13 | Benchmark | `Benchmark` (`IDD_BENCH`) | `BenchmarkDialog.rc:66-156` (+`IDD_BENCH_TOTAL` `:280-292`) | `BenchmarkDialog.cpp` |
| 7.14 | Password | `Enter password` (`IDD_PASSWORD`) | `PasswordDialog.rc:11-21` | `PasswordDialog.cpp` |
| 7.15 | Memory usage request | `Memory usage request` (`IDD_MEM`) | `MemDialog.rc:16-52` | `MemDialog.cpp` |
| 7.16 | Browse | `7-Zip: Browse` (`IDD_BROWSE`) | `BrowseDialog.rc:11-31` | `BrowseDialog.cpp` |
| 7.17 | Browse Temp Files | `7-Zip: Browse Temp Files` (`IDD_BROWSE2`) | `BrowseDialog2.rc:12-37` | `BrowseDialog2.cpp` |
| 7.18 | Link | `Link` (`IDD_LINK`) | `LinkDialog.rc:10-46` | `LinkDialog.cpp` |
| 7.19 | Messages | `7-Zip: Diagnostic messages` (`IDD_MESSAGES`) | `MessagesDialog.rc:7-16` | `MessagesDialog.cpp` |
| 7.20 | Select/Deselect mask | `Select`/`Deselect` (`IDS_SELECT`/`IDS_DESELECT`) | `resource.rc:213-215` | `PanelSelect.cpp` |
| 7.21 | Compress Options (внутр.) | `Options` (`IDD_COMPRESS_OPTIONS`) | §5.2 | `CompressDialog.cpp` |
| 7.22 | Checksum результат | `Checksum information` (`IDS_CHECKSUM_INFORMATION`) | `PanelCrc.cpp:332` (через ListViewDialog) | `PanelCrc.cpp` |

\* ID — из соответствующих `*Res.h` (сверить по месту при реализации; точные номера не критичны для UI-модели, важны тексты и состав контролов).

### 7.1. Copy / Move (`CopyDialog.rc:9-24`, xc=320,yc=144)
LTEXT `""` (`IDT_COPY`, заполняется `IDS_COPY_TO` "Copy to:" / `IDS_MOVE_TO` "Move to:", `resource.rc:218-219`) + COMBOBOX `IDC_COPY` (история путей) + `...` (`IDB_COPY_SET_PATH`) + LTEXT `IDT_COPY_INFO` (сводка) + OK/Cancel. Прогресс копирования — §7.7.

### 7.3. Delete (строки, `resource.rc:225-233`)
`IDS_CONFIRM_FILE_DELETE` "Confirm File Delete", `IDS_CONFIRM_FOLDER_DELETE` "Confirm Folder Delete", `IDS_CONFIRM_ITEMS_DELETE` "Confirm Multiple File Delete"; тексты: `IDS_WANT_TO_DELETE_FILE` "Are you sure you want to delete '{0}'?", `IDS_WANT_TO_DELETE_FOLDER` "Are you sure you want to delete the folder '{0}' and all its contents?", `IDS_WANT_TO_DELETE_ITEMS` "Are you sure you want to delete these {0} items?"; `IDS_DELETING` "Deleting...", `IDS_ERROR_DELETING` "Error Deleting File or Folder".

### 7.4. Split (`SplitDialog.rc:7-18`, xc=288,yc=96)
`&Split to:` (`IDT_SPLIT_PATH`) + COMBOBOX `IDC_SPLIT_PATH` + `...` (`IDB_SPLIT_PATH`); `Split to &volumes,  bytes:` (`IDT_SPLIT_VOLUME`) + COMBOBOX `IDC_SPLIT_VOLUME` (пресеты §5.2); OK/Cancel. Подтверждение `IDS_SPLIT_CONFIRM_TITLE` "Confirm Splitting", `IDS_SPLIT_CONFIRM_MESSAGE` "Are you sure you want to split file into {0} volumes?", ошибка `IDS_SPLIT_VOL_MUST_BE_SMALLER` "Volume size must be smaller than size of original file" (`resource.rc:254-258`).

### 7.6. Options (`OptionsDialog.cpp:32-39`) — 6 страниц слева направо:
1. **System** (`SystemPage.rc:7-19`, caption "System"): `Associate 7-Zip with:` (`IDT_SYSTEM_ASSOCIATE`) + кнопки `+` (`IDB_SYSTEM_CURRENT` 92,32… / `IDB_SYSTEM_ALL` 194,32…; текст `IDB_SYSTEM_ALL` = `IDS_SYSTEM_ALL_USERS` "All users") + список `IDL_SYSTEM_ASSOCIATE`.
2. **7-Zip** (`MenuPage.rc` + `MenuPage2.rc:1-24`, caption "7-Zip"): `Integrate 7-Zip to shell context menu` (`IDX_SYSTEM_INTEGRATE_TO_MENU`), `(32-bit)` (`IDX_SYSTEM_INTEGRATE_TO_MENU_2`), `Cascaded context menu` (`IDX_SYSTEM_CASCADED_MENU`), `Icons in context menu` (`IDX_SYSTEM_ICON_IN_MENU`), `Eliminate duplication of root folder` (`IDX_EXTRACT_ELIM_DUP`), `Propagate Zone.Id stream:` (`IDT_SYSTEM_ZONE` + `IDC_SYSTEM_ZONE`, значения вкл. `IDT_ZONE_FOR_OFFICE` "For Office files"), `Context menu items:` (`IDT_SYSTEM_CONTEXT_MENU_ITEMS`) + список `IDL_SYSTEM_OPTIONS` (состав — `kMenuItems[]`, `MenuPage.cpp:48-70`: Open archive / Open as archive / Extract files... / Extract Here / Extract to {0} / Test archive / Add to archive... / Add to {0} (7z и zip) / Compress and email... / Compress to {0} and email (7z/zip) / Checksum (CRC SHA), Checksum (7-Zip > CRC SHA)).
3. **Folders** (`FoldersPage.rc` + `FoldersPage2.rc:1-16`, xc=300,yc=100, caption "Folders"): `&Working folder` + radio `&System temp folder` (`IDR_FOLDERS_WORK_SYSTEM`), `&Current` (`IDR_FOLDERS_WORK_CURRENT`), `Specified:` (`IDR_FOLDERS_WORK_SPECIFIED`) + EDITTEXT `IDE_FOLDERS_WORK_PATH` + `...` (`IDB_FOLDERS_WORK_PATH`) + `Use for removable drives only` (`IDX_FOLDERS_WORK_FOR_REMOVABLE`). Browse-заголовок `IDS_FOLDERS_SET_WORK_PATH_TITLE` "Specify a location for temporary archive files." (`FoldersPage.rc:14-16`).
4. **Editor** (`EditPage.rc` + `EditPage2.rc:1-19`, yc=100, caption "Editor"): `&View:` (`IDT_EDIT_VIEWER`/`IDE_EDIT_VIEWER`/`IDB_EDIT_VIEWER`), `&Editor:` (`IDT_EDIT_EDITOR`/`IDE_EDIT_EDITOR`/`IDB_EDIT_EDITOR`), `&Diff:` (`IDT_EDIT_DIFF`/`IDE_EDIT_DIFF`/`IDB_EDIT_DIFF`).
5. **Settings** (`SettingsPage.rc` + `SettingsPage2.rc:1-31`, caption "Settings"): чекбоксы `Show ".." item` (`IDX_SETTINGS_SHOW_DOTS`), `Show real file &icons` (`IDX_SETTINGS_SHOW_REAL_FILE_ICONS`), `&Full row select` (`IDX_SETTINGS_FULL_ROW`), `Show &grid lines` (`IDX_SETTINGS_SHOW_GRID`), `&Single-click to open an item` (`IDX_SETTINGS_SINGLE_CLICK`), `&Alternative selection mode` (`IDX_SETTINGS_ALTERNATIVE_SELECTION`), `Show system &menu` (`IDX_SETTINGS_SHOW_SYSTEM_MENU`), `Use &large memory pages` (`IDX_SETTINGS_LARGE_PAGES`); `Maximum amount of RAM memory usage allowed to unpack archives:` (`IDT_MEM_USAGE_EXTRACT`) + чекбокс-двоеточие (`IDX_SETTINGS_MEM_SET`) + spin (`IDE_SETTINGS_MEM_SPIN_EDIT`/`IDC_SETTINGS_MEM_SPIN`) + `GB`. **`Full row select` и `Show grid lines` реально влияют на список (по ТЗ).**
6. **Language** (`LangPage.rc:9-21`, caption "Language"): `Language:` (`IDT_LANG_LANG`) + COMBOBOX `IDC_LANG_LANG` (по скоупу — только `IDS_LANG_ENGLISH` "English" / `IDS_LANG_NATIVE` "English", `LangPage.rc:33-36`) + LTEXT `IDT_LANG_INFO`.

### 7.7. Progress (`ProgressDialog2a.rc:43-92`, xc=360, k=11)
Кнопки: `&Background` (`IDB_PROGRESS_BACKGROUND`), `&Pause` (`IDB_PAUSE`), `Cancel` (`IDCANCEL`). Пары меток/значений: `Elapsed time:`/`Remaining time:`/`Files:`/`Errors:` (левая колонка), `Total size:`/`Speed:`/`Processed:`/`Compressed size:`/`Compression ratio:` (правая). Статус `IDT_PROGRESS_STATUS`, имя файла `IDT_PROGRESS_FILE_NAME`, прогресс-бар `IDC_PROGRESS1`, список сообщений `IDL_PROGRESS_MESSAGES`. Переключатель `&Foreground` (`IDS_PROGRESS_FOREGROUND`), `&Continue` (`IDS_CONTINUE`), вопрос `IDS_PROGRESS_ASK_CANCEL` "Are you sure you want to cancel?", `&Close` (`IDS_CLOSE`) (`ProgressDialog2.rc:25-33`). Статусы: `IDS_PROGRESS_COMPRESSING` "Compressing" (`GUI/resource2.rc:8`), `IDS_PROGRESS_EXTRACTING` "Extracting", `IDS_PROGRESS_TESTING` "Testing", `IDS_MOVING` "Moving...", `IDS_PROGRESS_ADD` "Adding", `IDS_PROGRESS_UPDATE` "Updating", `IDS_PROGRESS_DELETE` "Deleting", `IDS_PROGRESS_REMOVE` "Removing", `IDS_PROGRESS_ANALYZE` "Analyzing", `IDS_PROGRESS_HEADER` "Header creating" (`GUI/resource3.rc:5-15`), `IDS_SPLITTING`/`IDS_COMBINING` (`resource.rc:253/260`). **Отдельное окно (iced multi-window), как в оригинале.** Скрытый триггер для проверки вёрстки — см. §10.3.

### 7.12. About (`AboutDialog.rc:16-29`, xc=144,yc=144)
ICON `IDI_LOGO` (7zipLogo.ico), LTEXT `IDT_ABOUT_VERSION` (версия `MY_VERSION` 26.06), `IDT_ABOUT_DATE` (`MY_DATE` 2026-11-06), копирайт `MY_COPYRIGHT` (`CPP/MyVersion.h` → `C/7zVersion.h`), `IDT_ABOUT_INFO` "7-Zip is free software"; кнопки OK + `www.7-zip.org` (`IDB_ABOUT_HOMEPAGE`).

### 7.13. Benchmark (`BenchmarkDialog.rc:66-156`)
`&Restart` (`IDB_RESTART`), `&Stop` (`IDB_STOP`), `&Help`, `Cancel`; `&Dictionary size:` (`IDC_BENCH_DICTIONARY`), `Memory usage:` (`IDT_BENCH_MEMORY_VAL`), `&Number of CPU threads:` (`IDC_BENCH_NUM_THREADS`), `IDT_BENCH_HARDWARE_THREADS`; таблица `Size / CPU Usage / Speed / Rating / Usage` × `Compressing` (Current/Resulting) / `Decompressing` (Current/Resulting) / `Total Rating`; `Elapsed time:`, `Passes:` (`IDC_BENCH_NUM_PASSES`), CPU/версия/фичи/система (`IDT_BENCH_CPU`, `IDT_BENCH_VER`, `IDT_BENCH_CPU_FEATURE`, `IDT_BENCH_SYS1/2`), лог `IDT_BENCH_LOG`. По скоупу: вёрстка есть, **кнопка старта (`Restart`) неактивна**.

### 7.8. Overwrite (`OverwriteDialog.rc:21-58`, xc=340,yc=200)
`Destination folder already contains processed file.` (`IDT_OVERWRITE_HEADER`), `Would you like to replace the existing file` (`IDT_OVERWRITE_QUESTION_BEGIN`), иконки/инфо старого файла (`IDI_OVERWRITE_OLD_FILE`, `IDT_OVERWRITE_OLD_FILE_SIZE_TIME` — формат `IDS_FILE_SIZE` "{0} bytes" + время), `with this one?` (`IDT_OVERWRITE_QUESTION_END`), нового — аналогично; кнопки: `&Yes` (IDYES), `Yes to &All` (`IDB_YES_TO_ALL`), `A&uto Rename` (`IDB_AUTO_RENAME`), `&No` (IDNO), `No to A&ll` (`IDB_NO_TO_ALL`), `&Cancel`.

### 7.16/7.17. Browse (`BrowseDialog.rc:11-31`) / Browse Temp Files (`BrowseDialog2.rc:12-37`)
Browse: EDITTEXT `IDE_BROWSE_PATH`, COMBOBOX `IDC_BROWSE_FILTER`, кнопки OK/Cancel, `<--` (`IDB_BROWSE_PARENT`), `+` (`IDB_BROWSE_CREATE_DIR`), список `IDL_BROWSE`. Temp: `Delete` (`IDS_BUTTON_DELETE`), `Refresh` (`IDM_VIEW_REFRESH`), `<--` (`IDB_BROWSE2_PARENT`), EDITTEXT `IDT_BROWSE2_FOLDER`, список `IDL_BROWSE2`, `Close`/`Help`.

### 7.18. Link (`LinkDialog.rc:10-46`)
`Link from:` / `Link to:` (комбо + `...`), `IDT_LINK_PATH_TO_CUR`, группа `Link Type` (`IDG_LINK_TYPE`): `Hard Link` (`IDR_LINK_TYPE_HARD`), `File Symbolic Link` (`IDR_LINK_TYPE_SYM_FILE`), `Directory Symbolic Link` (`IDR_LINK_TYPE_SYM_DIR`), `Directory Junction` (`IDR_LINK_TYPE_JUNCTION`), `WSL` (`IDR_LINK_TYPE_WSL`); кнопки `Link` (`IDB_LINK_LINK`) / `Cancel`.

### 7.19. Messages (`MessagesDialog.rc:7-16`)
Список `IDL_MESSAGE` + `&Close` (IDOK). Caption "7-Zip: Diagnostic messages".

---

## 8. Строки (STRINGTABLE)

Все английские строки — из `.rc`-STRINGTABLE репозитория (файл `Lang/en.ttt` в репо **отсутствует** — проверено `find`/`grep`; распределённые lang-файлы не используем, по скоупу только EN).

| Файл | Содержимое | Ссылка |
|---|---|---|
| `FileManager/resource.rc` | основные строки FM: выделение, copy/move/delete/renaming, create folder/file, comment, select/deselect, properties, folders history, кнопки тулбара, split/combine | `resource.rc:186-262` |
| `FileManager/resourceGui.rc` | прогресс/чекsum/память/opening/scanning | `resourceGui.rc:3-28` |
| `GUI/CompressDialog.rc` | уровни, update modes, пароли, solid/non-solid, browse, volume confirm | `CompressDialog.rc:217-248` |
| `GUI/Extract.rc` | path/overwrite modes, ошибки open/extract | `Extract.rc:5-62` |
| `GUI/resource2.rc` | `Compressing`, `Archives:` | `resource2.rc:5-9` |
| `GUI/resource3.rc` | статусы операций | `resource3.rc:3-15` |
| `Explorer/resource2.rc` | shell-глаголы File-меню | `Explorer/resource2.rc:3-17` |
| `OverwriteDialog.rc` | `IDS_FILE_SIZE` | `OverwriteDialog.rc:73-76` |
| `PropertyName.rc` | имена свойств/колонок | `PropertyName.rc:7-103` |
| `SystemPage.rc` / `LangPage.rc` / `FoldersPage.rc` / `MenuPage2.rc` | `All users`, `English`, work path title, `For Office files` | см. §7.6 |

---

## 9. Расхождения ТЗ ↔ исходники (исходник приоритетен)

1. **Методы 7z:** ТЗ — «LZMA2, LZMA, PPMd, BZip2, Copy»; источник — **LZMA2, LZMA, PPMd, BZip2, Deflate, Deflate64, Copy** (7 методов, `CompressDialog.cpp:162-172`).
2. **Методы zip:** ТЗ — «Deflate, Deflate64, BZip2, LZMA, PPMd, Copy»; источник — **Deflate, Deflate64, BZip2, LZMA, PPMd** (без Copy, `CompressDialog.cpp:182-190`).
3. **Методы tar/gzip/bzip2:** ТЗ — «соответствующий/Copy»; источник — **tar: GNU, POSIX** (`:222-225`), gzip: **Deflate** (`:192-195`), bzip2: **BZip2** (`:197-200`), xz: **LZMA2** (`:202-205`), wim: **нет методов** (`:335-341`).
4. **Пресеты томов:** ТЗ — «10M…50G»; источник — 9 пресетов до `23040M - BD` (`SplitUtils.cpp:58-71`), 50G нет.
5. **Подменю CRC:** ТЗ — «Calculate checksum»; источник — заголовок **«CRC»** (`resource.rc:56`), пункт «Calculate checksum» закомментирован (`:55`).
6. **Enable/disable File-меню:** ТЗ — «нет выделения → Rename, Copy To…, Delete серые»; источник **не серит** их при пустом выделении (правила §2.7; ошибка показывается при выполнении, `IDS_SELECT_ONE_FILE`).
7. **Update mode:** ТЗ — «… / Delete files»; источник — только 4 режима (Add/Update/Fresh/Sync, `CompressDialog.cpp:373-393`).
8. **Extract Path mode:** ТЗ — «Full / Current / No pathnames»; источник — **Full / No / Absolute** (`ExtractDialog.cpp:33-57`); «Current pathnames» в комбо не показывается.
9. **Extract Overwrite mode:** ТЗ без «Ask before overwrite»; источник включает его первым (`ExtractDialog.cpp:41-47`).
10. **Restore alternate streams (Extract):** закомментирован в `.rc` (`ExtractDialog.rc:52-53`) — не показывается.
11. **Имена файлов архитектуры:** `FolderView.cpp` в источнике нет — это `Panel.cpp` + `PanelItems.cpp` + др. (имена из ТЗ заменены фактическими).
12. **`Lang/en.ttt`** отсутствует в репозитории — источник строк: `.rc` STRINGTABLE (§8).

## 10. Открытые вопросы

1. **Эталонные скриншоты** (`docs/reference/`) — ТЗ предписывает запросить их у вас. Нужны для M5-фиделити (отступы/шрифт/колонки). Приложить?
2. **Пункты 5 и 6 §9** (заголовок «CRC» vs «Calculate checksum»; серение пунктов при пустом выделении): следовать исходнику (как записано) или вашему описанию? Если скриншоты покажут иное — по скриншотам.
3. **Скрытый пункт для прогресс-диалога** (проверка вёрстки): в оригинале аналога нет (прогресс — только реальные операции). Предложение: не изобретать пунктов (как в оригинале), вёрстку прогресса проверять реальным копированием. Возражения?
4. **Diff/Super-mode** (`Diff`, `Open Inside *`/`#`, Ver-команды): воспроизводить видимость строго как в источнике (§2.1), включая скрытие Diff без заданного Diff-пути?

---
*Статус M0: инвентаризация закрывает 100 % меню, команд, списков диалогов, ключевых контролов и строк с привязкой `файл:строка`. Уточнения координат отдельных мелких диалогов (7.1-7.22) — по мере реализации M3-M4, дублирования строк не будет.*
