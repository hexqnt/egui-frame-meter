use std::time::Duration;

/// Положительный бюджет кадра. Нулевой интервал не задаёт допустимый бюджет.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameBudget {
    milliseconds: f32,
}

impl FrameBudget {
    /// Создаёт бюджет из положительного интервала.
    #[must_use]
    pub fn new(duration: Duration) -> Option<Self> {
        (!duration.is_zero()).then_some(Self {
            milliseconds: duration.as_secs_f32() * 1000.0,
        })
    }

    /// Возвращает бюджет в миллисекундах.
    #[must_use]
    pub fn milliseconds(self) -> f32 {
        self.milliseconds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_requires_positive_duration() {
        assert!(FrameBudget::new(Duration::ZERO).is_none());
        for duration in [Duration::from_nanos(1), Duration::MAX] {
            let milliseconds = FrameBudget::new(duration).unwrap().milliseconds();
            assert!(milliseconds.is_finite() && milliseconds > 0.0);
        }
    }
}
