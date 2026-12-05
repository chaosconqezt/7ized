# NOTES — клон UI 7zFM на iced

## Окружение
- Стенд: Linux-песочница (рабочая копия `/home/user`), целевые ОС — **Windows, Linux, macOS** (macOS VM без Metal).
- Rust/cargo: **1.100.0** (rustup, profile minimal). Тулчейн и `target/` живут в `~/.cache/{rustup,cargo,zfm-target}` — **вне снапшота workspace** (бюджет 128 МБ/10k файлов). Сборка/тесты — через `./build.sh` (см. ниже).
- `ref/7zip` — обрезанный клон `ip7z/7zip` @ `d3296e3` (26.06): оставлен **только `CPP/`** (источник истины по UI); `.git/Asm/C/DOC` удалены при чистке.
- `ref/iced` — УДАЛЁН при чистке (API-находки ниже); при необходимости: `git clone --depth 1 --branch 0.14.0 https://github.com/iced-rs/iced ref/iced`.
- Дисплея в песочнице НЕТ (нет Xvfb, нет root) — GUI-smoke на стенде невозможен;
  логика покрыта headless-тестами `tests/smoke.rs` (4 шт., реальная ФС, без моков).

## Чистка workspace (сделано)
- Удалено: `target/` (2.4 ГБ), `ref/iced`, `ref/7zip/{.git,Asm,C,DOC}`.
- Перенесено в `~/.cache/` (исключается из снапшотов): `~/.cargo`, `~/.rustup`, `CARGO_TARGET_DIR`.
- Итог видимой части workspace: ~1 100 файлов / ~17 МБ (почти всё — `ref/7zip/CPP`).
- Если `~/.cache` пуст (новая сессия): переустановить rustup с путями в `~/.cache`:
  `export RUSTUP_HOME=$HOME/.cache/rustup CARGO_HOME=$HOME/.cache/cargo; curl https://sh.rustup.rs -sSf | sh -s -- -y --profile minimal`

## Кроссплатформенность (Windows / Linux / macOS)
- Стек iced 0.14 + tiny-skia работает на всех трёх ОС; wgpu не нужен нигде.
- `Cargo.toml`: фичи `x11, wayland` — только Linux-бэкенды winit, на Windows/macOS безвредны.
- Пути — везде `std::path` (`PathBuf::push/parent/ancestors`), без ручных «/»:
  `fs::root_of()` — корень тома (Unix «/», Windows «C:\»), `fs::startup_path()`
  учитывает `$HOME`/`%USERPROFILE%` (fallback `fs::os_root()`).
- Windows-специфика, которую ещё надо сделать: список дисков в дереве папок (M2,
  как shell-tree 7zFM), разделители в меню-метках — как в .rc (латиница, без изменений).

## Решения
- [M0] Источник строк — `.rc` STRINGTABLE; `Lang/en.ttt` в репо отсутствует (проверено).
- [M0] Формат-комбо Add to Archive: только `UpdateEnabled` форматы (7z, bzip2, gzip, tar, wim, xz, zip), Hash-обработчик исключён (`UpdateGUI.cpp:406-408`). Порядок — `CBS_SORT` (алфавит), дефолт 7z.
- [M0] Матрицы форматов/методов/уровней — строго по `CompressDialog.cpp` (расхождения с ТЗ зафиксированы в `docs/inventory.md` §9).
- [M0] Поведение меню File — динамическое (`MyLoadMenu.cpp` / `PanelMenu.cpp`), правила enable/disable — §2.7 инвентаря. Shell-глаголы вверху File — присутствуют как нефункциональные (скоуп).
- [M1] Каркас M1 собран и проходит `cargo test` (см. ниже). Строки действий M1: Exit/Refresh/навигация (Up/Root/адрес/история/двойной клик по папке) — рабочие; остальные команды меню — Noop до M2/M4 (по плану «действия пока Noop»).
- [M1] Панель слева в M1 — минимальный корень «/» + $HOME; полное дерево папок — M2.
- [M1] Кнопки тулбара в M1 текстовые (иконки IDB_* bmp — M5); пункты меню кликабельны, mnemonics-подчёркивание и точные шрифты — M5 (fidelity-проход).

## Баги и фиксы
- **[2026-11-22, Windows] паника «Downcast on stateless state»** (iced_core tree.rs:254)
  при старте: у кастомных виджетов `MenuBar`/`DetailsList` не были переопределены
  `tag()`/`state()` — дефолт трейта `State::None`, а `layout`/`update` делают
  `downcast`. Баг был на всех ОС (в песочнице просто не было дисплея).
  **Фикс**: `tag() = Tag::of::<T>()`, `state() = State::new(T::default())`.
  **Урок**: headless smoke-тесты не заходили в widget-tree — добавлен регрессионный
  тест `custom_widgets_have_stateful_state` (5/5).
- **[2026-11-22] строки-подменю не рисовались** («Open as ▸», «CRC SHA ▸»,
  «Toolbars ▸» …): `draw` обрабатывал только `Node::Item`, `Node::Sub` давал пустую
  строку; ширина панели тоже не учитывала Sub. Найдено по warning «field `title`
  is never read». **Фикс**: отрисовка title+▸, ширина по Sub-тексту.
- Warning'ы 34 → **0**: staged-API (константы .rc, Prefs/Selection/History,
  mnemonics M5, Benchmark2 M4) помечены `#[allow(dead_code)]` с комментариями;
  `ClickKind` убран из API (двойной клик = `on_activate`, как Enter в M2).

## Статус этапов
- **M0 — готово**: `docs/inventory.md` (488 строк; §1–10, каждая строка UI с `файл:строка`).
- **M1 — готово**: окно 1000×700, `ui/theme.rs` (Win10-classic, масштаб 1.0),
  кастомный меню-бар (`ui/menu_bar.rs`: overlay, клик вне/Esc — закрытие, hover
  переключает меню), тулбары, адресная строка с историей, виртуализированный
  список реальной папки (`ui/details_list.rs`: ~видимые строки/кадр), статус-бар.
- **M2 — частично (часть 1, 2026-11-22)**: файловый список (колонки/сортировка/
  клавиатура/опции) — см. «M2-часть 1» ниже. Осталось в M2: дерево папок,
  2 панели (F9), Folders History (Alt+F12), режимы вида Large/Small/List,
  Flat View, контекстное меню заголовков колонок.
- M3–M5 — не начаты.

## M2-часть 1: файловый список (2026-11-22)
- **Колонки — строго по источнику**: свежий 7zFM (без реестра) показывает
  **8 колонок**: Name(160), Size, Modified, Created, Comment, Folders, Files,
  Path Prefix (по 100) — `kProps` (FSFolder.cpp:94-115) минус скрытые
  GetColumnVisible (PanelItems.cpp:23-40: ATime/ChangeTime/Attrib/PackSize/
  INode/Links). Выравнивание: даты влево, числа вправо, строки влево
  (GetColumnAlign, PanelItems.cpp:50-82). Name — гибкая (растягивается, мин 60).
- **Значения**: Size/Folders/Files для папок пустые (только при FolderStat —
  FSFolder.cpp:557/627-628), Path Prefix пустой (Parent=-1), Comment — из
  `descript.ion` (FSFolder.cpp:332-358; формат TextPairs.cpp:64-92; обрезка
  по \x04 — FSFolder.cpp:616-618). Created — birth/ctime.
- **Сортировка** (`model/sort.rs` = PanelSort.cpp): папки всегда первы;
  natural-сравнение имён (числовые цепочки по значению, без учёта регистра —
  CompareFileNames_ForFolderList); Type = расширение; клик по заголовку/пункт
  меню = SortItemsWithPropID: повтор — смена направления; новая колонка — по
  возрастанию, кроме Size/дат (сначала по убыванию); Unsorted = порядок
  загрузки; tie-break: имя → индекс. ▲/▼ в заголовке.
- **Клавиатура**: ↑/↓/PgUp/PgDn/Home/End (Shift — расширение, Ctrl — только
  фокус), Enter — открыть; Select All / Invert / Deselect All — Edit-меню.
- **Опции списка**: Full row select / Show grid lines / Single click —
  App.cpp:80-91 (LVS_EX_FULLROWSELECT/GRIDLINES/ONECLICKACTIVATE).
  **Дефолты исправлены** по RegistryUtils.cpp:134-149: ShowDots=off,
  FullRow=off, Grid=off, SingleClick=off, ShowRealFileIcons=**off**,
  ShowSystemMenu=**off** (в Prefs стояли неверные true).
- Ссылки `strings.rs` на PropertyName.rc **исправлены** (были смещены на 1-5
  строк) + добавлен «Path Prefix» (PropertyName.rc:34).

## Сборка/запуск
```
./build.sh build --release                # workspace; бинарник target/release/zfm
./build.sh run --release -p zfm-app       # нужен дисплей
./build.sh test --workspace               # headless smoke
```
`build.sh` выставляет `RUSTUP_HOME/CARGO_HOME/CARGO_TARGET_DIR` в `~/.cache/*`
(см. «Чистка workspace»). На Windows: те же переменные, `cargo` напрямую.

