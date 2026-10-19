use std::time::Duration;

use egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, Widget,
};

use crate::{FrameBudget, FrameHistory};

const GRAY: Color32 = Color32::from_gray(140);
const INSET: f32 = 8.0;
const LABEL_HEIGHT: f32 = 22.0;
const MIN_SCALE_MS: f32 = 1000.0 / 30.0;

/// Компактный график времени кадра с текущим значением в миллисекундах.
///
/// Размещение и запрос перерисовки остаются задачей приложения.
///
/// ```
/// use std::time::Duration;
/// use egui_frame_meter::{FrameBudget, FrameHistory, FrameMeter};
///
/// let mut history: FrameHistory = FrameHistory::default();
/// let budget = FrameBudget::new(Duration::from_secs_f64(1.0 / 60.0)).unwrap();
/// # egui::__run_test_ui(|ui| {
/// history.update(ui.ctx());
/// ui.add(FrameMeter::new(&history).frame_budget(budget));
/// # });
/// ```
pub struct FrameMeter<'a, const N: usize = 240> {
    history: &'a FrameHistory<N>,
    size: Vec2,
    stroke: Stroke,
    background: Color32,
    minimum_scale_ms: f32,
    budget: Option<FrameBudget>,
    exceeded_color: Color32,
}

impl<'a, const N: usize> FrameMeter<'a, N> {
    /// Предпочтительный размер виджета с учётом внутренних отступов.
    pub const SIZE: Vec2 = Vec2::new(196.0, 80.0);

    /// Создаёт виджет, заимствующий историю замеров.
    #[must_use]
    pub fn new(history: &'a FrameHistory<N>) -> Self {
        Self {
            history,
            size: Self::SIZE,
            stroke: Stroke::new(1.0, GRAY),
            background: Color32::from_white_alpha(220),
            minimum_scale_ms: MIN_SCALE_MS,
            budget: None,
            exceeded_color: Color32::from_rgb(220, 80, 60),
        }
    }

    /// Включает линию бюджета и подсветку частей графика выше неё.
    #[must_use]
    pub fn frame_budget(mut self, budget: FrameBudget) -> Self {
        self.budget = Some(budget);
        self
    }

    /// Задаёт цвет превышений и полупрозрачной линии бюджета.
    #[must_use]
    pub fn exceeded_color(mut self, color: Color32) -> Self {
        self.exceeded_color = color;
        self
    }

    /// Задаёт желаемый размер; доступное место UI ограничивает фактический размер.
    #[must_use]
    pub fn size(mut self, size: Vec2) -> Self {
        self.size = size.max(Vec2::ZERO).min(Vec2::splat(f32::MAX));
        self
    }

    /// Задаёт толщину и цвет линии. Цвет также используется для подписи.
    #[must_use]
    pub fn stroke(mut self, stroke: impl Into<Stroke>) -> Self {
        self.stroke = stroke.into();
        self
    }

    /// Задаёт цвет фона; `Color32::TRANSPARENT` отключает заливку.
    #[must_use]
    pub fn background_color(mut self, color: Color32) -> Self {
        self.background = color;
        self
    }

    /// Задаёт нижнюю границу автоматического масштаба (по умолчанию 1/30 секунды).
    ///
    /// Пики по-прежнему расширяют масштаб; сверху остаётся запас 10 %. Нулевой интервал разрешает масштабирование по любым положительным замерам.
    #[must_use]
    pub fn minimum_scale(mut self, duration: Duration) -> Self {
        self.minimum_scale_ms = (duration.as_secs_f32() * 1000.0).max(f32::MIN_POSITIVE);
        self
    }

    fn sample_color(&self, exceeded: bool) -> Color32 {
        if exceeded {
            self.exceeded_color
        } else {
            self.stroke.color
        }
    }

    fn paint_segment(&self, painter: &Painter, start: Pos2, end: Pos2, budget_y: Option<f32>) {
        let paint = |start: Pos2, end: Pos2| {
            let stroke = Stroke::new(
                self.stroke.width,
                self.sample_color(budget_y.is_some_and(|y| start.y < y || end.y < y)),
            );
            painter.line_segment([start, end], stroke);
        };
        if let Some(y) =
            budget_y.filter(|&y| (start.y < y && end.y > y) || (start.y > y && end.y < y))
        {
            let fraction = (y - start.y) / (end.y - start.y);
            let crossing = Pos2::new(start.x + fraction * (end.x - start.x), y);
            paint(start, crossing);
            paint(crossing, end);
        } else {
            paint(start, end);
        }
    }

