use std::time::Duration;

use crate::FrameBudget;

/// Статистика текущего окна истории; длительности выражены в миллисекундах.
///
/// Перцентили используют ближайший ранг: отсчёт с номером `ceil(p × n)` в упорядоченной выборке. На короткой истории p99 близок к максимуму.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameStatistics {
    /// Число замеров в текущем окне.
    pub sample_count: usize,
    /// Среднее время кадра в миллисекундах.
    pub mean_ms: f32,
    /// Максимальное время кадра в миллисекундах.
    pub max_ms: f32,
    /// 95-й перцентиль времени кадра в миллисекундах.
    pub p95_ms: f32,
    /// 99-й перцентиль времени кадра в миллисекундах.
    pub p99_ms: f32,
}

/// История интервалов между последними `N` кадрами без выделения памяти в куче.
///
/// Размер задаётся при компиляции и должен быть ненулевым; по умолчанию — 240.
///
/// ```
/// use egui_frame_meter::FrameHistory;
///
/// let history = FrameHistory::<600>::default();
/// assert_eq!(FrameHistory::<600>::CAPACITY, 600);
/// assert!(history.is_empty());
/// ```
pub struct FrameHistory<const N: usize = 240> {
    samples: [f32; N],
    next: usize,
    len: usize,
    frame: Option<u64>,
    paused: bool,
}

impl<const N: usize> Default for FrameHistory<N> {
    fn default() -> Self {
        const { assert!(N > 0, "Frame history capacity must be greater than zero") };
        Self {
            samples: [0.0; N],
            next: 0,
            len: 0,
            frame: None,
            paused: false,
        }
    }
}

impl<const N: usize> FrameHistory<N> {
    /// Максимальное число сохранённых замеров.
    pub const CAPACITY: usize = N;

    fn push_ms(&mut self, milliseconds: f32) {
        self.samples[self.next] = milliseconds;
        self.next = (self.next + 1) % Self::CAPACITY;
        self.len = (self.len + 1).min(Self::CAPACITY);
    }

    /// Число сохранённых замеров.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Проверяет, есть ли в истории замеры.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Приостанавливает или возобновляет запись обоих источников замеров.
    ///
    /// Смена состояния сбрасывает учёт кадров: первый `update` после возобновления пропускается, чтобы не записывать интервал паузы.
    pub fn set_paused(&mut self, paused: bool) {
        if self.paused != paused {
            self.paused = paused;
            self.frame = None;
        }
    }

    /// Возвращает состояние паузы записи.
    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Вычисляет статистику без heap-аллокаций; пустая история возвращает `None`.
    ///
    /// Сортирует копию отсчётов на стеке за O(n log n). Вызывайте по необходимости, например при наведении на виджет.
    #[must_use]
    pub fn statistics(&self) -> Option<FrameStatistics> {
        if self.is_empty() {
            return None;
        }
        let mut sorted = self.samples;
        let sorted = &mut sorted[..self.len];
        sorted.sort_unstable_by(f32::total_cmp);
        let sum: f64 = sorted.iter().map(|&value| f64::from(value)).sum();
        // Среднее конечных положительных f32 лежит в том же диапазоне.
        #[allow(clippy::cast_possible_truncation)]
        let mean_ms = (sum / self.len as f64) as f32;
        Some(FrameStatistics {
            sample_count: self.len,
            mean_ms,
            max_ms: sorted[self.len - 1],
            p95_ms: sorted[(self.len * 95).div_ceil(100) - 1],
            p99_ms: sorted[(self.len * 99).div_ceil(100) - 1],
        })
    }

    /// Возвращает долю замеров в пределах бюджета (от 0 до 1); пустая история возвращает `None`.
    #[must_use]
    pub fn within_budget_ratio(&self, budget: FrameBudget) -> Option<f32> {
        (!self.is_empty()).then(|| {
            let count = self
                .samples()
                .filter(|&ms| ms <= budget.milliseconds())
                .count();
            count as f32 / self.len as f32
        })
    }