## Конфигурация (важное для воспроизведения)
- iced 0.14, `default-features = false`, фичи: `tiny-skia, crisp, thread-pool, x11, wayland, advanced`.
  - `tiny-skia` = CPU-рендер (softbuffer) — wgpu **не в Cargo.lock** (проверено: 0 вхождений).
  - `advanced` — обязательно для кастомных виджетов (`iced::advanced::{renderer,text,overlay,Clipboard,Shell}`).
- `Cargo.toml`: edition 2024, профили dev (opt 1/2) / release (lto thin).

## API-подводные камни iced 0.14 (запомнить)
- `iced::application(boot, update, view)`: `view` обязан быть HRTB (`for<'a> ViewFn<'a,…>`):
  свободные функции `fn view(state: &App) -> Element<'_, Message>` — ок;
  методы/замыкания падают «implementation of Fn is not general enough».
- `.theme(...)` — то же ограничение: передавать **сам** `iced::Theme::Light`
  (impl `ThemeFn for Theme`), не замыкание.
- `text::Text` (core) требует поле `wrapping: text::Wrapping::None` для строк.
- `renderer::Quad` **без** поля `background` — цвет в `fill_quad(quad, background)`.
- `Size::INFINITE` (не `INFINITY`); `Point + Vector`, не `Point + Point`.
- `Paragraph::with_text` — метод трейта `text::Paragraph` (нужен `use …::Paragraph as _`).
- `Modifiers::control()` (не `ctrl()`); `mouse::Interaction::None` (не `Default`).
- Тег релиза iced: `0.14.0` (без `v`) — `git clone --branch v0.14.0` падает.

### Рендер-баги ячеек/меню (верифицированы 2026-11-22, отчёт пользователя)
1. **Якорь `fill_text`** — в iced 0.14 `position` это точка привязки по
   `align_x`/`align_y` (`iced_tiny_skia/text.rs:128-140`: `Center =>
   bounds.y - height/2`, `Right => bounds.x - width`), а НЕ верхний левый
   угол. Кастомные виджеты передавали top-left при `Center`/`Right`:
   текст смещался на пол-высоты вверх (срез по кромке ячейки/окна),
   акселераторы меню `Right` уезжали за левый край строки. Пиксельный
   разбор image-3.png: чернила строго row_top−4..+3, «срезанные» ячейки —
   обрезаны ровно по row_top. **Исправлено**: якорь = центр ячейки /
   правый край текстовой зоны (menu_bar.rs ×6, details_list.rs ×2).
   Нюанс: в `iced_tiny_skia` 0.14.1 Cached-ветка маску берёт от слоя/
   damage, а не от `clip_bounds` ячейки (в Paragraph-ветке — корректно);
   срез проявлялся там, где частичный repaint стирал «вылет» текста.
2. **Колонки за правым краем** — фикс-ширины (7×100px) не зажимались по
   ширине виджета: при окне < ~950px список рисовал колонки за своими
   bounds (iced не клипует по bounds виджета). **Исправлено**: `with_layer(inner)`
   на всё рисование списка + отсечение колонок `x >= inner.width - BAR_W`
   + эллипсис «...» по ширине ячейки (измерение через Paragraph).
3. **Запасные строки за кадром** — `first−1`, `visible+2` без клипа вылезали
   на статус-бар (симптом в image-3.png: текст поверх «0 object(s) selected»).
   **Исправлено**: тот же `with_layer(inner)`.

## Расхождения с ТЗ (см. inventory §9)
7z-методы включают Deflate/Deflate64; zip без Copy; tar = GNU/POSIX; пресеты томов до 23040M; заголовок подменю «CRC» (не «Calculate checksum»); Update mode без «Delete files»; Extract Path mode = Full/No/Absolute.

## Открытые вопросы — РЕШЕНО (2026-11-22)
1. Скриншоты: **не нужны**, идём строго по исходникам (.rc-координаты).
2. Подменю checksum: **«CRC»** (как в исходнике). Enable/disable File-меню: **по исходнику** (CFileMenu::Load, inventory §2.7).
3. Прогресс-диалог: **скрытый dev-пункт нужен** — за super-mode маркером (аналог скрытого Benchmark 2), + реальные операции.
4. Diff/super-mode видимость — строго по источнику (без изменений).

## Замеры (release; bench_100k в tests/smoke.rs, 100k записей)
- сортировка по имени ≈ **66 мс** (ASCII fast-path; разовая операция клика),
  по размеру ≈ 20 мс;
- выделение (select_all/invert) ≈ **5.5 мс** — DoD «отклик ≤50 мс» ✓;
- математика кадра < 0.02 мс — DoD «кадр ≤16 мс» ✓ (GUI-кадр с текстом на
  стенде не измерить — нет дисплея; виртуализация рисует ≤ ~50 строк/кадр);
- память списка ≈ **11 МБ** — DoD «≤150 МБ» ✓.

## Дерево папок — отменено (2026-11-22)

Ранее отмечено: «дерево не разбирал» (намек на предстоящую работу) — ОТМЕНЕНО
решением пользователя («Убрать дерево, строго по исходникам»). В исходниках
7-Zip File Manager нет tree-контрола (TreeView отсутствует в CPP/7zip/UI/FileManager);
левая панель — список файлов во всю высоту. Модуль `src/ui/folder_tree.rs` удалён.

## M2 в работе: две панели (2026-11-22)

- `model/panel.rs`: PanelState (навигация, сортировка, выделение, адресная
  строка, режим вида) — по CPanel (Panel.h:355-444).
- `model/history.rs`: FolderHistory (kMaxSize=100, AddUniqueStringToHead
  без регистра — AppState.h:41-68).
- `ui/splitter.rs`: сплиттер 4 px, kPanelSizeMin=120, ratio при ресайзе
  (FM.cpp:130-185).
- `ui/status_bar.rs`: 4 части {220, 320, 420, -1}; p0 «N / M object(s) selected»,
  размеры с пробелами (ConvertSizeToString, PanelListNotify.cpp:38-85).
- `ui/address_bar.rs`: дропдаун = хлебные крошки текущего пути с отступами
  (PanelFolderChange.cpp:622-760) — история-список удалён (не по эталону).
- `app.rs`: Message::{Menu, Panel(i, PanelMsg), SplitterMoved}; F9 =
  SwitchOnOffOnePanel (App.cpp:358-380); старт kNumDefaultPanels=1.
- Следующие шаги M2: диалог Folders History (Alt+F12, CListViewDialog),
  режимы Large/Small/List, меню заголовков колонок.

## M2: Folders History + акселераторы меню (2026-11-22)

- **Акселераторы меню заработали** (были только текстом в меню!): menu_bar.rs —
  `parse_accel` дословно по строкам .rc после «\t» (Ctrl+X, Alt+F12, F9, Del,
  «\\», «Grey *», «Shift+[Grey -]», Alt+Shift+3 и т.д.), точное совпадение
  модификаторов (Win32 ACCEL), `Grey`/`[Grey ]` — цифровой блок (Location::Numpad).
  Срабатывание — по KeyPressed при закрытом меню; пункты disabled не срабатывают.
- **Диалог «Folders History» (Alt+F12)** — dialogs/folders_history.rs, по
  CListViewDialog (PanelFolderChange.cpp:856-883, ListViewDialog.cpp:230-330,
  ListViewDialog.rc: caption «ListView», 480×320, LVS_NOCOLUMNHEADER,
  FULLROWSELECT, OK/Cancel). Клик — выбор; Ctrl/Shift+клик — множественный
  (модификаторы трекаются подпиской keyboard::listen); двойной клик/Enter — OK;
  Delete — удаление строк (DeleteIsAllowed) с флагом StringsWereChanged;
  Ctrl+A; Ctrl+C (буфер обмена); Esc — отмена. OK: пересборка CFolderHistory
  («AddString с конца») + переход к FocusedItemIndex (BindToPathAndRefresh).
- **Модальность**: (1) stack — подложка mouse_area перехватывает клики/колесо
  (stack обходит детей с верхнего и останавливается на capture);
  (2) update_impl глушит все Message кроме диалоговых; (3) MenuBar.enabled=false
  на время диалога (иначе Ctrl+A съедался бы акселератором Select All и не
  доходил до keyboard::listen — фильтр «status: Ignored»).
- Тесты: folders_history_dialog_flow, shortcuts_parse_matches_rc_accel (12/12).

## M2: режимы вида + меню заголовков (2026-11-22)

- **Режимы Large/Small/List/Details** (kStyles[4] = LVS_ICON/LVS_SMALLICON/
  LVS_LIST/LVS_REPORT, Panel.cpp:46): details_list.rs — общая логика
  выделения/двойного клика/клавиатуры/виртуализации для всех 4 раскладок.
  Large: ячейка 85×72, иконка 32 по центру + подпись под ней; Small:
  строка 19, иконка 16 + подпись справа, порядок рядами; List (LVS_LIST):
  колонки сверху вниз (строк в колонке — по высоте клиента, семантика
  Win32), переполнение — горизонтальное (колесо листает колонки);
  Details — как раньше. Иконки — quad-примитивы (папка: вкладка+корпус,
  лист: страница+строки, архив: синяя лента; is_archive в model/fs.rs —
  тот же список расширений, что ARC_EXTS). Стрелки клавиатуры ходят по
  раскладке: List ↑↓=±1 ←→=±строк_в_колонке; Large/Small ↑↓=±колонок
  ←→=±1 (семантика Win32). Смена режима — фокусной панели (Panel.cpp:871),
  per-panel (CListMode, App.cpp:316); прокрутка сбрасывается.
