//! Компактный egui-виджет для наблюдения за интервалами между кадрами.
//!
//! История хранит последние `N` кадров в фиксированном буфере (по умолчанию 240). Приложение самостоятельно управляет частотой перерисовки.
//!
//! ```
//! use egui_frame_meter::{FrameHistory, FrameMeter};
//!
//! let mut history: FrameHistory = FrameHistory::default();
//! # egui::__run_test_ui(|ui| {
//! history.update(ui.ctx());
//! ui.add(FrameMeter::new(&history));
//! ui.ctx().request_repaint();
//! # });
//! ```

mod budget;
mod history;
mod widget;

pub use budget::FrameBudget;
pub use history::{FrameHistory, FrameStatistics};
pub use widget::FrameMeter;
