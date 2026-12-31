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

/// 内嵌原始 ClevoHelper 图标（app.ico 中分辨率最高的一项），供托盘与主窗共用。
/// 注意：image 必须启用 `ico` feature，否则解码失败会退化成 1×1 透明图，表现为“没有图标”。
pub fn app_icon_rgba() -> (Vec<u8>, u32, u32) {
    static CACHE: std::sync::OnceLock<(Vec<u8>, u32, u32)> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        let img = image::load_from_memory(APP_ICO)
            .map(|im| im.to_rgba8())
            .unwrap_or_else(|_| {
                // 兜底也保持可见：32×32 品牌紫圆点，避免再次静默变成透明图标
                image::RgbaImage::from_fn(32, 32, |x, y| {
                    let dx = x as f32 + 0.5 - 16.0;
                    let dy = y as f32 + 0.5 - 16.0;
                    if dx * dx + dy * dy <= 14.0 * 14.0 {
                        image::Rgba([177, 139, 255, 255])
                    } else {
                        image::Rgba([0, 0, 0, 0])
                    }
                })
            });
        let (w, h) = img.dimensions();
        (img.into_raw(), w, h)
    }).clone()
}

/// 按目标尺寸缩放图标（Lanczos3）。托盘用小尺寸（32），窗口图标用 64，避免把 256×256 原图直接塞给系统托盘。
pub fn app_icon_rgba_sized(size: u32) -> (Vec<u8>, u32, u32) {
    let (rgba, w, h) = app_icon_rgba();
    if w == size && h == size { return (rgba, w, h); }
    let Some(img) = image::RgbaImage::from_raw(w, h, rgba) else {
        return (vec![0u8; (size * size * 4) as usize], size, size);
    };
    let resized = image::imageops::resize(&img, size, size, image::imageops::FilterType::Lanczos3);
    (resized.into_raw(), size, size)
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

#[cfg(test)]
mod tests {
    use super::{app_icon_rgba, app_icon_rgba_sized};

    #[test]
    fn embedded_ico_decodes_to_visible_rgba() {
        let (rgba, w, h) = app_icon_rgba();
        assert!(w >= 48 && h >= 48, "app.ico 解码失败，仅得到 {w}x{h}");
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        let opaque = rgba.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(opaque > (w * h / 4) as usize, "图标几乎全透明（opaque={opaque}）");
        let colorful = rgba.chunks_exact(4)
            .filter(|p| p[3] > 128 && (p[0] != p[1] || p[1] != p[2]))
            .count();
        assert!(colorful > 0, "图标不含任何彩色像素");
    }

    #[test]
    fn sized_icon_has_requested_dimensions() {
        let (rgba, w, h) = app_icon_rgba_sized(32);
        assert_eq!((w, h), (32, 32));
        assert_eq!(rgba.len(), 32 * 32 * 4);
        assert!(rgba.chunks_exact(4).any(|p| p[3] > 0), "缩放后的托盘图标全透明");
    }
}
