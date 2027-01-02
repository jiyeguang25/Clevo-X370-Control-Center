//! 绝对坐标自绘画布（980×640 逻辑像素，按 v6.1 黄金截图对齐），
//! 每个叶子控件独立登记矩形供 0 重叠/0 裁切审计。

use egui::{Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, vec2};

use crate::ui::audit::Audit;
use crate::ui::theme::{font, Palette, FS_BODY, R_BTN, R_CARD};

/// 允许整数/浮点字面量混用于坐标参数，减少 `.0` 噪声。
pub trait Num: Copy { fn n(self) -> f32; }
impl Num for f32 { fn n(self) -> f32 { self } }
impl Num for i32 { fn n(self) -> f32 { self as f32 } }
impl Num for u32 { fn n(self) -> f32 { self as f32 } }
impl Num for usize { fn n(self) -> f32 { self as f32 } }

pub struct Canvas<'a> {
    pub ui: &'a mut egui::Ui,
    pub pal: &'a Palette,
    pub audit: &'a mut Audit,
}

impl<'a> Canvas<'a> {
    pub fn new(ui: &'a mut egui::Ui, pal: &'a Palette, audit: &'a mut Audit) -> Self {
        Self { ui, pal, audit }
    }

    pub fn r(&self, x: impl Num, y: impl Num, w: impl Num, h: impl Num) -> Rect {
        Rect::from_min_size(Pos2::new(x.n(), y.n()), vec2(w.n(), h.n()))
    }