    /// Очищает историю и сбрасывает учёт кадров egui за O(1).
    ///
    /// Следующий вызов `update` снова пропустит стартовый кадр. Состояние паузы сохраняется.
    pub fn clear(&mut self) {
        self.next = 0;
        self.len = 0;
        self.frame = None;
    }

    /// Добавляет собственный замер, например время работы CPU или GPU. Нулевой интервал и замеры во время паузы пропускаются.
    ///
    /// Не участвует в учёте кадров egui: каждый ненулевой вызов добавляет замер. При совместном использовании с `update` в истории будут оба источника.
    pub fn push(&mut self, duration: Duration) {
        if !self.paused && !duration.is_zero() {
            self.push_ms(duration.as_secs_f32() * 1000.0);
        }
    }

    /// Возвращает последний замер в миллисекундах.
    #[must_use]
    pub fn latest(&self) -> Option<f32> {
        self.samples().next_back()
    }

    /// Возвращает время кадра в миллисекундах от старого к новому.
    pub fn samples(&self) -> impl DoubleEndedIterator<Item = f32> + '_ {
        let (head, tail) = self.samples[..self.len].split_at(self.next);
        tail.iter().chain(head).copied()
    }

    fn record(&mut self, frame: u64, seconds: f32) {
        if self.paused || self.frame == Some(frame) {
            return;
        }
        let milliseconds = seconds * 1000.0;
        // Первый кадр не имеет измеренного интервала; повторные layout-проходы не добавляют отсчёт.
        if self.frame.replace(frame).is_some() && milliseconds.is_finite() && milliseconds > 0.0 {
            self.push_ms(milliseconds);
        }
    }

    /// Считывает интервал из egui один раз за кадр, пропуская стартовый кадр.
    ///
    /// Включает ожидание `VSync` и паузы между перерисовками; не измеряет отдельно CPU или GPU.
    pub fn update(&mut self, context: &egui::Context) {
        self.record(
            context.cumulative_frame_nr(),
            context.input(|input| input.unstable_dt),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statistics_cover_empty_single_and_wrapped_windows() {
        let mut history: FrameHistory = FrameHistory::default();
        let budget = FrameBudget::new(Duration::from_millis(120)).unwrap();
        assert_eq!(history.statistics(), None);
        assert_eq!(history.within_budget_ratio(budget), None);
        history.push(Duration::from_millis(7));
        assert_eq!(
            history.statistics(),
            Some(FrameStatistics {
                sample_count: 1,
                mean_ms: 7.0,
                max_ms: 7.0,
                p95_ms: 7.0,
                p99_ms: 7.0,
            })
        );
        history.clear();
        for ms in 1..=480 {
            history.push(Duration::from_millis(ms));
        }
        assert_eq!(
            history.statistics(),
            Some(FrameStatistics {
                sample_count: 240,
                mean_ms: 360.5,
                max_ms: 480.0,
                p95_ms: 468.0,
                p99_ms: 478.0,
            })
        );
        assert_eq!(history.within_budget_ratio(budget), Some(0.0));
        history.clear();
        for ms in [120, 121, 119, 240] {
            history.push(Duration::from_millis(ms));
        }
        assert_eq!(history.within_budget_ratio(budget), Some(0.5));
        assert!(history.samples().eq([120.0, 121.0, 119.0, 240.0]));
        history.clear();
        for _ in 0..FrameHistory::<240>::CAPACITY {
            history.push(Duration::MAX);
        }
        let stats = history.statistics().unwrap();
        assert!(stats.mean_ms.is_finite());
        assert_eq!(stats.mean_ms, stats.max_ms);
    }

    #[test]
    fn pause_preserves_samples_and_skips_resume_interval() {
        let mut history: FrameHistory = FrameHistory::default();
        assert!(!history.is_paused());
        history.record(0, 0.016);
        history.record(1, 0.016);
        history.set_paused(true);
        history.push(Duration::from_secs(1));
        history.record(2, 1.0);
        assert!(history.is_paused());
        assert!(history.samples().eq([16.0]));
        history.set_paused(false);
        history.record(3, 10.0);
        history.set_paused(false);
        history.record(3, 10.0);
        history.record(4, 0.032);
        history.push(Duration::from_millis(8));
        assert!(history.samples().eq([16.0, 32.0, 8.0]));
        history.set_paused(true);
        history.clear();
        assert!(history.is_paused());
        history.push(Duration::from_millis(4));
        assert!(history.is_empty());
        history.set_paused(false);
        history.push(Duration::from_millis(4));
        assert!(history.samples().eq([4.0]));
    }

    #[test]
    fn history_keeps_latest_frames_in_order() {
        check_history_order::<1>();
        check_history_order::<3>();
        check_history_order::<240>();
        check_history_order::<600>();
    }

    fn check_history_order<const N: usize>() {
        let mut history = FrameHistory::<N>::default();
        assert_eq!(history.samples().count(), 0);
        for index in 1..=N * 3 + 17 {
            history.push_ms(index as f32);
            let end = index + 1;
            let start = end.saturating_sub(N).max(1);
            assert!(history.samples().eq((start..end).map(|n| n as f32)));
            assert_eq!(history.samples().next_back(), Some(index as f32));
        }
        let statistics = history.statistics().unwrap();
        assert_eq!(statistics.sample_count, N);
        assert_eq!(statistics.max_ms, history.latest().unwrap());
        history.clear();
        assert!(history.is_empty());
        history.push(Duration::from_millis(8));
        assert!(history.samples().eq([8.0]));
    }

    #[test]
    fn recording_skips_startup_duplicate_passes_and_invalid_intervals() {
        let mut history: FrameHistory = FrameHistory::default();
        history.record(0, 0.016);
        history.record(0, 0.016);
        assert_eq!(history.samples().count(), 0);
        history.record(1, 0.016);
        history.record(1, 0.032);
        assert!(history.samples().eq([16.0]));
        for (frame, seconds) in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::MAX]
            .into_iter()
            .enumerate()
        {
            history.record(frame as u64 + 2, seconds);
            history.record(frame as u64 + 2, 0.064);
        }
        history.record(7, 0.032);
        assert!(history.samples().eq([16.0, 32.0]));
    }

    #[test]
    fn manual_samples_accept_duration_without_startup_or_frame_deduplication() {
        let mut history: FrameHistory = FrameHistory::default();
        assert!(history.is_empty());
        assert_eq!(history.latest(), None);
        history.push(Duration::ZERO);
        assert!(history.is_empty());
        history.record(0, f32::NAN);
        for _ in 0..2 {
            history.push(Duration::from_millis(16));
        }
        history.record(0, 0.032);
        assert_eq!(history.len(), 2);
        assert!(history.samples().eq([16.0, 16.0]));
        history.record(1, 0.008);
        assert!(history.samples().eq([16.0, 16.0, 8.0]));
        history.push(Duration::MAX);
        assert!(history.latest().is_some_and(f32::is_finite));
    }

    #[test]
    fn clear_resets_wrapped_history_and_egui_frame_tracking() {
        let mut history: FrameHistory = FrameHistory::default();
        for frame in 0..=FrameHistory::<240>::CAPACITY as u64 + 3 {
            history.record(frame, 0.016);
        }
        assert_eq!(history.len(), FrameHistory::<240>::CAPACITY);
        history.clear();
        assert!(history.is_empty());
        assert_eq!(history.latest(), None);
        history.record(1000, 0.032);
        assert!(history.is_empty());
        history.record(1001, 0.032);
        assert!(history.samples().eq([32.0]));
        history.clear();
        history.push(Duration::from_millis(8));
        assert!(history.samples().eq([8.0]));
    }
}
