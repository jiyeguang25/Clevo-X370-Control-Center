//! 内嵌资源：真实头像（src/avatar.png）与抗锯齿圆形纹理缓存。

use egui::{Color32, ColorImage, Id, TextureHandle, TextureOptions, vec2};

const AVATAR_PNG: &[u8] = include_bytes!("../../src/avatar.png");
const APP_ICO: &[u8] = include_bytes!("../../src/app.ico");

/// 内嵌原始 ClevoHelper 48×48 图标的 egui 纹理（按 Context 缓存）
pub fn app_icon_texture(ctx: &egui::Context) -> TextureHandle {
    let id = Id::new("clevo-app-ico-handle");
    if let Some(tex) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) { return tex; }
    let (rgba, w, h) = app_icon_rgba();
    let img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    let tex = ctx.load_texture("clevo-app-ico", img, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex
}

/// 内嵌原始 ClevoHelper 48×48 图标，供托盘与主窗共用
pub fn app_icon_rgba() -> (Vec<u8>, u32, u32) {
    static CACHE: std::sync::OnceLock<(Vec<u8>, u32, u32)> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        let img = image::load_from_memory(APP_ICO)
            .map(|im| im.to_rgba8())
            .unwrap_or_else(|_| image::RgbaImage::new(1, 1));
        let (w, h) = img.dimensions();
        (img.into_raw(), w, h)
    }).clone()
}

/// 内嵌 128×128 极夜光头像（来自工作区 src/avatar.png），按 Context 缓存一次。
pub fn avatar_texture(ctx: &egui::Context) -> TextureHandle {
    let id = Id::new("clevo-avatar-handle");
    if let Some(tex) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) { return tex; }
    let img = image::load_from_memory(AVATAR_PNG)
        .map(|im| im.to_rgba8())
        .unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    let (w, h) = img.dimensions();
    let color = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img);
    let tex = ctx.load_texture("clevo-avatar", color, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex
}

/// 抗锯齿白色圆盘纹理（边缘 1px alpha 羽化），用 tint 着色彻底消除圆形锯齿。
fn disc_texture(ctx: &egui::Context, radius: usize) -> TextureHandle {
    let id = Id::new(format!("clevo-smooth-disc-{}", radius));
    if let Some(tex) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) { return tex; }
    let size = radius * 2;
    let mut img = ColorImage::filled([size, size], Color32::TRANSPARENT);
    let r = radius as f32;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - r;
            let dy = y as f32 + 0.5 - r;
            let dist = (dx * dx + dy * dy).sqrt();
            let alpha = ((r + 0.5 - dist).clamp(0.0, 1.0) * 255.0) as u8;
            if alpha > 0 {
                img.pixels[y * size + x] = Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
            }
        }
    }
    let tex = ctx.load_texture(format!("clevo-disc-{}", radius), img, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex
}

/// 在指定矩形绘制抗锯齿圆盘（tint 颜色）
pub fn paint_disc(ui: &egui::Ui, rect: egui::Rect, radius: usize, color: Color32) {
    let tex = disc_texture(ui.ctx(), radius);
    egui::Image::new((tex.id(), vec2(rect.width(), rect.height())))
        .tint(color)
        .paint_at(ui, rect);
}
