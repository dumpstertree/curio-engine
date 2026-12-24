use crate::theme;
use crate::yaml::{SpanKind, Spans};
use eframe::egui::{text::LayoutJob, FontId, Galley, TextFormat, Ui};
use std::sync::Arc;

/// What drawing the open text file needs from one frame to the next.
#[derive(Default)]
pub struct TextView {
    /// A line to bring into view and put the cursor on.
    pub go_to: Option<usize>,
    // colouring a long file each frame would be slow, so the last result is kept
    text: String,
    is_yaml: bool,
    job: LayoutJob,
}

impl TextView {
    /// The coloured text, laid out without wrapping so a row is always a line.
    pub fn layout(&mut self, ui: &Ui, text: &str, is_yaml: bool, font: &FontId) -> Arc<Galley> {
        if self.text != text || self.is_yaml != is_yaml || self.job.text.len() != text.len() || self.job.sections.is_empty() {
            self.text = text.to_string();
            self.is_yaml = is_yaml;
            self.job = LayoutJob::default();
            for (range, kind) in if is_yaml { Spans::of(text) } else { vec![(0..text.len(), SpanKind::Value)] } {
                let color = match kind {
                    SpanKind::Key => theme::ACCENT,
                    SpanKind::Value => theme::TEXT_PRIMARY,
                    SpanKind::Comment => theme::TEXT_MUTED,
                };
                self.job
                    .append(&text[range], 0.0, TextFormat::simple(font.clone(), color));
            }
            if text.is_empty() {
                self.job
                    .append("", 0.0, TextFormat::simple(font.clone(), theme::TEXT_PRIMARY));
            }
            self.job.wrap.max_width = f32::INFINITY;
        }
        ui.fonts(|f| f.layout_job(self.job.clone()))
    }
}
