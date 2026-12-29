//! 极值布局审计：记录每个实际绘制的控件/文本矩形，检测重叠与裁切。

use egui::Rect;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RectItem {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AuditReport {
    pub case: String,
    pub viewport: [f32; 2],
    pub scale: f32,
    pub items: Vec<RectItem>,
    pub errors: Vec<String>,
    pub pass: bool,
}

#[derive(Debug, Default)]
pub struct Audit {
    pub case: String,
    pub viewport: [f32; 2],
    pub scale: f32,
    pub items: Vec<RectItem>,
    pub overflow: Vec<String>,
}

impl Audit {
    pub fn new(case: impl Into<String>, viewport: [f32; 2], scale: f32) -> Self {
        Self { case: case.into(), viewport, scale, items: Vec::new(), overflow: Vec::new() }
    }

    pub fn push(&mut self, name: &str, rect: Rect) {
        self.items.push(RectItem {
            name: name.to_owned(),
            x: rect.min.x, y: rect.min.y,
            w: rect.width(), h: rect.height(),
        });
    }

    pub fn check_text(&mut self, name: &str, text: &str, font: egui::FontId, width: f32, ctx: &egui::Context) {
        let galley = ctx.fonts(|f| f.layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE));
        let text_w = galley.size().x;
        if text_w > width + 0.5 {
            self.overflow.push(format!("TEXT_OVERFLOW {} \"{}\" {:.1}>{:.1}", name, text, text_w, width));
        }
    }

    pub fn finish(&self) -> AuditReport {
        let mut errors = self.overflow.clone();
        let (vw, vh) = (self.viewport[0], self.viewport[1]);
        for it in &self.items {
            if it.x < -0.5 || it.y < -0.5 || it.x + it.w > vw + 0.5 || it.y + it.h > vh + 0.5 {
                errors.push(format!(
                    "CLIP {} [{:.1},{:.1},{:.1},{:.1}] vs {:.0}x{:.0}",
                    it.name, it.x, it.y, it.w, it.h, vw, vh
                ));
            }
        }
        for (i, a) in self.items.iter().enumerate() {
            for b in &self.items[i + 1..] {
                let ox = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
                let oy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
                if ox > 0.5 && oy > 0.5 {
                    errors.push(format!("OVERLAP {} x {}", a.name, b.name));
                }
            }
        }
        let pass = errors.is_empty();
        AuditReport {
            case: self.case.clone(),
            viewport: self.viewport,
            scale: self.scale,
            items: self.items.clone(),
            errors,
            pass,
        }
    }
}

