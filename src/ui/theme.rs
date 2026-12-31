//! v6.1 视觉对齐的深浅主题 + 中文字体（Microsoft YaHei UI / Segoe UI fallback）+ 等宽数字字体。

use egui::{Color32, FontDefinitions, FontFamily, FontId, Stroke, Visuals};

/// 全局圆角与字号阶梯（逻辑像素）
pub const R_CARD: f32 = 10.0;
pub const R_BTN: f32 = 6.0;
pub const FS_NUM: f32 = 22.0;
pub const FS_TITLE: f32 = 13.0;
pub const FS_BODY: f32 = 12.0;
pub const FS_CAPTION: f32 = 11.0;

#[derive(Debug, Clone)]
pub struct Palette {
    pub bg: Color32,
    pub card: Color32,
    pub card_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,       // 紫色主强调
    pub accent_text: Color32,  // 强调按钮上的文字
    pub accent_blue: Color32,
    pub accent_green: Color32,
    pub accent_orange: Color32,
    pub accent_soft: Color32,
    pub good: Color32,
    pub bad: Color32,
    pub dark: bool,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            bg: from_hex(0x0E1016),
            card: from_hex(0x171A22),
            card_alt: from_hex(0x212632),
            border: from_hex(0x2C3240),
            text: from_hex(0xF2F4FA),
            muted: from_hex(0x9AA4B8),
            accent: from_hex(0xB18BFF),
            accent_text: from_hex(0x181229),
            accent_blue: from_hex(0x56B7FF),
            accent_green: from_hex(0x6EE38C),
            accent_orange: from_hex(0xF0B252),
            accent_soft: from_hex(0x3A2E5C),
            good: from_hex(0x6EE38C),
            bad: from_hex(0xFF6B7A),
            dark: true,
        }
    }

    pub fn light() -> Self {
        Self {
            bg: from_hex(0xF3F5FA),
            card: from_hex(0xFFFFFF),
            card_alt: from_hex(0xE8EDF6),
            border: from_hex(0xC8D2E2),
            text: from_hex(0x192234),
            muted: from_hex(0x5B6980),
            accent: from_hex(0x8E62E8),
            accent_text: from_hex(0xFFFFFF),
            accent_blue: from_hex(0x1678C8),
            accent_green: from_hex(0x1B9A58),
            accent_orange: from_hex(0xC67C10),
            accent_soft: from_hex(0xE3D8FA),
            good: from_hex(0x1B9A58),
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
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.inactive.bg_fill = self.card_alt;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.hovered.bg_fill = self.accent_soft;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.active.bg_fill = self.accent_soft;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);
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
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\msyh.ttc") {
        fonts.font_data.insert("CJK".to_owned(), std::sync::Arc::new(egui::FontData {
            font: std::borrow::Cow::Owned(bytes),
            index: 1,
            tweak: Default::default(),
        }));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "CJK".to_owned());
    }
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

pub fn ellipsis_middle(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars { return s.to_owned(); }
    if max_chars <= 3 { return "...".chars().take(max_chars).collect(); }
    let head = (max_chars - 3) / 2;
    let tail = (max_chars - 3) - head;
    let mut out: String = chars[..head].iter().collect();
    out.push_str("...");
    out.extend(chars[chars.len() - tail..].iter());
    out
}

/// WCAG 相对亮度与对比度（用于主题可读性回归）
#[cfg(test)]
fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| -> f32 {
        let s = v as f32 / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

#[cfg(test)]
fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (l1, l2) = (luminance(a), luminance(b));
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::{contrast_ratio, ellipsis_middle, from_hex, Palette};

    #[test]
    fn ellipsis_respects_max_chars() {
        assert_eq!(ellipsis_middle("短文本", 18), "短文本");
        assert_eq!(ellipsis_middle("abcdefghijklmnopqrst", 10).chars().count(), 10);
        assert_eq!(ellipsis_middle("abcdefghij", 2), "..");
        assert_eq!(ellipsis_middle("abcdefghij", 0), "");
    }

    #[test]
    fn palettes_have_distinct_backgrounds() {
        assert_ne!(Palette::dark().bg, Palette::light().bg);
        assert_eq!(from_hex(0xFF8040), egui::Color32::from_rgb(0xFF, 0x80, 0x40));
    }

    #[test]
    fn primary_text_meets_wcag_aa_contrast() {
        for pal in [Palette::dark(), Palette::light()] {
            assert!(contrast_ratio(pal.text, pal.bg) >= 4.5, "主文字对比度不足");
            assert!(contrast_ratio(pal.text, pal.card) >= 4.5, "卡片文字对比度不足");
            assert!(contrast_ratio(pal.muted, pal.card) >= 3.0, "次级文字对比度不足");
            assert!(contrast_ratio(pal.accent, pal.card) >= 3.0, "强调色对比度不足");
            assert!(contrast_ratio(pal.good, pal.card) >= 3.0, "成功色对比度不足");
            assert!(contrast_ratio(pal.bad, pal.card) >= 3.0, "失败色对比度不足");
        }
    }

    #[test]
    fn ui_sources_do_not_contain_uncovered_glyph_symbols() {
        // 这些符号在 Microsoft YaHei UI / Consolas 中缺字形，会渲染成方块；
        // 对勾/叉号/圆点必须用 egui 矢量绘制，或改用中文/ASCII 短词。
        let forbidden: Vec<char> = [0x2713u32, 0x2715, 0x2260, 0x2194, 0x25A1, 0x2714, 0x2716]
            .iter().filter_map(|&c| char::from_u32(c)).collect();
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() { walk(&p, out); }
                    else if p.extension().and_then(|s| s.to_str()) == Some("rs") { out.push(p); }
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        walk(&root, &mut files);
        assert!(!files.is_empty());
        for path in files {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            for &ch in &forbidden {
                assert!(!text.contains(ch), "{} 含缺字形符号 U+{:04X}", path.display(), ch as u32);
            }
        }
    }
}