    /// 卡片背景（不登记为叶子，避免与内部文字误判重叠）
    pub fn panel(&mut self, x: impl Num, y: impl Num, w: impl Num, h: impl Num, fill: Option<Color32>) -> Rect {
        let r = self.r(x, y, w, h);
        self.ui.painter().rect_filled(r, R_CARD, fill.unwrap_or(self.pal.card));
        self.ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0_f32, self.pal.border), egui::StrokeKind::Inside);
        if self.pal.dark {
            self.ui.painter().line_segment(
                [Pos2::new(r.min.x + 10.0, r.min.y + 0.5), Pos2::new(r.max.x - 10.0, r.min.y + 0.5)],
                Stroke::new(0.8_f32, Color32::from_white_alpha(16)),
            );
        }
        r
    }

    pub fn text(&mut self, name: &str, x: impl Num, y: impl Num, w: impl Num, h: impl Num, s: &str,
                size: f32, color: Color32, mono: bool, align: Align2) -> Rect {
        let (r, w) = (self.r(x, y, w, h), w.n());
        let f = font(size, mono);
        self.audit.check_text(name, s, f.clone(), w, self.ui.ctx());
        let pos = match align {
            Align2::LEFT_TOP | Align2::RIGHT_TOP => Pos2::new(
                if align == Align2::LEFT_TOP { r.min.x } else { r.max.x }, r.min.y),
            _ => Pos2::new(
                if align == Align2::CENTER_CENTER { r.center().x }
                else if align == Align2::RIGHT_CENTER { r.max.x } else { r.min.x },
                r.center().y),
        };
        self.ui.painter().text(pos, align, s, f, color);
        self.audit.push(name, r);
        r
    }

    /// 统一数值步进器：− 数值 +，按钮与数值等宽对齐
    pub fn stepper(&mut self, name: &str, x: impl Num, y: impl Num, w: impl Num, h: impl Num,
                   value: &str, tip: &str) -> (bool, bool) {
        let (x, y, w, h) = (x.n(), y.n(), w.n(), h.n());
        let bw = 26.0_f32;
        let gap = 6.0_f32;
        let minus = self.chip(&format!("{}.minus", name), x, y, bw, h, "−", false, None, None);
        self.text_tip(&format!("{}.value", name), x + bw + gap, y, w - 2.0 * (bw + gap), h,
            value, 12.0, self.pal.text, true, Align2::CENTER_CENTER, tip);
        let plus = self.chip(&format!("{}.plus", name), x + w - bw, y, bw, h, "+", false, None, None);
        (minus, plus)
    }

    /// 文本 + hover 详情（长解释/长路径收进 Tooltip）
    pub fn text_tip(&mut self, name: &str, x: impl Num, y: impl Num, w: impl Num, h: impl Num,
                    s: &str, size: f32, color: Color32, mono: bool, align: Align2, tip: &str) -> Rect {
        let r = self.text(name, x, y, w, h, s, size, color, mono, align);
        self.ui.interact(r, self.ui.id().with(format!("{}.tip", name)), Sense::hover())
            .on_hover_text(tip);
        r
    }

    pub fn chip(&mut self, name: &str, x: impl Num, y: impl Num, w: impl Num, h: impl Num, label: &str,
                active: bool, fill: Option<Color32>, text_color: Option<Color32>) -> bool {
        self.chip_tip(name, x, y, w, h, label, active, fill, text_color, label)
    }

    /// 与 `chip` 相同，但悬停提示使用自定义文本。
    pub fn chip_tip(&mut self, name: &str, x: impl Num, y: impl Num, w: impl Num, h: impl Num, label: &str,
                    active: bool, fill: Option<Color32>, text_color: Option<Color32>, tip: &str) -> bool {
        let (r, w) = (self.r(x, y, w, h), w.n());
        let bg = fill.unwrap_or_else(|| if active { self.pal.accent } else { self.pal.card_alt });
        let border = if active { bg } else { self.pal.border };
        self.ui.painter().rect_filled(r, R_BTN, bg);
        self.ui.painter().rect_stroke(r, R_BTN, Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
        let f = font(FS_BODY, false);
        self.audit.check_text(name, label, f.clone(), w - 4.0, self.ui.ctx());
        let tc = text_color.unwrap_or_else(|| if active && fill.is_none() { self.pal.accent_text } else { self.pal.text });
        self.ui.painter().text(r.center(), Align2::CENTER_CENTER, label, f, tc);
        self.audit.push(name, r);
        let resp = self.ui.interact(r, self.ui.id().with(name), Sense::click());
        resp.clone().on_hover_text(tip);
        resp.clicked()
    }

    pub fn outlined_chip(&mut self, name: &str, x: impl Num, y: impl Num, w: impl Num, h: impl Num, label: &str) -> bool {
        let (r, w) = (self.r(x, y, w, h), w.n());
        self.ui.painter().rect_filled(r, R_BTN, self.pal.card);
        self.ui.painter().rect_stroke(r, R_BTN, Stroke::new(1.0_f32, self.pal.accent), egui::StrokeKind::Inside);
        let f = font(12.0, false);
        self.audit.check_text(name, label, f.clone(), w - 4.0, self.ui.ctx());
        self.ui.painter().text(r.center(), Align2::CENTER_CENTER, label, f, self.pal.accent);
        self.audit.push(name, r);
        let resp = self.ui.interact(r, self.ui.id().with(name), Sense::click());
        resp.clone().on_hover_text(label);
        resp.clicked()
    }

    pub fn bar(&mut self, name: &str, x: impl Num, y: impl Num, w: impl Num, h: impl Num, ratio: f32, color: Color32) -> Rect {
        let (r, w, h) = (self.r(x, y, w, h), w.n(), h.n());
        self.ui.painter().rect_filled(r, h * 0.5, self.pal.card_alt);
        let ratio = if ratio.is_finite() { ratio.clamp(0.0, 1.0) } else { 0.0 };
        let fw = w * ratio;
        if fw > 1.0 {
            self.ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(fw, h)), h * 0.5, color);
        }
        self.audit.push(name, r);
        r
    }

    pub fn toggle(&mut self, name: &str, x: impl Num, y: impl Num, w: impl Num, h: impl Num, on: bool) -> bool {
        let r = self.r(x, y, w, h);
        let hh = h.n();
        let resp = self.ui.interact(r, self.ui.id().with(name), Sense::click());
        resp.clone().on_hover_text(if on { "点击关闭" } else { "点击开启" });
        let clicked = resp.clicked();
        self.ui.painter().rect_filled(r, hh * 0.5, if on { self.pal.good } else { self.pal.card_alt });
        self.ui.painter().rect_stroke(r, hh * 0.5, Stroke::new(1.0_f32, self.pal.border), egui::StrokeKind::Inside);
        let cx = if on { r.max.x - hh * 0.5 } else { r.min.x + hh * 0.5 };
        self.ui.painter().circle_filled(Pos2::new(cx, r.center().y), hh * 0.5 - 2.0,
            Color32::from_gray(if self.pal.dark { 248 } else { 255 }));
        self.audit.push(name, r);
        clicked
    }

    pub fn line(&mut self, a: Pos2, b: Pos2, color: Color32, width: f32) {
        self.ui.painter().add(Shape::line_segment([a, b], Stroke::new(width, color)));
    }

    pub fn circle(&mut self, c: Pos2, radius: f32, fill: Color32, stroke: Option<Color32>) {
        let radius = if radius.is_finite() { radius.max(1.0) } else { 1.0 };
        let r = radius as usize;
        if let Some(s) = stroke {
            let ro = radius + 1.0;
            let ro_rect = self.r(c.x - ro, c.y - ro, ro * 2.0, ro * 2.0);
            super::assets::paint_disc(self.ui, ro_rect, ro as usize, s);
        }
        let rect = self.r(c.x - radius, c.y - radius, radius * 2.0, radius * 2.0);
        super::assets::paint_disc(self.ui, rect, r, fill);
    }

    /// 矢量对勾（不依赖字体 glyph，杜绝缺字形方块）
    pub fn icon_check(&mut self, center: Pos2, size: f32, color: Color32) {
        let s = size * 0.5;
        let w = (size * 0.16).max(1.4);
        let a = Pos2::new(center.x - s * 0.62, center.y + s * 0.02);
        let b = Pos2::new(center.x - s * 0.12, center.y + s * 0.46);
        let c = Pos2::new(center.x + s * 0.64, center.y - s * 0.46);
        self.ui.painter().line_segment([a, b], Stroke::new(w, color));
        self.ui.painter().line_segment([b, c], Stroke::new(w, color));
    }

    /// 矢量叉号（不依赖字体 glyph）
    pub fn icon_cross(&mut self, center: Pos2, size: f32, color: Color32) {
        let s = size * 0.40;
        let w = (size * 0.15).max(1.4);
        self.ui.painter().line_segment(
            [Pos2::new(center.x - s, center.y - s), Pos2::new(center.x + s, center.y + s)],
            Stroke::new(w, color));
        self.ui.painter().line_segment(
            [Pos2::new(center.x - s, center.y + s), Pos2::new(center.x + s, center.y - s)],
            Stroke::new(w, color));
    }

    /// 状态圆点（矢量圆）
    pub fn dot(&mut self, center: Pos2, radius: f32, color: Color32) {
        self.ui.painter().circle_filled(center, radius.max(0.5), color);
    }
}