- **Меню заголовков колонок** (ShowColumnsContextMenu, PanelItems.cpp:1396-
  1440; NM_RCLICK, Panel.cpp:721): ПКМ по шапке списка (только Details) →
  попап всех 8 колонок, ✓ — видимая, Name — серая (MF_GRAYED, не
  скрывается). Toggle: показ/скрытие (AddColumn в конец / DeleteColumn);
  скрытие СОРТИРУЕМОЙ колонки → сброс на kpidName asc (PanelItems.cpp:1430).
  Состояние — per-panel (visible_cols[8], cols_menu). Клик вне меню/Esc —
  закрытие (TrackPopupMenu: клик не проходит под меню). Дефолт — все 8
  колонок видимы (проверено по скриншоту пользователя: Name/Size/Modified/
  Created/Comment/Folders/Files/Path Prefix).
- Тесты: view_modes_switch_per_panel, archive_ext_detection,
  header_menu_toggles_columns_and_resets_sort (15/15).
- **M2 закрыт**: Details + 4 режима вида, две панели+F9+сплиттер, дерево
  удалено, Folders History (Alt+F12), крошки адресной строки, меню
  заголовков, сортировка/клавиатура/выделение. Дальше — M3 (Add to Archive).

## M3: Add to Archive (2026-11-22)

- Источник: UI/GUI/CompressDialog.{rc,cpp} (не FileManager! UpdateDialog
  отсутствует; IDM_ADD в .rc нет — триггер Cmd::VerbCompress,
  menu_model.rs — «Add to archive...» включён).
- `src/model/compress.rs` — порт матрицы g_Formats (CBS_SORT:
  7z,BZip2,GZip,Tar,xz,Zip) + уровни (g_Levels: пустые имена → просто
  число; маски: 7z 0x3FF, Zip 0,1,3,5,7,9, GZip 1,5,7,9, BZip2 1,3,5,7,9,
  xz 0x3FE, Tar 0) + методы (SetMethod2: первый фильтрованный метод = auto
  «*  X», дубля нет; 7z скрывает Copy/Deflate/Deflate64 ДО sfx-фильтра →
  SFX: auto+LZMA+PPMd) + словари/слова/солид/потоки/memuse.
- Три форматтера (не путать!): dict_display = Combo_AddDict2 (M/K/B,
  0→«0 MB»); size_display = Add_Size (G/M/K/B, 0→«0 GB», solid); 
  mem_size_display = AddMemSize (G только ≥2GiB и кратно GiB, иначе MB);
  mem_display = AddMemUsage (ceil MB ≤16GiB / ceil GB ≤64TiB / TB; -1→«?»).
- dict_items/order_items: auto-элемент (None) первым, только если список
  непуст (tar — пусто). LZMA-словари: i=30..=62, пропуск 31..=37,39 КРОМЕ
  30,34 (не «без 31..37»!) → 26 значений. PPMd: 38..=62 без 39 → 24.
- mem_usage (порт GetMemoryUsage_Threads_Dict_DecompMem): lvl0→1MB/1MB;
  PPMd total = size+decomp (НЕ 2×); BZip2 total = 10MB×thr (decomp 7MB НЕ
  входит); Zip: main×(sizeof(size_t)<<23) + 4MB×main; LZMA/LZMA2 — hs-smear
  порт бит в бит; xz-solid: полный блок → nBlk=1/chunk=0.
- auto_solid: 7z+LZMA2 chunk<<6 cap 1<<34; иначе dict2<<7 (BZip2 dict2
  округление до 100000) clamp [1<<24,1<<32]; xz = chunk.
- default_archive_stem (ArchiveName.cpp:62-70): точка ровно одна и не
  первая → stem; иначе имя как есть («a.b.c»→«a.b.c», «.bashrc»→«.bashrc»);
  1 папка → ЕЁ имя; много/пусто → имя родителя/«Archive».
- `src/dialogs/add_archive.rs`: AddArchiveState/Update/Outcome
  (Ok{arc_path}/Invalid/Cancel), две колонки по .rc, комбо через pick_list,
  чекбоксы (SFX/EncNames гаснутся по kFF_*), валидация OnOK → ошибка в
  диалоге (не закрывать). OK → статус «Compressing to … (UI only)» —
  БЕЗ фейковой операции. Esc/Cancel — закрыть. Модальность 3 уровня.
- Имя при открытии: Cmd::VerbCompress → CreateArchiveName + «.7z»; без
  выделения → статус «Select some files». Смена формата/SFX —
  replace_arc_ext (известные ext → замена, иначе добавление).
- Тесты: tests/compress_dialog.rs 18 шт. (матрица форматов/память/валидация/
  state-машина). Всего 35 (18+2+15), clippy -D warnings чисто.

## M4: диалоги (2026-11-22)

- `src/dialogs/m4.rs` — единый модуль M4-диалогов (M4Dialog/M4Msg/Action):
  Confirm (MessageBox: DeleteItems:241 «Are you sure you want to delete…»,
  SplitConfirm, ошибки; Yes/No/Cancel | OK), CopyDialog (Title Copy/Move,
  «Copy to:»/«Move to:», Info = GetItemsInfoString «Folders: N ( size )»…),
  SplitDialog («Split to:» + «Split to volumes, bytes:»), ComboDialog
  («Combine Files»/«Combine to:»), ListViewDialog (Properties / «Checksum
  information», 2 колонки), OptionsDialog (6 вкладок System/Menu/Folders/
  Editor/Settings/Language по *Page2.rc), AboutDialog.
- `src/model/ops.rs` — реальные операции std::fs: copy_recursively /
  move_path (rename→copy+delete) / delete_recursively / rename_item
  (IsCorrectFsName: не «.»/«..»/слэш) / split_file (name.001…, размеры
  «10m,100k» по кругу) / combine_parts / parse_volume_sizes /
  number_of_volumes / parse_part_name.
- `src/model/hash.rs` — File→CRC: CRC32 (0xEDB88320) и CRC64 (ОТРАЖЁННЫЙ
  ECMA-182 0xC96C5795D7870F42 = CRC-64/XZ, check 995dc9bbdf1939fa!) —
  вручную; XXH64/MD5/SHA1/SHA2/SHA3/BLAKE2sp — крейты (md-5, sha1, sha2,
  sha3, blake2s_simd::blake2sp, xxhash-rust). Вывод hex lower. Стриминг
  64 KiB.
- Rename F2 — НЕ диалог: `_listView.EditLabel` (PanelOperations.cpp:478) →
  inline-редактор поверх ячейки Name в details_list (параметр
  `rename: Option<(usize,String)>`); клавиши идут через DialogEvent
  (Enter=commit→ops::rename_item, Esc, Backspace, printable; SmolStr text).
- Команды (ExecuteFileCommand, MyLoadMenu.cpp:735-800): CopyTo/MoveTo→
  OnCopy:565 (dest=другая панель, «Cannot copy files onto itself»);
  Delete→confirm→удаление; Split→1 файл (IDS_SELECT_ONE_FILE)→
  volumes<=1→IDS_SPLIT_VOL_MUST_BE_SMALLER, ≥100→confirm→split;
  Combine→parse_part_name→«Cannot detect…»/«Cannot find more than one
  part…»→Combo→склейка; Properties→Name/Value (Path/Name/Extension/
  Folder/Size/Modified/Created/Accessed); CRC-субменю (11 методов)+
  VerbHash→«Checksum information»; VerbTest→реальное чтение («Test OK
  (N file(s), B bytes)»); OpenInside→вход в папку, файл→«Operation is
  not supported.»; Options→prefs (Settings/Folders/Editor применяются);
  About. Включены VerbTest+VerbHash (были .disabled()).
- Прогресс-диалога НЕТ (ТЗ: только реальная операция — операции быстрые,
  фейкового прогресса нет).
- Тесты: tests/m4_dialogs.rs 13 шт. (hash-векторы CRC32/CRC64/MD5/SHA*,
  split/combine roundtrip, copy/move/delete/rename, state-машины, команды).
  Всего 48 (18+13+2+15), clippy -D warnings чисто.

## M5: все пункты меню (2026-11-23)

- Источник истины: `resource.rc` (IDM_MENU MENUEX + IDR_ACCELERATOR1) +
  `MyLoadMenu.cpp` (CFileMenu::Load:583-727 правила, OnMenuCommand:800-964
  диспетчеризация, UpdateMenu:395-555 галочки/динамика).
- **Полное дерево меню** (menu_model.rs) дословно по resource.rc:
  File (28 пунктов, включая Open Inside */#, CRC▸11, Link, AltStreams,
  Ver*), Edit (7 + MENUBARBREAK), View (20 + Time▸6 динамический заголовок-
  дата + Toolbars▸5), Favorites (Bookmarks▸10 + 10 быстрых папок Alt+0..9),
  Tools (3), Help (2). Метки с mnemonics (&) и акселераторами после \t.
