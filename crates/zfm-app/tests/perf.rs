//! Замеры приёмки (проход 4, финал): кадр ≤16 мс, отклик ≤50 мс,
//! память ≤150 МБ/100k файлов, запуск <1 с.
//!
//! Запуск: `cargo test --release -p zfm-app --test perf -- --ignored --nocapture`
//!
//! Метод: измеряется CPU-работа приложения на кадр (`view_impl` — построение
//! дерева виджетов; отрисовка в details_list виртуализована: рисуются только
//! видимые строки) и синхронная часть `update_impl` (отклик). Замеры — release.

use std::time::Instant;
use zfm_app::{App, Message, PanelMsg};
use zfm_core::model::ColId;

const N: usize = 100_000;

fn rss_kb() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines()
        .find(|l| l.starts_with("VmRSS:"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

fn stats(samples: &mut [f64]) -> (f64, f64, f64) {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = samples.len() as f64;
    let mean = samples.iter().sum::<f64>() / n;
    let p95 = samples[(n as usize * 95 / 100).min(samples.len() - 1)];
    let max = samples[samples.len() - 1];
    (mean, p95, max)
}

fn row(name: &str, ms: (f64, f64, f64), budget: f64, out: &mut Vec<String>) {
    let (mean, p95, max) = ms;
    let verdict = if max <= budget { "PASS" } else { "FAIL" };
    let line = format!(
        "{name:<34} mean {mean:7.2}  p95 {p95:7.2}  max {max:7.2} ms  (бюджет {budget:.0} ms)  {verdict}"
    );
    println!("{line}");
    out.push(line);
}

#[test]
#[ignore = "perf-замеры: cargo test --release -p zfm-app --test perf -- --ignored --nocapture"]
fn measure_acceptance() {
    let mut report: Vec<String> = Vec::new();
    let mut failed: Vec<&str> = Vec::new();

    // ── Фикстура: 100k пустых файлов.
    let t = Instant::now();
    let dir = std::env::temp_dir().join(format!("zfm_perf_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    for i in 0..N {
        drop(std::fs::File::create(dir.join(format!("f{i:06}.txt"))));
    }
    let line = format!(
        "фикстура {N} файлов: {:.0} ms",
        t.elapsed().as_secs_f64() * 1e3
    );
    println!("{line}");
    report.push(line);

    // ── Запуск (app-side): инициализация + первый кадр.
    let rss0 = rss_kb();
    let t = Instant::now();
    let mut app = App::default();
    let t_init = t.elapsed().as_secs_f64() * 1e3;
    let t = Instant::now();
    let _ = app.view_impl();
    let t_first = t.elapsed().as_secs_f64() * 1e3;
    let startup = t_init + t_first;
    let line = format!(
        "запуск: init {t_init:.2} + первый кадр {t_first:.2} = {startup:.2} ms (бюджет 1000 ms)"
    );
    println!("{line}");
    report.push(line);
    if startup > 1000.0 {
        failed.push("запуск");
    }

    // ── Сканирование папки 100k (вне бюджета — справочно).
    let t = Instant::now();
    app.panels[0].navigate(dir.clone());
    let t_scan = t.elapsed().as_secs_f64() * 1e3;
    let line = format!("сканирование {N} файлов (справочно): {t_scan:.0} ms");
    println!("{line}");
    report.push(line);
    assert_eq!(
        app.panels[0].entries.len(),
        N + 1,
        "панель должна видеть {N} + sub"
    );

    // ── Память: RSS после загрузки 100k записей.
    let rss1 = rss_kb();
    let delta_mb = (rss1.saturating_sub(rss0)) as f64 / 1024.0;
    let line = format!(
        "память: RSS {:.1} МБ (дельта {delta_mb:.1} МБ на {N} записей; бюджет 150 МБ)",
        rss1 as f64 / 1024.0
    );
    println!("{line}");
    report.push(line);
    if delta_mb > 150.0 {
        failed.push("память");
    }

    // ── Кадр: построение дерева виджетов (обе панели, меню, тулбары).
    let _ = app.view_impl();
    let mut samples: Vec<f64> = (0..50)
        .map(|_| {
            let t = Instant::now();
            let _ = app.view_impl();
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    let frame = stats(&mut samples);
    row("кадр (view_impl, 100k записей)", frame, 16.0, &mut report);
    if frame.2 > 16.0 {
        failed.push("кадр");
    }

    // ── Отклик: типовые события UI (синхронная часть update_impl).
    // Клик-выбор строки.
    let mut samples: Vec<f64> = (0..50)
        .map(|i| {
            let t = Instant::now();
            let _ = app.update_impl(Message::Panel(
                0,
                PanelMsg::ListClick(i * 3 % N, false, false),
            ));
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    let click = stats(&mut samples);
    row("отклик: клик-выбор", click, 50.0, &mut report);
    if click.2 > 50.0 {
        failed.push("отклик-клик");
    }

    // Клавиша в адресной строке.
    let mut samples: Vec<f64> = (0..50)
        .map(|i| {
            let t = Instant::now();
            let _ = app.update_impl(Message::Panel(
                0,
                PanelMsg::AddressInput(format!("/tmp/abc{i}")),
            ));
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    let key = stats(&mut samples);
    row("отклик: клавиша (адрес)", key, 50.0, &mut report);
    if key.2 > 50.0 {
        failed.push("отклик-клавиша");
    }

    // Сортировка 100k (клик по заголовку колонки — самое тяжёлое событие).
    let mut samples: Vec<f64> = (0..10)
        .map(|_| {
            let t = Instant::now();
            let _ = app.update_impl(Message::Panel(0, PanelMsg::ListHeader(ColId::Size)));
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    let sort = stats(&mut samples);
    row("отклик: сортировка 100k", sort, 50.0, &mut report);
    if sort.2 > 50.0 {
        failed.push("отклик-сортировка");
    }

    // Вход в папку (штатное событие).
    let sub_idx = app.panels[0]
        .entries
        .iter()
        .position(|e| e.name == "sub")
        .expect("папка sub в листинге");
    let t = Instant::now();
    let _ = app.update_impl(Message::Panel(0, PanelMsg::ListActivate(sub_idx)));
    let t_act = t.elapsed().as_secs_f64() * 1e3;
    let line = format!("отклик: вход в папку: {t_act:.2} ms (бюджет 50 ms)");
    println!("{line}");
    report.push(line);
    if t_act > 50.0 {
        failed.push("отклик-вход");
    }

    // ── Итог.
    println!("\n══ ИТОГ ══");
    for l in &report {
        println!("{l}");
    }
    assert!(
        failed.is_empty(),
        "бюджеты не выдержаны: {}",
        failed.join(", ")
    );
}
