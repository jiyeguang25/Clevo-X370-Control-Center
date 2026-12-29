//! 轻量自绘控件原语：所有叶子控件自动写入几何审计（0 重叠 / 0 文本溢出）。

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, vec2};

use crate::ui::audit::Audit;
use crate::ui::theme::{font, Palette};

pub struct Painter<'a> {
    pub ui: &'a mut egui::Ui,
    pub pal: &'a Palette,
    pub audit: &'a mut Audit,
}

impl<'a> Painter<'a> {
    pub fn new(ui: &'a mut egui::Ui, pal: &'a Palette, audit: &'a mut Audit) -> Self {
        Self { ui, pal, audit }
    }

    /// 卡片容器（背景不计入叶子审计）
    pub fn card(&mut self, w: f32, h: f32, fill: Option<Color32>) -> Rect {
        let bg = fill.unwrap_or(self.pal.card);
        let (rect, _) = self.ui.allocate_exact_size(vec2(w, h), Sense::hover());
        self.ui.painter().rect_filled(rect, 8.0, bg);
        self.ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0_f32, self.pal.border), egui::StrokeKind::Inside);
        rect
    }

    pub fn text(&mut self, name: &str, text: impl Into<String>, size: f32, color: Color32, mono: bool) -> Rect {
        let s = text.into();
        let f = font(size, mono);
        self.audit.check_text(name, &s, f.clone(), self.ui.available_width(), self.ui.ctx());
        let resp = self.ui.add_sized([self.ui.available_width().max(1.0), size + 5.0], egui::Label::new(egui::RichText::new(&s).font(f).color(color)));
        self.audit.push(name, resp.rect);
        resp.rect
    }

    pub fn text_w(&mut self, name: &str, text: impl Into<String>, w: f32, size: f32, color: Color32, mono: bool) -> Rect {
        let s = text.into();
        let f = font(size, mono);
        self.audit.check_text(name, &s, f.clone(), w, self.ui.ctx());
        let resp = self.ui.add_sized([w, size + 5.0], egui::Label::new(egui::RichText::new(&s).font(f).color(color)));
        self.audit.push(name, resp.rect);
        resp.rect
    }

    pub fn gap(&mut self, h: f32) {
        self.ui.add_space(h);
    }

    /// 胶囊按钮：active 时紫色填充
    pub fn chip(&mut self, name: &str, label: &str, active: bool, w: f32, h: f32) -> bool {
        let r = self.ui.allocate_exact_size(vec2(w, h), Sense::click()).0;
        let fill = if active { self.pal.accent } else { self.pal.card_alt };
        let stroke = if active { self.pal.accent } else { self.pal.border };
        self.ui.painter().rect_filled(r, 6.0, fill);
        self.ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0_f32, stroke), egui::StrokeKind::Inside);
        let f = font(11.5, false);
        self.audit.check_text(name, label, f.clone(), w - 4.0, self.ui.ctx());
        self.ui.painter().text(r.center(), Align2::CENTER_CENTER, label, f,
            if active { self.pal.accent_text } else { self.pal.text });
        self.audit.push(name, r);
        self.ui.interact(r, self.ui.id().with(name), Sense::click()).clicked()
    }

    /// 进度条（写入审计）
    pub fn bar(&mut self, name: &str, w: f32, h: f32, ratio: f32, color: Color32) {
        let r = self.ui.allocate_exact_size(vec2(w, h), Sense::hover()).0;
        self.ui.painter().rect_filled(r, h * 0.5, self.pal.card_alt);
        let fw = (w * ratio.clamp(0.0, 1.0)).max(0.0);
        if fw > 1.0 {
            self.ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(fw, h)), h * 0.5, color);
        }
        self.audit.push(name, r);
    }

    /// ToggleSwitch
    pub fn toggle(&mut self, name: &str, on: bool, w: f32, h: f32) -> bool {
        let r = self.ui.allocate_exact_size(vec2(w, h), Sense::click()).0;
        let clicked = self.ui.interact(r, self.ui.id().with(name), Sense::click()).clicked();
        let bg = if on { self.pal.good } else { self.pal.card_alt };
        self.ui.painter().rect_filled(r, h * 0.5, bg);
        self.ui.painter().rect_stroke(r, h * 0.5, Stroke::new(1.0_f32, self.pal.border), egui::StrokeKind::Inside);
        let rad = h * 0.5 - 2.0;
        let cx = if on { r.max.x - h * 0.5 } else { r.min.x + h * 0.5 };
        self.ui.painter().circle_filled(Pos2::new(cx, r.center().y), rad, Color32::from_gray(if self.pal.dark { 245 } else { 255 }));
        self.audit.push(name, r);
        clicked
    }

    /// 在指定绝对矩形绘制文本（不占 egui 光标），用于密集对齐布局
    pub fn text_at(&mut self, name: &str, r: Rect, s: &str, size: f32, color: Color32, mono: bool, align: Align2) {
        let f = font(size, mono);
        self.audit.check_text(name, s, f.clone(), r.width(), self.ui.ctx());
        self.ui.painter().text(
            match align {
                Align2::LEFT_CENTER | Align2::LEFT_TOP | Align2::LEFT_BOTTOM => Pos2::new(r.min.x, r.center().y),
                _ => Pos2::new(r.max.x, r.center().y),
            },
            match align {
                Align2::LEFT_TOP | Align2::RIGHT_TOP => Align2::LEFT_TOP,
                _ => align,
            },
            s, f, color,
        );
        self.audit.push(name, r);
    }
}

