---
name: desktop-ui-design
description: Десктопный UI (НЕ web!) — платформенные конвенции Windows/macOS/Linux:
  размеры кнопок 75×23, диалоговые единицы, OK/Cancel в правом нижнем углу, нативные
  виджеты, хоткеи, статус-бар. Использовать при любой работе с окнами/диалогами/меню
  этого проекта и любых нативных десктопных интерфейсах.
---

# Desktop UI Design — скилл для десктопных интерфейсов

Источник скилла: `desktop-ui-design` из репозитория **dasien/Retrowarden**
(https://skills.lc/dasien/Retrowarden — «Design intuitive desktop application
interfaces using native UI frameworks (Tkinter, Qt, WPF, etc.) following platform
conventions and usability best practices»). Ниже — оригинальный текст скилла и
дополненные метрики **Windows (Win32 UX Guide)** — они важнее всего для этого
проекта (реплика 7-Zip File Manager = чистый Win32-десктоп).

## 1. Оригинальный скилл (desktop-ui-design)

### Purpose

Design intuitive desktop application interfaces using native UI frameworks
(Tkinter, Qt, WPF, etc.) following platform conventions and usability best
practices.

### When to Use

- Creating desktop application interfaces
- Designing forms and dialogs
- Planning menu structures and navigation
- Organizing application windows

### Approach

- Understand user workflows and tasks
- Group related controls together
- Follow platform conventions (Windows, macOS, Linux)
- Use familiar patterns (menus, toolbars, status bars)
- Ensure keyboard accessibility
- Provide visual feedback for actions

### Design Principles (главное окно: меню → тулбар → контент → статус-бар)

- Most important actions in toolbar; full functionality in menus
- Context menus for quick access
- Status bar for non-critical info
- Keyboard shortcuts for common actions

### Best Practices

✅ Use native widgets for platform consistency
✅ Provide keyboard shortcuts (Ctrl+N, F5, etc.)
✅ Show visual feedback (disabled states, progress indicators)
✅ Use standard dialog patterns (OK/Cancel, Yes/No)
❌ Avoid: custom widgets that don't match platform look
❌ Avoid: hiding important actions deep in menus

## 2. Метрики Windows-десктопа (Win32 UX Guide, learn.microsoft.com)

Это «второй этаж» скилла: конкретные числа, без которых интерфейс «скачет».
1 DLU ≈ 1.5 px при шрифте системы (96 dpi).

### Размеры контролов (Win32 apps › Layout)

| Контрол | DLUs | px |
|---|---|---|
| Command button (OK/Cancel/все кнопки) | 50 × 14 | **75 × 23** |
| Отступы диалога со всех сторон | 7 | **11** |
| Между лейблом и его контролом | 3 | **5** |
| Между связанными контролами | 4 | **7** |
| Между несвязанными контролами | 7 | **11** |
| Между кнопками (гор./верт.) | 4 | **7** |
| Мин. зазор между интерактивными | 3 | **5** |
| Отступ зависимого контрола (peer → child) | 12 | **18** |
| Первый контрол в group box (сверху) | 11 | **16** |
| Отступ внутри group box слева | 6 | **9** |

### Правила раскладки диалогов

- Все контролы — сверху/слева вниз по потоку; **не центрировать** блоками.
- Commit-кнопки (OK/Cancel) — **правый нижний угол**; порядок:
  `OK / [Do it] / Yes → [Don't do it] / No → Cancel`.
- Кнопки оперируют рамкой диалога, а не контентом — отделять их сверху.
- Лейблы: выравнивание влево; над контролом — нижний край лейбла на 5 px выше
  контрола; слева от контрола — минимум 10 px до контрола; **sentence case +
  двоеточие** («Path mode:»).
- Одна ширина для list/tree; не более трёх ширин у кнопок и дропдаунов.
- Стандартная высота кнопки **23 px** — все кнопки одного размера (ширина по
  тексту с padding, но высота фиксирована!). Скачущие размеры кнопок = баг.
- Один шрифт окружения (environment font) на весь диалог; **все размеры текста
  согласованы** (в проекте — 13 pt везде; radio/checkbox/pick_list обязаны
  ставить text_size явно, иначе iced рисует 16 pt и шрифты «прыгают»).
- Запас ~30 % под локализацию (не сжимать диалог «впритык»).
- Заголовок диалога = команда, его открывшая (Extract, Compress, Benchmark…).
- Модалка: затемнение фона (скрим) + центрированный фикс-диалог; блокирует
  весь UI; клик мимо = отмена/закрытие.
- Один статус-бар внизу: фиксированные ячейки, текст ячейки **клипится** в её
  границах (не перекрывает соседей).

### Кнопки (Windows apps › Buttons)

- Текст кнопки — короткий глагол («OK», «Cancel», «Extract»); кнопки с одним
  действием — 1–2 штуки на диалог.
- Один диалог = один стиль кнопок (не смешивать размеры/стили).
- Кнопка с многоточием («…») открывает поддиалог (Browse).

### Паттерны главного окна

- Меню-бар: File | Edit | View | Tools | Help — все команды доступны из меню
  + хоткеи (Ctrl+N, F5, Del…); ярлыки меню английские.
- Тулбар — самые частые действия; статус-бар — некритичная инфа
  («3 tasks | 1 active»), включая ход операции.
- Прогресс-диалог: название операции, Elapsed/Remaining/Speed/Processed/Total
  (значения, а не пустые лейблы!), полоса, Cancel (реально прерывает).
- Стандартные размеры колонок списка стабильны (не скачут при переключении).

## 3. Привязка к проекту (7ized)

| Правило из скилла | Где в проекте |
|---|---|
| Кнопка 75×23 | `zfm-ui/dialogs.rs` `btn()` — height Fixed(23), width Shrink, padding (0,18,18) |
| Environment font 13 pt | `theme.rs` `TEXT_SIZE = 13` — ВСЕ виджеты: text/checkbox/radio/pick_list `.text_size(TEXT_SIZE)` |
| Строки списков | `theme.rs` `ROW_H = 17`, `ADDRESS_H = 25` |
| Commit-кнопки вправо-вниз | низ `m4_dialog`/`extract_view`, `align_x(Right)` |
| Скрим + центр | `modal_style()` (dialogs.rs) |
| Статус-бар ячейки {220,320,420,-1} + clip | `widgets.rs` `panel_status()` |
| Прогресс-диалог значения | `ProgressState{pct,total,current,started}` + `compress::PROGRESS` (-bsp1) |
| Модалки блокируют весь UI | `Action`-машинa `m4_update` + overlay-слой |
| Кнопки/шрифты не скачут | sweep `radio/checkbox/pick_list/btn` — одинаковые размеры везде |

## 4. Ссылки

- Скилл: https://skills.lc/dasien/Retrowarden/dasien-retrowarden-claude-skills-desktop-ui-design-skill-md
  (репо: https://github.com/dasien/Retrowarden)
- Win32 UX Guide — Layout: https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout
- Win32 UX Guide — Buttons: https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/buttons
- Dialog Boxes (UI Text): https://learn.microsoft.com/en-us/previous-versions/windows/desktop/bb246446(v=vs.85)
- Эталон проекта: исходники 7-Zip FM (ip7z/7zip, CPP/7zip/UI/FileManager) —
  он уже следует этим метрикам (PUSHBUTTON 50×14 du и т.п.).

⚠️ Веб-гайды (Bootstrap, Material, HIG web) НЕ применимы: это десктоп.
