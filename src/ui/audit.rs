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
    /// 运行时不需要布局审计；关闭后不登记矩形、不做额外文本排版。
    pub enabled: bool,
    pub case: String,
    pub viewport: [f32; 2],
    pub scale: f32,
    pub items: Vec<RectItem>,
    pub overflow: Vec<String>,
}

impl Audit {
    pub fn new(case: impl Into<String>, viewport: [f32; 2], scale: f32) -> Self {
        Self { enabled: true, case: case.into(), viewport, scale, items: Vec::new(), overflow: Vec::new() }
    }

    /// 运行时路径：关闭审计，避免每帧重复排版与记录所有控件矩形。
    pub fn runtime(case: impl Into<String>, viewport: [f32; 2], scale: f32) -> Self {
        Self { enabled: false, case: case.into(), viewport, scale, items: Vec::new(), overflow: Vec::new() }
    }

    pub fn push(&mut self, name: &str, rect: Rect) {
        if !self.enabled { return; }
        let (w, h) = (rect.width(), rect.height());
        let bad = !rect.min.x.is_finite() || !rect.min.y.is_finite() || !w.is_finite() || !h.is_finite()
            || w < 0.0 || h < 0.0;
        if bad {
            self.overflow.push(format!("BAD_RECT {} [{:.1},{:.1},{:.1},{:.1}]",
                name, rect.min.x, rect.min.y, w, h));
        }
        self.items.push(RectItem {
            name: name.to_owned(),
            x: rect.min.x, y: rect.min.y,
            w, h,
        });
    }

    pub fn check_text(&mut self, name: &str, text: &str, font: egui::FontId, width: f32, ctx: &egui::Context) {
        if !self.enabled { return; }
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
            if is_clipped(it, vw, vh) {
                errors.push(format!(
                    "CLIP {} [{:.1},{:.1},{:.1},{:.1}] vs {:.0}x{:.0}",
                    it.name, it.x, it.y, it.w, it.h, vw, vh
                ));
            }
        }
        // 按 y 排序后扫描：一旦后续矩形的 y 超过当前矩形下沿即可提前结束内层循环
        let mut order: Vec<usize> = (0..self.items.len()).collect();
        order.sort_by(|&a, &b| {
            self.items[a].y.partial_cmp(&self.items[b].y).unwrap_or(std::cmp::Ordering::Equal)
        });
        for i in 0..order.len() {
            let a = &self.items[order[i]];
            let a_bottom = a.y + a.h - 0.5;
            for &j in &order[i + 1..] {
                let b = &self.items[j];
                if b.y >= a_bottom { break; }
                if rects_overlap(a, b) {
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

fn is_clipped(it: &RectItem, vw: f32, vh: f32) -> bool {
    it.x < -0.5 || it.y < -0.5 || it.x + it.w > vw + 0.5 || it.y + it.h > vh + 0.5
}

fn rects_overlap(a: &RectItem, b: &RectItem) -> bool {
    let ox = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let oy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    ox > 0.5 && oy > 0.5
}

#[cfg(test)]
mod tests {
    use super::{is_clipped, rects_overlap, Audit, RectItem};

    fn item(name: &str, x: f32, y: f32, w: f32, h: f32) -> RectItem {
        RectItem { name: name.into(), x, y, w, h }
    }

    #[test]
    fn clipping_uses_half_pixel_tolerance() {
        assert!(!is_clipped(&item("a", 0.0, 0.0, 980.0, 640.0), 980.0, 640.0));
        assert!(!is_clipped(&item("a", -0.3, 0.0, 10.0, 10.0), 980.0, 640.0));
        assert!(is_clipped(&item("a", -1.0, 0.0, 10.0, 10.0), 980.0, 640.0));
        assert!(is_clipped(&item("a", 0.0, 0.0, 981.0, 10.0), 980.0, 640.0));
    }

    #[test]
    fn overlap_requires_both_axes_beyond_tolerance() {
        let a = item("a", 10.0, 10.0, 100.0, 20.0);
        assert!(!rects_overlap(&a, &item("touch", 110.0, 10.0, 50.0, 20.0)));
        assert!(!rects_overlap(&a, &item("edge", 109.7, 10.0, 50.0, 20.0)));
        assert!(rects_overlap(&a, &item("hit", 50.0, 15.0, 50.0, 20.0)));
    }

    #[test]
    fn push_rejects_invalid_rects() {
        let mut a = Audit::new("bad", [200.0, 100.0], 1.0);
        a.push("ok", egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(10.0, 10.0)));
        a.push("neg", egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(-5.0, 10.0)));
        a.push("nan", egui::Rect::from_min_size(egui::pos2(f32::NAN, 0.0), egui::vec2(10.0, 10.0)));
        assert_eq!(a.overflow.len(), 2);
        assert!(a.overflow.iter().all(|e| e.starts_with("BAD_RECT")));
    }

    #[test]
    fn finish_reports_overflow_clip_and_overlap() {
        let mut a = Audit::new("test", [200.0, 100.0], 1.0);
        a.push("ok", egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(50.0, 20.0)));
        a.push("clip", egui::Rect::from_min_size(egui::pos2(180.0, 0.0), egui::vec2(50.0, 20.0)));
        a.push("overlap", egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(20.0, 20.0)));
        a.overflow.push("TEXT_OVERFLOW fake".into());
        let rep = a.finish();
        assert!(!rep.pass);
        assert_eq!(rep.errors.len(), 3);
        assert!(rep.errors.iter().any(|e| e.starts_with("CLIP")));
        assert!(rep.errors.iter().any(|e| e.starts_with("OVERLAP")));
    }

    #[test]
    fn runtime_audit_skips_recording() {
        let mut a = Audit::runtime("runtime", [200.0, 100.0], 1.0);
        a.push("ignored", egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(10.0, 10.0)));
        assert!(a.items.is_empty());
        assert!(a.overflow.is_empty());
        assert!(a.finish().pass);
    }
}