- **Правила enable/disable** (CFileMenu::Load:628-680): Split/Combine только
  для 1 файла (isOneFsFile); readOnly → Rename/MoveTo/Delete/Comment/
  CreateFolder/CreateFile серые; Link при numItems!=1 серый; Alternate
  streams всегда серый (NTFS-only); IDM_DIFF скрыт без diff_path
  (super-mode маркер, :614); IDM_OPEN_INSIDE_ONE/PARSER НЕ скрываются
  (гейт закомментирован в источнике :617-624); Ver* добавляются только при
  VerCtrlPath + 1 элемент (:700-727); Benchmark2 — только UNDER_CE.
  В File-меню также shell-блок (Context verbs, серые) и super-mode блок
  (Diff + dev «Progress Dialog...» — решение 2026-11-22).
- **Акселераторы**: парсер parse_accel дословно по .rc (Ctrl+PgDn,
  Shift+[Grey +], Alt+[Grey+], Grey *, Alt+Shift+3, \, Del…). Win32-таблица
  ACCELERATOR ресурса содержит только F1/Alt+F12 — остальные ярлыки в 7zFM
  обрабатываются на уровне окна; у нас — единый диспетчер через
  keyboard::listen (find_shortcut, menu_bar.rs): виджеты получают события
  ПЕРВЫМИ (ввод в текстовые поля не блокируется), акселераторы — после.
  Меню отключается (enabled=false) при любом модальном диалоге и F2-редакторе.
- **Новые команды (действие/диалог)**: Open (папка→вход, архив→inside,
  файл→xdg-open/open); Open Outside (Shift+Enter, ассоциация ОС); View F3
  (папки → реальный CalcItemFullSize=dir_size; файл → viewer_path/открыть);
  Edit F4 (editor_path, без него «Cannot start editor.»); Create Folder F7 /
  Create File Ctrl+N (CComboDialog → реальные mkdir/create, ошибки IDS);
  Comment Ctrl+Z (CComboDialog «name : Comment» → реальный descript.ion,
  формат TextPairs «имя\tкоммент», FSFolder.cpp:1126); Select/Deselect
  (маска «Mask:» → wildcard * и ? без учёта регистра); Select/Deselect by
  Type (по расширению фокусного, PanelSelect.cpp:169); Link (LinkDialog:
  from/to + 5 типов; Hard/SymLink реально через std::fs, Junction/WSL —
  «not supported» на Unix); Diff (spawn diff_path, super-mode); Flat View
  (реальный рекурсивный листинг с относительными именами); Time-попап
  (5 уровней точности + UTC — реально меняют формат колонок дат);
  Toolbars/Auto Refresh (галочки prefs); Bookmarks Set/Open (Alt+Shift+0..9/
  Alt+0..9, fast_folders[10]); Benchmark (реальные замеры Write/Read/CRC32/
  SHA256 MB/s на временном файле, без фейковых цифр); Delete Temporary
  Files → навигация в temp; Contents F1 → «Help file is not included in
  this build.» (справки нет в поставке); Ver* → статус «external tool».
- Прогресс-диалог: статичный dev-макет M4Dialog::Progress (super-mode).
- IDS_COMMENT2 = «Comment:» без mnemonic (конвенция M3: «Combine to:»).
- Тесты: tests/m5_menu.rs 12 шт. (wildcard, Prompt-флоу Create/Select/
  Comment→descript.ion, Link, правила серых, super-mode/Ver*, акселераторы
  F2/F7/Ctrl+N через keyboard-поток, Flat/Time/Toolbars/Bookmarks,
  Benchmark, Help/TempDir, метки дословно по .rc). Всего 60 (18+13+12+2+15).
- ВНИМАНИЕ (сессия 2026-11-23): sandbox сбрасывается между тurn'ами —
  cargo/rustup/cargo-cache не переживают снапшот. Если cargo отсутствует:
  curl https://sh.rustup.rs | sh -s -- -y --profile minimal &&
  rustup component add rustfmt clippy. Python-rep с assert посреди скрипта
  оставляет ПРЕДЫДУЩИЕ замены применёнными, ПОСЛЕДУЮЩИЕ — нет; при ошибке
  поиска якоря сверять реальный текст (cargo fmt меняет переносы!). Один
  такой rep (grep-поиск первого вхождения `let names = p.selected_names();`)
  удалил ~640 строк app.rs (update_panel/do_*/M5-хелперы); восстановлено по
  тестам-спекам, все 60 тестов зелёные.

## Кросс-сборка (2026-11-23)

- Windows-ошибки исправлены (compress.rs, cfg(windows)-блок GlobalMemoryStatusEx):
  edition 2024 требует `unsafe extern "system"`; `MemoryStatusEx` получил
  `#[derive(Default)]` (использовался `..Default::default()` без имплементации).
- Прогонено: `cargo check --target x86_64-pc-windows-gnu` ✓,
  `cargo check --target x86_64-apple-darwin` ✓, Linux тесты 60/60 ✓,
  clippy -D warnings ✓, fmt ✓.
- ВНИМАНИЕ: cfg(windows)/cfg(target_os) ветки НЕ компилируются на Linux —
  после правок в них всегда гонять кросс-check обоих таргетов (цели уже
  установлены в rustup; в новом sandbox: `rustup target add x86_64-pc-windows-gnu
  x86_64-apple-darwin`).

## GUI по эталону 7zFM: буквы вместо иконок (2026-11-23, скриншот image-5)

- **Решение**: меню остаётся НАРИСОВАННЫМ на всех платформах (нативные
  Win32-меню отменены — единый вид). Эталон GUI — скриншот 7zFM с машины
  пользователя (не пиксель-в-пиксель, «для ознакомления»).
- **«Иконки» = заглавные английские буквы с 1px контуром** (крупные), цвета —
  замерены пикселями оригинала: тулбар Add=A #00FF00, Extract=E #0000FF,
  Test=T #00FFFF, Copy=C #008080, Move=M #000080, Delete=D #FF0000,
  Info=I #FFFF00, Up=U #00A000; список: F=папка #D9A028, A=архив #C08A18,
  D=файл #7A7872. Мелкие (<14px) — без контура (мутит).
- `ui/letter_icon.rs`: `LetterIcon` (виджет) + `draw_letter` (буква с
  контуром); `theme::ICON_*` константы; `TOOLBAR_H_LARGE=64`.
- **Тулбар**: 7 кнопок «буква над подписью» (Add/Extract/Test/Copy/Move/
  Delete/Info), плоские, подсветка под курсором; Large Buttons (по умолчанию
  ВКЛ, как эталон) — крупный вид, иначе компактная строка; Show Buttons Text
  — подпись. `toolbar(&prefs, map)`.
- **Адресная строка**: [U — буква] + combo-бокс [F][путь][▾] (белый с рамкой,
  как эталон); кнопка Root (⌂) убрана — в эталоне её нет (функция — в меню
  View → Open Root Folder).
- **Список**: буквы F/A/D в колонке Name (Details-режим) и в режимах
  иконок (квад-пиктограммы заменены на буквы).
- Статус-бар — как было (4 части, `{N} / {M} object(s) selected`).
- Визуальный смоук `tests/preview_gui.rs` (рендер макета в RGBA-дамп без
  дисплея; см. gui_preview.png).

## Подменю «наползало» на родительское меню (2026-11-23, скриншот)

- **Баг**: подменю (View → дата/время) открывалось поверх родительского меню.
  Причина: в `MenuOverlay::panels()` позиция подменю считалась из
  `parent_row.x/parent_row.y` — геометрии строки ОТНОСИТЕЛЬНО панели — как из
  абсолютных координат (не прибавлялся `parent_rect`). По вертикали ошибка =
  высота меню-бара (панель «уезжала» вверх на ~22px, на 1+ строку), по
  горизонтали — смещение влево на ширину отступов.
- **Фикс**: `pub(crate) submenu_origin(parent_rect, parent_row, sub_size,
  viewport)` — абсолютные координаты: x = правый край родителя − 3px (заход
  на борт, Win32), y = верх строки-родителя − бордер; флип влево при нехватке
  места справа, вписывание по вертикали; `clamp_to_viewport` для корневого
  popup (ПКМ/заголовки). `panels()` получила `viewport: Size` из layout bounds.
- **Регрессия**: `tests/menu_geometry.rs` (5 тестов) — числа из скриншота
  (родитель rect=(6,22,163), row=(2,249,159,19), подменю 188×118): битая
  сборка давала (101,247), корректная — (166,269); плюс флип/клампы.
- ВНИМАНИЕ: у пользователя в C:\vibecode\7ized возможна УСТАРЕВШАЯ копия
  menu_bar.rs (по замерам скриншота бинарник отличался от текущих исходников)
  — при переносе обновлять ВСЕ файлы src/ui/menu_bar.rs и пересобирать
  (cargo clean не обязателен, но mtime файлов должны меняться).

## Контекстное меню списка (ПКМ) и первый клик по меню (2026-11-23)

- **Баг «верхнее меню не срабатывает с первого клика»**: `MenuBar::update`
  при клике по заголовку менял `open_root`, но не делал `request_redraw()`;
  iced в on-demand-режиме не перерисовывал кадр до следующего hover-события.
  Исправлено: клик по заголовку всегда `shell.request_redraw()`.
