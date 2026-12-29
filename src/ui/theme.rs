//! 深浅主题 + 中文字体（Microsoft YaHei UI / Segoe UI fallback）+ 等宽数字字体。

use egui::{Color32, FontDefinitions, FontFamily, FontId, Stroke, Visuals};

#[derive(Debug, Clone)]
pub struct Palette {
    pub bg: Color32,
    pub card: Color32,
    pub card_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
    pub dark: bool,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            bg: from_hex(0x10141C),
            card: from_hex(0x1A2130),
            card_alt: from_hex(0x212B3D),
            border: from_hex(0x334157),
            text: from_hex(0xEDF2FA),
            muted: from_hex(0x93A3BC),
            accent: from_hex(0x4CC2FF),
            accent_soft: from_hex(0x1D3A52),
            good: from_hex(0x45D69A),
            warn: from_hex(0xF7B955),
            bad: from_hex(0xFF6B7A),
            dark: true,
        }
    }

    pub fn light() -> Self {
        Self {
            bg: from_hex(0xF2F5FA),
            card: from_hex(0xFFFFFF),
            card_alt: from_hex(0xEAF0F8),
            border: from_hex(0xC8D4E6),
            text: from_hex(0x162030),
            muted: from_hex(0x5A6B82),
            accent: from_hex(0x0078D4),
            accent_soft: from_hex(0xD6EBFA),
            good: from_hex(0x168A5B),
            warn: from_hex(0xB96A00),
            bad: from_hex(0xC9364B),
            dark: false,
        }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut visuals = if self.dark { Visuals::dark() } else { Visuals::light() };
        visuals.window_fill = self.bg;
        visuals.panel_fill = self.bg;
        visuals.override_text_color = Some(self.text);
        visuals.widgets.noninteractive.bg_fill = self.card;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.inactive.bg_fill = self.card_alt;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.hovered.bg_fill = self.accent_soft;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.active.bg_fill = self.accent_soft;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0, self.accent);
        ctx.set_visuals(visuals);
        ctx.style_mut(|s| {
            s.spacing.button_padding = egui::vec2(6.0, 3.0);
        });
    }
}

pub fn from_hex(rgb: u32) -> Color32 {
    Color32::from_rgb(((rgb >> 16) & 0xFF) as u8, ((rgb >> 8) & 0xFF) as u8, (rgb & 0xFF) as u8)
}

pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    // 中文优先 Microsoft YaHei UI / Microsoft YaHei（msyh.ttc 含多字面，index 0/1）
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\msyh.ttc") {
        fonts.font_data.insert("CJK".to_owned(), std::sync::Arc::new(egui::FontData {
            font: std::borrow::Cow::Owned(bytes),
            index: 1,
            tweak: Default::default(),
        }));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "CJK".to_owned());
    }
    // 等宽数字（Consolas）+ 固定宽度右对齐，杜绝数值跳动
    fonts.families.entry(FontFamily::Monospace).or_default().push("CJK".to_owned());
    for (key, path) in [("MonoDigit", r"C:\Windows\Fonts\consola.ttf"), ("MonoDigitFallback", r"C:\Windows\Fonts\lucon.ttf")] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(key.to_owned(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
            fonts.families.entry(FontFamily::Monospace).or_default().insert(0, key.to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);
}

pub fn font(size: f32, mono: bool) -> FontId {
    FontId::new(size, if mono { FontFamily::Monospace } else { FontFamily::Proportional })
}

/// 截断长路径/日志：保留末尾文件名，悬停显示原文（由调用方挂 tooltip）。
pub fn ellipsis_middle(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars { return s.to_owned(); }
    let head = max_chars.saturating_sub(3) / 2;
    let tail = max_chars.saturating_sub(3) - head;
    let mut out: String = chars[..head].iter().collect();
    out.push_str("...");
    out.extend(chars[chars.len() - tail..].iter());
    out
}
