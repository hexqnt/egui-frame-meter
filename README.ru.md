# egui-frame-meter

[English](./README.md) · [Русский](./README.ru.md)

[![crates.io](https://img.shields.io/crates/v/egui-frame-meter.svg)](https://crates.io/crates/egui-frame-meter)
[![docs.rs](https://docs.rs/egui-frame-meter/badge.svg)](https://docs.rs/egui-frame-meter)
[![CI](https://github.com/hexqnt/egui-frame-meter/actions/workflows/ci.yml/badge.svg)](https://github.com/hexqnt/egui-frame-meter/actions/workflows/ci.yml)

[![poster](https://raw.githubusercontent.com/hexqnt/egui-frame-meter/main/poster/poster.png)]

Компактный график времени кадра для egui 0.37: текущее значение в миллисекундах, автоматический масштаб и история последних 240 кадров по умолчанию. Замеры хранятся в фиксированном буфере без heap-аллокаций.

- Настраиваемые ёмкость истории, размер графика, цвета и минимальный масштаб.
- Линия бюджета кадра с подсветкой превышений.
- Статистика при наведении: среднее, максимум, p95, p99 и процент замеров в пределах бюджета.
- Пауза, возобновление и очистка без пересоздания истории.

Используется последняя стабильная версия Rust. Шрифты egui предоставляет приложение; библиотека не включает стандартные features egui.

## Использование

```toml
[dependencies]
egui = "0.37"
egui-frame-meter = "0.1"
```

История хранится в состоянии приложения:

```rust
use egui_frame_meter::{FrameHistory, FrameMeter};

let mut history: FrameHistory = FrameHistory::default();
```

Другую фиксированную ёмкость можно выбрать через `FrameHistory::<600>::default()`. Размер должен быть больше нуля и не меняется во время работы; хранение остаётся без heap-аллокаций. `FrameMeter::new(&history)` выводит размер из типа истории.

При построении UI каждого кадра история обновляется и отображается:

```rust
history.update(ui.ctx());
ui.add(FrameMeter::new(&history));
ui.ctx().request_repaint();
```

`update` записывает `egui::InputState::unstable_dt`, включая VSync и ожидание ввода, пропуская стартовый кадр и повторные layout-проходы. Для непрерывного мониторинга нужен запрос перерисовки. Собственные замеры можно добавлять через `history.push(duration)` с `std::time::Duration`; при сочетании обоих источников история будет содержать замеры из каждого из них.

## Бюджет кадра и внешний вид

```rust
use std::time::Duration;
use egui_frame_meter::FrameBudget;

let budget = FrameBudget::new(Duration::from_secs_f64(1.0 / 60.0)).unwrap();
ui.add(
    FrameMeter::new(&history)
        .frame_budget(budget)
        .size(egui::vec2(260.0, 96.0))
        .stroke(egui::Stroke::new(1.5, egui::Color32::LIGHT_BLUE))
        .background_color(egui::Color32::from_black_alpha(180))
        .exceeded_color(egui::Color32::LIGHT_RED)
        .minimum_scale(Duration::from_millis(34)),
);
```

`FrameBudget::new` отклоняет нулевой интервал. Замеры, равные бюджету, считаются укладывающимися в него. Масштаб графика учитывает заданный минимум и бюджет, расширяется под пики и оставляет сверху запас 10%. `minimum_scale(Duration::ZERO)` разрешает масштабирование по любым положительным замерам. Размер виджета по умолчанию — 196 × 80 точек; доступное место UI ограничивает запрошенный размер.

## Запись и статистика

```rust
history.set_paused(true);
history.set_paused(false);
history.clear();

if let Some(stats) = history.statistics() {
    let mean_ms = stats.mean_ms;
    let p99_ms = stats.p99_ms;
}
let within_budget = history.within_budget_ratio(budget);
```

Пауза сохраняет накопленные замеры и останавливает оба источника: `update` и `push`. Первый `update` после возобновления пропускается, чтобы исключить интервал паузы. `clear` очищает замеры и учёт кадров, сохраняя состояние паузы.

Статистика описывает текущее окно истории и возвращает `None` для пустой истории. Перцентили вычисляются методом ближайшего ранга. Расчёт статистики сортирует копию на стеке за O(n log n), поэтому вызывайте его по необходимости; виджет делает это только для подсказки при наведении. Большая ёмкость увеличивает расход стека. `within_budget_ratio` возвращает долю от 0 до 1. `samples()` обходит замеры от старого к новому, а `latest()` возвращает последний замер; оба метода используют миллисекунды.

## Разработка

```sh
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

## Публикация

Добавьте API-токен crates.io с правом публикации `egui-frame-meter` в секрет Actions репозитория `CARGO_REGISTRY_TOKEN`. Обновите версию в `Cargo.toml` и `Cargo.lock`, закоммитьте изменения и отправьте соответствующий тег:

```sh
git tag v0.1.0
git push origin v0.1.0
```

Workflow `Publish to crates.io` проверяет совпадение тега с версией пакета, запускает проверку форматирования, Clippy, тесты и пробную публикацию, затем публикует crate. Для каждого релиза используйте новую версию и соответствующий тег.

Лицензия: MIT OR Apache-2.0.