- **Контекстное меню списка** (эталон `OnContextMenu`, PanelMenu.cpp:1100-1145):
  popup из пунктов File-меню БЕЗ «Exit» (`CreateFileMenu(..., programMenu=false)`,
  CFileMenu::Load:608 пропускает IDCLOSE); пункты 7-Zip-глаголов (= наш
  shell-блок) включены. Системные shell-глаголы Windows (`CreateSystemMenu`)
  кросс-платформенно НЕ воспроизводятся — принципиально опущены.
  ПКМ по невыделенной строке — выделить её и открыть меню (массовые операции
  идут над выделением); по выделенной — меню над выделением без сброса.
  Серый пункт: клик не выполняется и НЕ закрывает меню (MF_GRAYED, Win32).
  Клик вне/Esc — закрытие плюс `Cmd::Dismiss` (чистит `Panel::context_menu`).
  ПКМ по заголовкам колонок — существующее `ShowColumnsContextMenu` (cols_menu).
- Архитектура: `PanelMsg::ContextMenu(idx, x, y)` (idx=usize::MAX — пустое
  место) → `Panel::context_menu: Option<(f32,f32)>` → `MenuBar::context_popup`
  → `MenuBarState::context/context_items` (та же оверлей-механика, что у
  заголовков); пункты — `context_items()` = File без Exit. ПКМ активирует
  панель (WM_MOUSEACTIVATE). Hover по заголовкам и клики по ним в
  ПКМ-режиме игнорируются (заголовок = «вне меню»).
- Регрессионные тесты: `m5_menu.rs` (context_menu_selects_row_and_dismisses,
  context_menu_items_match_file_menu_without_exit).

## GUI-баги первого запуска (2026-11-23, Windows)

- **«Призраки» названий при смене папки** — апстрим-баг damage-tracking
  iced 0.14 (tiny-skia backend): `Text::Cached::visible_bounds`
  (iced_graphics) считал rect от якоря `[position, size]`, тогда как движок
  рисует глифы ВОКРУГ якоря (draw_cached: x = bounds.x − width для Right,
  y = bounds.y − height/2 для Center). Наши ячейки — align_y Center +
  правые колонки Right → damage-прямоугольник покрывал лишь тонкую полоску,
  верхняя половина старого текста не перерисовывалась. Исправлено в
  `vendor/iced_graphics/src/text.rs` (align-aware ink-rect) + `[patch.crates-io]
  iced_graphics = { path = "vendor/iced_graphics" }`. visible_bounds
  используется ТОЛЬКО в damage (layer.rs) — рендер не затронут. Вендоренная
  копия = iced_graphics 0.14.0 из реестра + один патч (помечен «ZFM PATCH»);
  при обновлении iced переносить патч вручную!
- **Меню не переключалось по hover** — оверлей (MenuOverlay) перекрывает
  заголовки и перехватывает события, а hover-переключение было только в
  Widget::update (недостижимо). Добавлена обработка CursorMoved по
  title_rect(i) в оверлее (Win32 menu tracking): после клика по заголовку
  hover по другим заголовкам переключает открытое меню.
- Проверено: 60/60 тестов, clippy -D warnings, fmt, cargo check
  x86_64-pc-windows-gnu ✓ x86_64-apple-darwin ✓. GUI-верификация — только
  вручную (headless-смок невозможен).

## GUI-правки по image-6 (2026-11-24, сборка пользователя)
Три правки, замеры — PIL по скриншоту 858×497:
1. **Тулбар**: содержимое кнопок было смещено влево ~24 px (iced Button НЕ
   центрирует контент). Фикс: контент-обёртка `container(...).width(Fill)
   .align_x(Horizontal::Center)`. «Чуть уменьшить»: буква 24→21
   (TOOLBAR_ICON_LARGE), кнопка 92→84 (TOOLBAR_BTN_W), тулбар 64→58
   (TOOLBAR_H_LARGE).
2. **Строки перекрывали шапку колонок при прокрутке**: клип-слой был на всю
   область списка (вместе с шапкой), строки уезжали выше body. Фикс:
   `renderer.with_layer(body_rect, ...)` вокруг цикла строк + сетки
   (details_list.rs).
3. **Шрифт**: весь текст кроме подписей тулбара — один, +1 pt:
   TEXT_SIZE 11→12; подписи тулбара — исключение (TOOLBAR_TEXT_SIZE = 11).