    fn show_statistics(&self, ui: &mut Ui) {
        if self.history.is_paused() {
            ui.label("Recording paused");
        }
        if let Some(stats) = self.history.statistics() {
            ui.label(format!("Samples: {}", stats.sample_count));
            ui.label(format!("Mean: {:.2} ms", stats.mean_ms));
            ui.label(format!("Max: {:.2} ms", stats.max_ms));
            ui.label(format!("p95: {:.2} ms", stats.p95_ms));
            ui.label(format!("p99: {:.2} ms", stats.p99_ms));
            if let Some(budget) = self.budget {
                ui.label(format!("Budget: {:.2} ms", budget.milliseconds()));
                if let Some(ratio) = self.history.within_budget_ratio(budget) {
                    ui.label(format!("Within budget: {:.1}%", ratio * 100.0));
                }
            }
        } else {
            ui.label("No samples");
        }
    }
}

impl<const N: usize> Widget for FrameMeter<'_, N> {
    fn ui(self, ui: &mut Ui) -> Response {
        let size = self.size.min(ui.available_size()).max(Vec2::ZERO);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let bounds = rect.shrink(INSET);
        if bounds.width() <= 0.0 || bounds.height() <= LABEL_HEIGHT {
            return response;
        }
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        painter.rect_filled(bounds.expand(4.0), 4.0, self.background);
        if self.history.is_paused() {
            painter.text(
                bounds.left_top(),
                Align2::LEFT_TOP,
                "Paused",
                FontId::monospace(12.0),
                self.stroke.color,
            );
        }
        let budget_ms = self.budget.map(FrameBudget::milliseconds);
        let latest = self.history.latest().unwrap_or(0.0);
        painter.text(
            bounds.right_top(),
            Align2::RIGHT_TOP,
            format!("{latest:.1} ms"),
            FontId::monospace(12.0),
            self.sample_color(budget_ms.is_some_and(|budget| latest > budget)),
        );

        let plot = Rect::from_min_max(bounds.min + Vec2::new(0.0, LABEL_HEIGHT), bounds.max);
        let minimum = budget_ms.map_or(self.minimum_scale_ms, |budget| {
            self.minimum_scale_ms.max(budget)
        });
        let ceiling = self.history.samples().fold(minimum, f32::max);
        let y = |milliseconds: f32| plot.bottom() - milliseconds / ceiling / 1.1 * plot.height();
        let budget_y = budget_ms.map(y);
        if let Some(budget_y) = budget_y {
            painter.line_segment(
                [
                    Pos2::new(plot.left(), budget_y),
                    Pos2::new(plot.right(), budget_y),
                ],
                Stroke::new(1.0, self.exceeded_color.gamma_multiply(0.5)),
            );
        }
        let step = plot.width() / N.saturating_sub(1).max(1) as f32;
        let start = plot.right() - self.history.len().saturating_sub(1) as f32 * step;
        let mut points = self
            .history
            .samples()
            .enumerate()
            .map(|(index, milliseconds)| Pos2::new(start + index as f32 * step, y(milliseconds)));
        // Сегменты разделяются на границе бюджета без промежуточного Vec.
        if let Some(mut previous) = points.next() {
            if self.history.len() == 1 {
                let color = self.sample_color(budget_y.is_some_and(|y| previous.y < y));
                painter.circle_filled(previous, self.stroke.width.max(1.0), color);
            }
            for point in points {
                self.paint_segment(&painter, previous, point, budget_y);
                previous = point;
            }
        }
        response.on_hover_ui(|ui| self.show_statistics(ui))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(add_contents: impl FnMut(&mut Ui)) -> Vec<egui::epaint::ClippedShape> {
        let mut output = egui::Context::default().run_ui(egui::RawInput::default(), add_contents);
        output.textures_delta.clear();
        output.shapes
    }

    fn history(milliseconds: impl IntoIterator<Item = u64>) -> FrameHistory {
        let mut history: FrameHistory = FrameHistory::default();
        for ms in milliseconds {
            history.push(Duration::from_millis(ms));
        }
        history
    }

    fn segments(
        shapes: &[egui::epaint::ClippedShape],
    ) -> impl Iterator<Item = (Rect, [Pos2; 2], Stroke)> + '_ {
        shapes.iter().filter_map(|shape| match shape.shape {
            egui::Shape::LineSegment { points, stroke } => Some((shape.clip_rect, points, stroke)),
            _ => None,
        })
    }

    #[test]
    fn custom_capacities_keep_finite_geometry_and_fill_the_plot() {
        check_capacity_geometry::<1>();
        check_capacity_geometry::<3>();
        check_capacity_geometry::<600>();
    }

    fn check_capacity_geometry<const N: usize>() {
        let mut history = FrameHistory::<N>::default();
        for _ in 0..N + 2 {
            history.push(Duration::from_millis(10));
        }
        let mut rect = Rect::NOTHING;
        let shapes = render(|ui| {
            rect = ui.add(FrameMeter::new(&history)).rect;
        });
        let bounds = rect.shrink(INSET);
        let mut segments = segments(&shapes);
        if N == 1 {
            assert!(segments.next().is_none());
            let center = shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Circle(circle) => Some(circle.center),
                _ => None,
            });
            let center = center.unwrap();
            assert!(center.is_finite());
            assert!((center.x - bounds.right()).abs() < 0.001);
        } else {
            let (_, first, _) = segments.next().unwrap();
            assert!((first[0].x - bounds.left()).abs() < 0.001);
            let mut last = first[1];
            let mut count = 1;
            for (_, points, _) in segments {
                assert!(points.into_iter().all(Pos2::is_finite));
                last = points[1];
                count += 1;
            }
            assert_eq!(count, N - 1);
            assert!((last.x - bounds.right()).abs() < 0.001);
        }
    }

    #[test]
    fn empty_and_single_sample_preserve_budget_colors_and_latest_label() {
        let budget = FrameBudget::new(Duration::from_millis(15)).unwrap();
        for (sample, with_budget, color) in [
            (None, false, Color32::GREEN),
            (None, true, Color32::GREEN),
            (Some(10), false, Color32::GREEN),
            (Some(10), true, Color32::GREEN),
            (Some(15), true, Color32::GREEN),
            (Some(20), true, Color32::RED),
        ] {
            let history = history(sample);
            let shapes = render(|ui| {
                let mut meter = FrameMeter::new(&history)
                    .stroke(Stroke::new(2.0, Color32::GREEN))
                    .exceeded_color(Color32::RED);
                if with_budget {
                    meter = meter.frame_budget(budget);
                }
                ui.add(meter);
            });
            assert_eq!(segments(&shapes).count(), usize::from(with_budget));
            let circles = shapes.iter().filter_map(|shape| match &shape.shape {
                egui::Shape::Circle(circle) => Some(circle.fill),
                _ => None,
            });
            assert!(circles.eq(sample.map(|_| color)));
            let labels = shapes.iter().filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some((text.galley.text(), text.fallback_color)),
                _ => None,
            });
            let latest = format!("{}.0 ms", sample.unwrap_or(0));
            assert!(labels.eq([(latest.as_str(), color)]));
        }
    }

    #[test]
    fn budget_splits_crossings_and_colors_only_exceeding_parts() {
        let normal = Stroke::new(2.0, Color32::GREEN);
        let exceeded = Color32::RED;
        let budget = FrameBudget::new(Duration::from_millis(15)).unwrap();
        for samples in [[10, 20, 10], [15, 20, 15]] {
            let history = history(samples);
            let shapes = render(|ui| {
                ui.add(
                    FrameMeter::new(&history)
                        .frame_budget(budget)
                        .stroke(normal)
                        .exceeded_color(exceeded)
                        .minimum_scale(Duration::ZERO),
                );
            });
            let mut segments = segments(&shapes);
            let (_, baseline, baseline_stroke) = segments.next().unwrap();
            assert_eq!(baseline_stroke.color, exceeded.gamma_multiply(0.5));
            assert_eq!(baseline[0].y, baseline[1].y);
            let mut red_count = 0;
            let mut green_count = 0;
            for (_, points, stroke) in segments {
                assert!(points.iter().all(|point| point.is_finite()));
                if stroke.color == exceeded {
                    assert!(points.iter().all(|point| point.y <= baseline[0].y));
                    red_count += 1;
                } else {
                    assert_eq!(stroke, normal);
                    assert!(points.iter().all(|point| point.y >= baseline[0].y));
                    green_count += 1;
                }
            }
            assert_eq!(red_count, 2);
            assert_eq!(green_count, if samples[0] == 10 { 2 } else { 0 });
        }
    }

    #[test]
    fn zero_scale_and_extreme_samples_keep_finite_geometry_and_visible_budget() {
        let tiny = Duration::from_nanos(1);
        for (sample_count, sample, budget) in [
            (1, tiny, Some(tiny)),
            (1, tiny, Some(Duration::MAX)),
            (2, tiny, None),
            (2, Duration::MAX, None),
        ] {
            let mut history: FrameHistory = FrameHistory::default();
            for _ in 0..sample_count {
                history.push(sample);
            }
            let shapes = render(|ui| {
                let mut meter = FrameMeter::new(&history).minimum_scale(Duration::ZERO);
                if let Some(duration) = budget {
                    meter = meter.frame_budget(FrameBudget::new(duration).unwrap());
                }
                ui.add(meter);
            });
            let mut count = 0;
            for (clip_rect, points, _) in segments(&shapes) {
                assert!(points.into_iter().all(Pos2::is_finite));
                if budget.is_some() {
                    assert!(points[0].y >= clip_rect.top());
                    assert!(points[0].y <= clip_rect.bottom());
                }
                count += 1;
            }
            assert_eq!(count, 1);
        }
        egui::__run_test_ui(|ui| {
            let history: FrameHistory = FrameHistory::default();
            let response = ui.add(FrameMeter::new(&history).minimum_scale(Duration::ZERO));
            assert!(response.rect.is_finite());
            ui.add(FrameMeter::new(&history).size(Vec2::ZERO));
        });
    }

    #[test]
    fn tooltip_shows_statistics_budget_and_pause_state() {
        let mut history = history([10, 20]);
        history.set_paused(true);
        let shapes = render(|ui| {
            FrameMeter::new(&history)
                .frame_budget(FrameBudget::new(Duration::from_millis(15)).unwrap())
                .show_statistics(ui);
        });
        for label in [
            "Recording paused",
            "Samples: 2",
            "Mean: 15.00 ms",
            "Max: 20.00 ms",
            "p95: 20.00 ms",
            "p99: 20.00 ms",
            "Budget: 15.00 ms",
            "Within budget: 50.0%",
        ] {
            assert!(
                shapes.iter().any(|shape| {
                    matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == label)
                }),
                "Missing label: {label}"
            );
        }
    }

    #[test]
    fn configured_meter_renders_scaled_samples_with_selected_style() {
        let history = history([10, 20]);
        let size = Vec2::new(280.0, 100.0);
        let stroke = Stroke::new(2.0, Color32::LIGHT_GREEN);
        let background = Color32::DARK_BLUE;
        let mut rect = Rect::NOTHING;
        let shapes = render(|ui| {
            rect = ui
                .add(
                    FrameMeter::new(&history)
                        .size(size)
                        .stroke(stroke)
                        .background_color(background)
                        .minimum_scale(Duration::from_millis(40)),
                )
                .rect;
        });
        assert_eq!(rect.size(), size);
        assert!(shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Rect(rect) if rect.fill == background)
        }));
        let mut segments = segments(&shapes);
        let (_, points, actual_stroke) = segments.next().unwrap();
        assert_eq!(segments.next(), None);
        assert_eq!(actual_stroke, stroke);
        let bounds = rect.shrink(INSET);
        let plot_height = bounds.height() - LABEL_HEIGHT;
        assert!((points[1].x - bounds.right()).abs() < 0.001);
        for (point, fraction) in points.into_iter().zip([0.25, 0.5]) {
            let expected_y = bounds.bottom() - fraction / 1.1 * plot_height;
            assert!((point.y - expected_y).abs() < 0.001);
        }
    }

    #[test]
    fn justified_layout_preserves_requested_paint_size() {
        let history = history([10, 20]);
        let size = Vec2::new(120.0, 64.0);
        for direction in [egui::Direction::TopDown, egui::Direction::LeftToRight] {
            let mut response_rect = Rect::NOTHING;
            let shapes = render(|ui| {
                ui.with_layout(egui::Layout::centered_and_justified(direction), |ui| {
                    response_rect = ui.add(FrameMeter::new(&history).size(size)).rect;
                });
            });
            assert!(response_rect.width() > size.x);
            assert!(response_rect.height() > size.y);
            let background = shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect) => Some(rect.rect),
                    _ => None,
                })
                .unwrap();
            assert_eq!(background.size(), size - Vec2::splat(8.0));
            assert_eq!(background.center(), response_rect.center());
            let (clip_rect, _, _) = segments(&shapes).next().unwrap();
            assert_eq!(clip_rect.size(), size);
            assert_eq!(clip_rect.center(), response_rect.center());
        }
    }
}