## Рефакторинг: cargo-workspace, три крейта (2026-11-24)
По запросу «разбей на crates как в Rust best practices»:
```
crates/zfm-core   — модель, ФС+операции, хеши, матрица сжатия, меню (без iced)
crates/zfm-ui     — виджеты iced + диалоги + тема (depends: zfm-core, iced)
crates/zfm-app    — оболочка App/update/view + bin zfm (depends: оба)
```
- Слияния файлов (без плодения): model/{columns,history,prefs,selection,sort,
  panel}→model.rs; model/{fs,ops}→fs.rs; ui/{letter_icon,toolbar,address_bar,
  status_bar,splitter,cols_menu}→widgets.rs; dialogs/*→dialogs.rs
  (коллизии имён переименованы: add_update/m4_update, add_view/m4_view,
  folders_view, add_label/m4_label, add_field/m4_field, ADD_W/FOLDERS_W…).
- Тесты: `#[path]`-хаки (include соседних модулей) упразднены — интеграционные
  тесты смотрят на крейты как положено. zfm-app/tests: smoke(15),
  compress_dialog(18), m4_dialogs(13), m5_menu(14); zfm-ui/tests:
  menu_geometry(5), preview_gui(1), repro_text(2). Итого 68.
- `menu_model.rs` → zfm-core/src/menu.rs (чистая логика, без iced).
- Бинарник: zfm-app/src/main.rs → `zfm_app::run()`; имя бинарника `zfm`
  (как раньше). `cargo build --release` из корня собирает всё.

## Тема: токены и приглушённый контраст (2026-11-24)
- zfm-ui/src/theme.rs — единственный источник стиля: палитра + метрики +
  производные (scrim(), shade(), border1()). Сырых цветов/размеров шрифта вне
  theme.rs в коде НЕТ (проверено grep). Мёртвые токены удалены (BUTTON_H/W,
  MARGIN, padding4/8, TITLE_OPEN_BG-алиас).
- Контраст приглушён («не чёрно-белый»): TEXT #2F2F35 (не #000), CONTENT_BG
  #FAFAFC (не #FFF), CHROME_BG #EFEFF2, BORDER #B4B4BC, HIGHLIGHT #CFE0F4,
  ERROR #B23A2F. Цвета букв-иконок — по эталону 7zFM, не менялись.
- Скрим модалок — `theme::scrim()` (CHROME_BG, alpha 0.4) вместо инлайна ×3.
- Контур буквы-иконки: `theme::shade(fill, ICON_OUTLINE_K)` + порог
  ICON_OUTLINE_MIN_SZ (были инлайны в letter_icon).
- docs/preview.png — headless-превью макета (перегенерировать:
  `cargo test -p zfm-ui --test preview_gui` → /tmp/zfm_preview_letters.rgba).

### Фиксы сборки пользователя: крэш «Добавить в архив», шрифт 13 pt, ПКМ по эталону (2026-11-24, вечер)

Три проблемы из сборки Windows (`cargo run`, target\debug\zfm.exe) + паник-трейс:

1. **Крэш «Добавить в архив»** (exit 101: `attempt to shift left with overflow`,
   dialogs.rs:480). `compress::solid_items` возвращает **размеры** блока
   (None=auto, 0=Non-solid, 2^20..2^36, 64=Solid), а вьюшка add_view трактовала
   их как log2 и считала `1u64 << размер` → переполнение сдвига. Исправлено на
   `compress::size_display(*size)`; устаревший doc-comment в compress.rs («1..36
   = log2») поправлен. Регресс-тест `add_view_builds_for_all_formats_and_levels`
   строит вьюшку для всех форматов/уровней (паника была на ПОСТРОЕНИИ Element —
   прежние тесты гоняли только state-машину и пропускали её).
2. **Шрифт 13 pt** («Шрифт сразу делай 13 pt весь»): theme::TEXT_SIZE = 13.0 —
   единый размер на весь UI; исключение тулбара (TOOLBAR_TEXT_SIZE=11) снято,
   акселераторы меню теперь того же размера. Превью docs/preview.png
   регенерировано (858×497, мок с обновлённым шрифтом).
3. **ПКМ-меню по эталону** (скриншоты image-7/8): shell-блок (VerbOpen,
   open_as ▸, Extract/Test, VerbCompress*, CRC SHA) теперь под летаутом
   **«7-Zip ▸»**, без ведущего разделителя; «Open as ▸» стоит перед плоским
   «Open archive» (как на скрине архива). Далее — шаблон resource.rc
   (Open/Edit/…/Link/Alternate streams) и super/ver-блоки. Цепочка открытия ПКМ
   в коде цела (details_list on_context → PanelMsg::ContextMenu → MenuBar
   overlay); регресс-тест `context_popup_builds_overlay` проверяет построение
   overlay попапа.

Тесты: 71 (68 + 3 регрессионных). clippy -D warnings + fmt + check
x86_64-pc-windows-gnu/x86_64-apple-darwin — чисто. Правки перенесены в
C:\vibecode\7ized (обе папки crates/ + корневые Cargo.toml/Cargo.lock —
переносить ВСЁ дерево заново).

### Финиш GUI: курсор-стрелка, блокировка модалками, слои, .gitignore (2026-11-24, поздний вечер)

1. **Курсор**: «палец» (Pointer) заменён на стрелку (Interaction::None — дефолт
   iced 0.14) везде: список, меню, кнопки, подложки. Resize-курсор сплиттера
   (ResizingColumn) и IBeam текстовых полей — оставлены (как в Win32). Стоковые
   pick_list/checkbox/radio отдают «палец» из коробки — обёрнуты в
   `widgets::no_hand()` (делегирующий виджет с mouse_interaction = None; IBeam
   полей ввода не затронут).
2. **Слои/модальность** (Win32 EnableWindow): (а) MenuBar::overlay при
   disabled (модальный диалог/F2-rename) теперь возвращает None — попапы не
   живут поверх модалки; (б) update_impl при открытой модалке гасит
   context_menu/cols_menu (инвариант); (в) подложка m4-диалогов перехватывает
   клик (M4Msg::Close = отмена + сброс pending) и колесо (M4Msg::Backdrop —
   no-op); у add — колесо (AddMsg::Backdrop — no-op); folders: клик = Cancel,
   колесо = Backdrop (no-op; раньше колесо закрывало диалог). Скримы всех трёх
   диалогов перехватывают события; порядок слоёв: base → cols_menu → folders →
   add → m4 (верхним — активный диалог).
3. **.gitignore** создан (target/*, ref/*, .profile, .sudo_as_admin_successful).
4. Регрессии: `context_popup_draws_visible_panel` (пиксели попапа в буфере —
   ловит ранний выход draw()), `modal_dialog_clears_popups_and_blocks_overlay`
   (инвариант модалки + disabled-overlay).

Тесты: 73. clippy -D warnings + fmt — чисто; check win/mac — чисто.

### Натягивание на консольный 7z: пометки «✗»/«•», папка билда, поиск 7z (2026-11-24)

Первый проход интеграции с консольным 7z (по мере портирования «✗» снимается):

1. **Пометки портирования** — столбец галочек меню (MenuCtx/Item.marker):
   «✗» (theme::ERROR) — фейк/заглушка, ещё не портировано (кликабелен);
   «•» (TEXT_DISABLED) — функции нет на этой платформе, пункт неактивен;
   без пометки — реально работает. Классификация централизована:
   `menu::cmd_real()` / `menu::cmd_platform_ok()` + `mark_items()` в конце
   `menu::build()` (покрывает главное меню и ПКМ). Платформенные (Windows-only):
   Alternate streams (NTFS), Compress and email ×3 (MAPI) — на Unix «•»+disabled.
   Метки пунктов (тексты/mnemonics/аксы) не тронуты.
2. **Отладочный билд стартует в папке бинарника** (target/…): `startup_path()`
   (fs.rs) при debug_assertions → current_exe().parent(); в `run()` ещё и
   set_current_dir туда же. Релиз — домашняя папка (как в 7zFM).
3. **Поиск консольного 7z** (compress.rs): `SEVEN_Z_EXE_NAMES` (win: 7z.exe;
   unix: 7zz, 7z), `find_7z_in(dir)`, `find_7z()` — сначала папка билда (рядом с
   нашим бинарником), затем PATH; `run_7z(exe, args)` — синхронный запуск.
   На Windows положить 7z.exe в target\debug\ рядом с zfm.exe.
4. Следующий проход: натянуть Test → `7z t`, Extract → `7z x`, Add → `7z a`
   (async-обёртка + прогресс), снимая «✗» с пунктов.

Тесты: 75 (+2: menu_marks_fake_and_platform_items, find_7z_in_searches_build_folder).
clippy -D warnings + fmt + check win/mac — чисто.

## Натягивание на консольный 7z: Test/Extract/Add (2026-11-24, проход 2)

Реальные операции поверх консольного 7z вместо фейков; «✗» с пунктов снят.

- **Операции**: Test → `7z t <пути>`; Extract files… (Prompt с папкой-стемом) /
  Extract Here (`-o<папка>`) / Extract to <stem>\ (`-o<папка>\<stem>`) → `7z x`;
  Add (диалог + Add to .7z/.zip) → `7z a` (update_mode≠0 → `u`).
- **Аргументы диалога Add** (`build_add_args`): `-t<формат>`, `-mx=<level>`,
  `-mm=<метод>` (Store→Copy), `-md=<словарь>`, `-ms=off|on|<размер>`,
  `-mmt=<потоки>`, `-p<пароль>` + `-mhe=on` (7z, enc_names), `-mem=AES256`
  (Zip+AES), `-v<тома>`, `-sfx`, `-sdel`, доп. params (split_whitespace);
  файлы — имена выделенных от cwd панели (относительные в архиве), архив —
  check() путь.
- **Async**: `Task::perform` + `iced::futures::oneshot` + worker-поток
  (`run_7z_jobs`): UI не фризится; прогресс-диалог Progress с cmdline;
  `Message::ArchiveOpDone` обрабатывается ДО модальных guard'ов (иначе m4-стек
  съел бы результат). Успех → refresh панели + хвост вывода 7z в статусе;
  ошибка → Confirm с последними строками.
- **Поиск**: `find_7z()` = override `ZFM_7Z` (пустой = «нет») → папка билда →
  PATH. Нет 7z → диалог IDS_7Z_NOT_FOUND.
- **Пункты меню**: сняты «✗» с Test/Extract×3/Compress(+To7z/ToZip); «Extract
  to» переименован в «Extract to <stem>» (без слэша); cmd_real пополнен.
- **Тесты 77**: +build_add_args_maps_dialog_state, +run_7z_jobs_via_sh;
  m4 VerbTest → без 7z ожидает Confirm; roundtrip → статус «Compressing to» +
  Progress; m5: фейки = VerbOpen/VerEdit/HelpContents.


## Проход 3: всё до конца — открытые архивы, VerCtrl, hash-файлы, почта (2026-11-24)

Все «✗» из меню сняты (кроме AltStreams — «•», NTFS-only). 82 теста.

- **Архив как папка** (OpenItemInside, ContextMenu.cpp): `7z l -slt` →
  `compress::parse_slt` (блок архива отбрасывается по «----------», записи —
  блоки «Key = Value»); `model::ArchiveState` (arc_path, type_hint, items, cwd)
  + `children()/rel_of()/archive_cd()/archive_up()`; панель показывает детей
  текущей папки. Enter/двойной клик — вход; Backspace/Alt+Up — вверх, из корня
  — выход. Внутри архива: Extract (выбранные относительные пути), Test
  (всего архива), F3/открытие файла → извлечь во temp + ассоциация ОС,
  Hash → извлечь + посчитать, Properties из листинга. ФС-мутации
  (Delete/Rename/Copy/Move/Split/Combine/Link/Comment/Create/Edit/FlatView) —
  «Operation is not supported.» (guard в handle_menu).
- **Open as archive** (VerbOpenAs ×/#/#:e/7z/zip/cab/rar) → `7z l -slt -t<тип>`.
- **VerCtrl** (VerCtrl.cpp:141, мини-VCS): тень = verc + путь с ':'→'_';
  Edit — только read-only файл: старая тень → `_7vc/<name>/<NNN>`, пишет тень,
  снимает read-only; Commit — только не read-only: «Same data, but different
  timestamps…» при расхождении времени, ставит read-only; Revert — восстановление
  из тени («No file to revert» без неё); Diff → внешний diff-инструмент (super-mode).
- **SHA-256 -> file.sha256** (kHash_Generate_SHA256): `fs::write_sha256_file` —
  md5sum-формат `<hash> *<name>` (совместим с `7z t -thash`).
- **Test archive : Checksum** (kHash_TestArc): `7z t -thash <файлы>` (cwd=папка).
- **Почта** (EMailMode, Update.cpp:1704): Compress and email… / Compress to X
  and email → после сжатия `send_mail_attach`: Windows — MAPISendMailW из
  Mapi32.dll (динамически, MAPI_DIALOG), Linux — `xdg-email --attach`,
  macOS — AppleScript Mail. «•» с email-пунктов снят (кроссплатформенно).
- **Help Contents (F1)**: HELP_TEXT (strings.rs) → temp/zfm_help.txt →
  просмотрщик/ассоциация (7zFM открывал 7-zip.chm).
- **Benchmark 2** (super-mode, MyLoadMenu.cpp:626-630): настоящий `7z b -mm=*`
  (бенчмарк 7z по всем методам) async + прогресс; Tools-меню показывает пункт
  только при super-mode (diff_path), как эталон.
- **Мелочи**: open_outside на Windows — ShellExecuteW (был заглушкой);
  update_panel/open_focused → Task (async-листинг реально запускается);
  PanelState::navigate сбрасывает архив; «Test archive» внутри архива.
- **Тесты 82**: +parse_slt_reads_entries, +archive_children_and_relatives,
  +list_archive_live_via_7z (живой круговой при наличии7z), +verctrl-раундтрип,
  +write_sha256_file_md5sum_format; маркерный тест: «✗» не остаётся вовсе.
- **Грабли**: env-гонки между тестами одного бинаря (ZFM_7Z) — не задавать env
  в тестах, где он не является предметом проверки; парсер -slt: блок архива
  очищать ДО первого «----------» (иначе Path записей = имя архива);
  пустые папки архива — сверяться и с явной записью-директорией; edition 2024:
  `unsafe extern "system"`.

## Проход 4 — архиватор до конца (мутации/Extract/пароль/вложенные)

Все недостающие архивные функции доведены до реального поведения консольного
7z. Гвард «Operation is not supported» для ФС-мутаций в архиве СНЯТ
(Split/Combine/Link/Comment/CreateFile/FileEdit/FlatView/AltStreams — как
эталон недоступны). Perf-замеры — строго последним этапом (по указанию).

- **Мутации в архиве** (`7z a/d/rn`, семантика проверена живьём):
  Delete — `7z d <arc> <rel>` (папка удаляется с детьми); Rename (F2) —
  `7z rn <arc> <rel> <rel_new>` (переименование папки тянет детей); F7 —
  `7z a <arc> <имя>` пустого каталога из temp/zfm_mkdir_<pid>; Copy/MoveTo
  при второй панели в архиве — `7z a <arc> <имена>` (+`-sdel` для Move) из
  папки источника. После мутаций — перелистование архива (re-list).
  CopyTo из архива = извлечение (как 7zFM).
- **Диалог Extract (IDD_EXTRACT, ExtractDialog.rc)**: Extract to + Files:
  (wildcard-фильтр) + Path mode (Full=x, No paths=e, Abs=x -spf) + Eliminate
  duplication of root folder (`-spe`) + Overwrite mode (Ask/Overwrite/… →
  pre-scan конфликтов → наш Confirm → `-aoa/-aos/-aou/-aot`) + Password
  («Show Password») + Restore file security (`-sni`). Ключевое: консольный 7z
  БЕЗ `-ao` при конфликте виснет на tty-промпте «(Y)es / (N)o…» — «Ask»
  всегда резолвится в -ao* (pre-scan).
- **Пароль**: КАЖДАЯ операция получает `-p[пароль]` (пустой = не спрашивать —
  иначе `7z l/x` ВИСНЕТ на запросе пароля из tty при закрытом stdin; проверено
  живьём). Ошибка пароля («Wrong password»/«Headers Error»/«Encrypted»,
  is_password_error) → PromptPurpose::Password → повтор операции с -p<пароль>;
  листинг повторяется так же. Пароль запоминается на сессию.
- **Свойства архива** (Alt+Enter на файле-архиве): тех. шапка `7z l -slt`
  (Type/Physical Size/Headers Size/Method/Solid/Blocks) → диалог Properties
  (parse_slt_full: header + items).
- **Вложенные архивы**: Enter/OpenInside на архиве внутри архива → извлечение
  во временную папку (`7z x -o<tmp> <rel>`) → листинг temp-файла; ArchiveState.
  outer — цепочка выхода: из корня вложенного — возврат во внешний архив
  (иначе выход к файлу архива).
- **API**: compress::parse_slt_full → ArcListing{header,items}; list_archive —
  4-й параметр password; is_password_error; menu::is_archive_ext; model::
  ArchiveState.outer; zfm-ui ExtractDialogState/ExtractMsg/extract_update/
  extract_view; PromptPurpose::Password (Extract заменён диалогом); do_delete/
  do_copy/open_props → Task; App: extract_dialog/archive_password/retry/
  last_op/op_panel/nested_outer/nested_tmp.
- **Тесты 96** (+14): delete/rename/mkdir/copy/move-в-архив (info прогресса =
  cmdline 7z), Extract-диалог (job + Ask-конфликт с -aos/-aoa), password-retry
  (-ps3cret в повторе), nested, parse_slt_full, is_password_error,
  extract-состояния, list_archive_password_live (зашифр. архив: без пароля —
  ошибка, с паролем — листинг), outer-цепочка.
- **Грабли прохода 4**: start_7z stash ДО добавления -p (иначе повтор нёс
  старый -p и не подставлял новый); `7z d/rn` по папке = поддерево/children
  (проверено живьём, /tmp); `-spe` безопасен как no-op без дупликации;
  `-sni` принимается x-командой (NT security); имена в jobs clone-ятся до
  &mut-мутаций (E0502).

## Замеры приёмки (финал, tests/perf.rs, `--release`)

Запуск: `cargo test --release -p zfm-app --test perf -- --ignored --nocapture`.
Метод: CPU-работа приложения — построение кадра `view_impl` (отрисовка
details_list виртуализована: только видимые строки) и синхронная часть
`update_impl` (отклик). Замеры на 100k файлов в tmpfs.

| Метрика | Замер | Бюджет | Итог |
|---|---|---|---|
| Запуск (init + первый кадр) | 0.2–1.4 мс | <1 с | PASS |
| Кадр (view_impl, 100k) | mean 0.03 / max 0.08 мс | ≤16 мс | PASS |
| Отклик: клик-выбор | max 0.01 мс | ≤50 мс | PASS |
| Отклик: клавиша (адрес) | ~0 мс | ≤50 мс | PASS |
| Отклик: сортировка 100k | mean 24 / max 27 мс | ≤50 мс | PASS |
| Отклик: вход в папку | 2.3 мс | ≤50 мс | PASS |
| Память (дельта на 100k записей) | 13 МБ (RSS 16) | ≤150 МБ | PASS |
| Сканирование 100k (справочно) | ~120–180 мс | — | — |

Окно/дисплей (winit + растеризация tiny-skia) в песочнице без дисплея не
замеряются; details_list рисует только видимый окно строк (~40), стоимость
растра пропорциональна ему.

### Оптимизация сортировки (единственный проваленный бюджет → исправлен)
Сортировка 100k кликом по колонке штрафовала 53–65 мс (бюджет 50). Профиль
(perf.rs) показал: `apply` = 53 мс, повторный `resort` = 3.7 мс → стоимость
в компараторе на неотсортированном входе. Порядок действий:
1. убраны аллокации/char-итераторы в fold-сравнении (почти без эффекта —
   бутылочное горлышко было не в ALU);
2. ключи в компактном массиве вместо прыжков по FsEntry (53 → 54 — тоже
   мимо: компаратор сравнивал ИМЕНА, а не структуры);
3. **нормализованные memcmp-ключи имён в арене** — 53 → 24 мс ✓.
Семантика ключа доказана тестом `name_key_matches_compare_file_names`
(все пары 45 хитрых имён: цифры/нули/регистр/ß/препинание == compare_file_names).
Маркер цифровой цепочки — 0x31 «цифра»: ровно между «цифра > препинание» и
«цифра < буква», края «цепочка против символа» совпадают с компаратором.
Также `apply` возвращает маппинг «старый→новый»: выделение после сортировки
восстанавливается за O(n) (было O(sel·n) поисков).

### Грабли замеров
- фикстура «sub» должна создаваться ДО сканирования (иначе в листинге нет);
- ListActivate только на ПАПКУ (на файле — открытие ассоциацией);
- повторный resort того же направления = почти отсортированный вход (3.7 мс)
  — профилировать только честный полный переезд порядка;
- `#[ignore]`-харнес вместо env-гейта — без гонок env между тестами.
## Протяжка мышью + поиск 7z в PATH

- **Drag-select (протяжка ЛКМ)**: нажатие на строку = якорь (select_one),
  движение с зажатой ЛКМ шлёт select_range от якоря (Win32 ListView
  drag-select), отпускание завершает. Ctrl-протяжка не мешает (диапазон
  всегда от якоря). Одиночный клик-активация (single_click) перенесена с
  нажатия на отпускание без протяжки — иначе drag-select сразу открывал файлы
  (в Explorer так и есть). Протяжка с пустого места (marquee-прямоугольник)
  не сделана — за пределами запроса.
- **Поиск консольного 7z**: ZFM_7Z → папка билда (папка нашего бинарника) →
  **PATH** (find_7z_in_path — тестируемо без env) → Windows: стандартные папки
  установки `%ProgramFiles%\7-Zip`, `%ProgramFiles(x86)%\7-Zip` (установщик
  7-Zip НЕ добавляет себя в PATH — без этого «поиск в пути» на Windows ничего
  не находил). Порядок сохранён: папка билда всегда важнее PATH.
- **Тесты 99** (+2): find_7z_in_path_walks_path_dirs (фиктивный PATH из двух
  папок: пустая → не найден, вторая → найден; пустой PATH → None),
  drag_select_anchor_contract (якорь 3: протяжка до 5 → {3,4,5}, до 1 →
  {1,2,3}).

## Исправления по отчёту Windows (2026-11-25, image-9)

Четыре бага из прогона на Windows (c:\vibecode\7ized\target\debug):

1. **«Протяжка так и не заработала» — корень: ЛОЖНЫЙ DOUBLE-CLICK.**
   Клик по файлу и тут же протяжка с него укладывалась в 500 мс → виджет
   считал второй press двойным кликом и активировал строку (открывал файл),
   drag_row вообще не ставился. Переделано по Win32-семантике: двойной клик
   подтверждается на ОТПУСКАНИИ и только без движения (>3px снимает
   кандидата — это drag). Протяжка работает и со «второго» клика. Отдельно
   отвязал публикацию диапазона от hover_row (drag_sent) — повторы строк
   отсекаются явно. Активация (single_click и double) — на отпускании строки
   нажатия.
2. **Адресный инпут: «шрифт увеличился — съехал текст».**
   При TEXT_SIZE=13 текстовый блок (line-height 13pt ≈ 17px) сжимался
   боксом (ADDRESS_H 25 − падинги) до ~15px — iced центрирует текст в
   сжатом пространстве, отсюда сдвиг вверх/обрезка. Вертикальные падинги
   инпута → 0, line_height явный Absolute(17px); в боксе 21px текст
   центрируется без сжатия.
3. **«Спрашивает пароль и архив не создаётся» — ВИС на пустом `-p`.**
   Живьём на 7z 25.01: пустой `-p` на КОМАНДАХ ЗАПИСИ (a/u/d/rn) включает
   шифрование вывода → 7z печатает «Enter password:» и виснет ВЕЧНО
   (новый/существующий/зашифрованный архив — все варианты). На чтении
   (l/x/e/t) пустой `-p` безопасен (fail-fast). Новое правило —
   `apply_password(jobs, password)` (zfm-app): read-команды → `-p{pwd}`
   всегда; write-команды → только с непустым; свой `-p` (шифрование при
   создании) не трогаем. Ранее start_7z добавлял пустой `-p` всем —
   висли ВСЕ операции записи (Add/Delete/Rename/MkDir).
4. **«Столбцы не меняются размер» — ресайза не было вообще.**
   Добавлен HDN_BEGINTRACK-стайл: drag по границе заголовка (±4px) тянет
   ширину колонки СЛЕВА (min 30px), колонка фиксируется в PanelState.col_w
   (0 = штатная; Name 0 = гибкая, заполняет остаток). Курсор над границей —
   ResizingColumn (как у Splitter). Width колонок независим у панелей.

- **Тесты 105** (+6): apply_password_read_cmds_always_get_p,
  apply_password_write_cmds_only_with_password, apply_password_keeps_explicit_p,
  live_7z_write_without_password_does_not_hang (реальный 7z, таймаут 30 с —
  регрессия виса; пропускается без 7z), col_width_drag_sets_panel_width,
  drag_select_flow_expands_range_from_press_anchor (сообщения виджета:
  press→move→move = диапазон от якоря).
- ВНИМАНИЕ (X-загадка): переносить ВСЕ исходники в C:\vibecode\7ized —
  иначе Windows-билд собирается из старого кода и правки «не работают».

## Аудит после патча: ресайз-прокрутка и защита apply_password (2026-11-25)

Проход по коду «что ещё чинить» — найдено и сделано:

1. **Details: горизонтальная прокрутка (довесок ресайза колонок).** После
   ресайза широкие колонки уходили за край безвозвратно (отрисовка их
   просто пропускала, h-scrollbar был только в режиме List). Теперь:
   metrics считает полотно = сумме колонок; шапка/ячейки/сетка смещаются
   на scroll_x с culling по обоим краям; h-scrollbar при переполнении
   (может сосуществовать с v — Win32-семантика); Shift+колесо —
   горизонтально; hit-test колонок (header_at/divider_at) с учётом
   scroll_x; scroll_x/y клампятся на каждом событии (колонки могли
   сузиться). Попутно починен hit-test строк: в Details при прокрутке
   вправо клик попадал в «соседнюю» строку (c вычислялся из
   scroll-координат — теперь колонка клампится).
2. **apply_password: команда = первый не-флаг аргумент** (раньше — строго
   args[0]; job с флагом перед командой молча терял -p на чтении →
   потенциальный вис на запросе пароля). Тест
   apply_password_finds_command_after_flags.
3. Проверено и в порядке: паники (unwrap/индексы) под стражей; клавиатура
   списка полная (стрелки по раскладке, PgUp/PgDn/Home/End/Enter, Ctrl —
   фокус, Shift — расширение); акселераторы корректны — keyboard::listen()
   слушает только Ignored-события, поэтому ввод в текстовые поля не
   дёргает меню-команды (утверждение в коде подтверждено исходниками
   iced 0.14).

Не сделано (за скоупом, флажки на будущее): drag ползунков скроллбаров
(сейчас колесо/Shift+колесо/клавиатура), сохранение настроек (ширины
колонок/сортировка/режим вида) между сессиями (7zFM пишет в реестр).

- **Тесты 108** (+3): details_total_widens_with_resized_columns,
  column_layout_uses_resized_width_and_keeps_name_flexible (in-file,
  zfm-ui), apply_password_finds_command_after_flags.

## Кроссплатформа: статус верификации (2026-11-25)

- **Windows**: собирается и линкуется от исходников (mingw, x86_64-pc-windows-gnu:
  zfm.exe готов), тесты компилируются, рантайм подтверждён реальными прогонами
  на машине пользователя (отчёт image-9 → фиксы в патче).
- **Linux**: полный тестовый прогон 108/108 (включая живой 7z); GUI не гонялся —
  в песочнице нет дисплея.
- **macOS**: `cargo check --workspace --all-targets` чисто (включая тесты);
  рантайм не проверялся ни разу (линковка требует Apple SDK — за пределами
  песочницы). Остаточный риск: метрики шрифтов/сглаживание.
- Платформенные ветки осознанные и покрыты: find_7z (7z.exe / 7zz+7z,
  %ProgramFiles% на Windows), open_outside (ShellExecuteW/xdg-open/open),
  system_ram (GlobalMemoryStatusEx/proc/meminfo/sysctl), os_root, create_link
  (junction/WSL — Windows-only, в меню disabled), send_mail
  (MAPI/xdg-email/AppleScript), права/даты в fs.rs.

## Полировка UI по скриншотам Windows (image-10…14)

Корневая находка: **в iced 0.14 `Container::center_x(w)` = `width(w).align_x(Center)`**
— он перетирает ранее заданный размер! `btn()` вызывал
`.width(Fixed(84)).height(Fixed(23))`, а затем `.center_x(Fill).center_y(Fill)`
→ все кнопки M4-диалогов (Options/Properties/About/Confirm/Prompt/…) рисовались
гигантами Fill×Fill. Лечение: `align_x/align_y` (только выравнивание) +
`width(Shrink)` c падингом — кнопки стали автосайзными под текст.

Чинено по скриншотам:
1. Кнопки всех M4-диалогов (btn — одна точка, все диалоги сразу).
2. Меню: «Open OutsideShift+Enter» — ярлык прилипал к подписи. Формула ширины
   панели давала зазор ~3px (ITEM_TEXT_X+18-CHECK_GUTTER). Slack акселератора
   12→28 — зазор ~19px.
3. scrollable сжимался по содержимому (свойство iced): список расширений в
   Options и значения Path/Size в Properties обрезались. `.width(Fill)` в
   Options/Props/Checksum/Add/Folders-диалогах; список Options завёрнут в
   рамку (SysListView32 эталона).
4. Колонки Modified/Created 100→126, Size 100→110 — даты «2026-12-04 20:50»
   (≈115px при 13pt) больше не режутся.

Проверено на скриншотах корректным (не трогать): серые Split/Combine/Link —
без выделения (эталон :634/:675); ✗ у Alternate streams — Marker::Fake по
спеке; ▶ у подменю — целевой глиф.

## Раунд 2 полировки UI (2026-12-05, скрины image-15..19)

- **Шрифты скачут — закрыто**: `radio()` в iced 0.14: `.size` = кружок,
  `.text_size` = подпись. Везде проставлен `.text_size(TEXT_SIZE)`
  (LinkKind, work_mode ×3). pick_list/checkbox/combo — уже были.
- **Кнопки скачут — закрыто**: OK/Cancel Extract-диалога были 72×22
  (container+add_label) — заменены на единый `btn()` (75×23, Win32-метрика).
- **Extract-диалог приклеен к верху — закрыто**: общий `modal_style()`
  (скрим + центр фикс-диалога 520×420) — как все M4-диалоги; заголовок
  «Extract» добавлен; win_style = обёртка над modal_style.
- **Статус-бар: перекрытие ячеек — закрыто**: `.clip(true)` на ячейках
  panel_status (длинный op-текст больше не рисуется поверх соседей).
- **Прогресс-диалог: пустые поля — закрыто (живые значения)**:
  `compress::PROGRESS` + `run_7z_jobs_progress` (`-bsp1`: парсинг «NN% + имя»,
  «N file(s), M bytes» с окном-хвостом), тик 250 мс через `Task::stream`
  (iced 0.14: `time::every` НЕТ — стрим сам завершается по !active),
  поля Elapsed/Remaining/Speed/Processed/Total/Current + полоса,
  Cancel → kill процесса («Cancelled» без диалога ошибки). Тесты парсера ×3
  (итого 111).
- **Скилл desktop UI**: `docs/desktop-ui-skill.md` — desktop-ui-design
  (dasien/Retrowarden) + метрики Win32 UX Guide (кнопки 75×23, отступы
  5/7/11 px, OK/Cancel справа-вниз) + привязка к проекту. НЕ web.

### Гигиена воркспейса песочницы (2026-12-05)

- Сборки ТОЛЬКО в `CARGO_TARGET_DIR=$HOME/.cache/zfm-target`
  (target в дереве = 3.5 ГБ → снапшот терял файлы!).
- `CARGO_HOME=$HOME/.cache/cargo` стирается между сообщениями — проверять
  `cargo --version`, при потере: rustup + rustfmt/clippy + win-gnu/darwin
  таргеты + 7zz 25.01 в $CARGO_HOME/bin.
