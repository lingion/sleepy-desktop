//! 小组件画廊预览图解码 + 纹理缓存(画廊卡片真实预览, 替代纯色块占位)。
//!
//! 图片来源: 安卓 v1.1.0 res/drawable-nodpi/widget_preview_*.png, 原样转入本
//! crate assets/widget_previews/, 文件名 = WidgetVariantInfo.preview_image_res
//! 字面量 + ".png"(widgets::forms::all_widget_variants 15 条, 逐一对应)。
//!
//! 本模块只做: include_bytes! 取字节 → png 解码成 egui::ColorImage → 首次
//! 用到时 load_texture(线性过滤 + mipmap), 句柄缓存进 egui 临时数据
//! (Context::data_mut), 不逐帧重新解码。

use egui::{ColorImage, TextureFilter, TextureHandle, TextureOptions, TextureWrapMode};

macro_rules! preview_entry {
    ($name:literal) => {
        (
            $name,
            include_bytes!(concat!("../../assets/widget_previews/", $name, ".png")) as &[u8],
        )
    };
}

/// 15 条变体预览图字节, 键 = WidgetVariantInfo.preview_image_res。
/// 按名查找消费, 与 all_widget_variants() 的声明序无关。
const PREVIEW_BYTES: &[(&str, &[u8])] = &[
    preview_entry!("widget_preview_weekgrid"),
    preview_entry!("widget_preview_weekgrid_small"),
    preview_entry!("widget_preview_weekgrid_vertical"),
    preview_entry!("widget_preview_weekgrid_horizontal"),
    preview_entry!("widget_preview_today"),
    preview_entry!("widget_preview_today_small"),
    preview_entry!("widget_preview_weeklist"),
    preview_entry!("widget_preview_weeklist_small"),
    preview_entry!("widget_preview_weekview"),
    preview_entry!("widget_preview_weekview_small"),
    preview_entry!("widget_preview_twoday"),
    preview_entry!("widget_preview_twoday_small"),
    preview_entry!("widget_preview_today_wide"),
    preview_entry!("widget_preview_twoday_wide"),
    preview_entry!("widget_preview_weeklist_wide"),
];

fn preview_png_bytes(preview_image_res: &str) -> Option<&'static [u8]> {
    PREVIEW_BYTES
        .iter()
        .find(|(name, _)| *name == preview_image_res)
        .map(|(_, bytes)| *bytes)
}

/// PNG 字节 → egui::ColorImage(强制展开为 RGBA8: palette/灰度/16bit 统一经
/// png::Transformations 归一化, 不手写像素格式分支)。
/// 未知名字(不在 PREVIEW_BYTES 表中)或解码失败均返回 None。
pub fn decode_preview_image(preview_image_res: &str) -> Option<ColorImage> {
    let bytes = preview_png_bytes(preview_image_res)?;
    // png 0.18 的 Decoder::new 要求 R: BufRead + Seek, &[u8] 不满足
    // (png-0.18.1/src/decoder/mod.rs:124 impl<R: BufRead + Seek> Decoder<R>);
    // 套一层 Cursor 补齐 Seek。
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(
        png::Transformations::EXPAND | png::Transformations::ALPHA | png::Transformations::STRIP_16,
    );
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        // set_transformations 已要求 EXPAND+ALPHA+STRIP_16, 理论上恒为
        // Rgba/Eight; 若解码器行为超出预期, 保守拒绝而非猜测像素排布。
        return None;
    }
    let rgba = &buf[..info.buffer_size()];
    if info.width == 0 || info.height == 0 {
        return None;
    }
    Some(ColorImage::from_rgba_unmultiplied(
        [info.width as usize, info.height as usize],
        rgba,
    ))
}

/// 线性过滤 + mipmap(义务: "开启线性过滤和 mipmap")。
const PREVIEW_TEXTURE_OPTIONS: TextureOptions = TextureOptions {
    magnification: TextureFilter::Linear,
    minification: TextureFilter::Linear,
    wrap_mode: TextureWrapMode::ClampToEdge,
    mipmap_mode: Some(TextureFilter::Linear),
};

/// 按 preview_image_res 取缓存纹理句柄; 首次用到才解码+上传一次, 句柄缓存
/// 在 egui 临时数据里(ctx.data_mut/get_temp), 后续帧直接命中缓存, 不重新解码。
pub fn preview_texture(ctx: &egui::Context, preview_image_res: &str) -> Option<TextureHandle> {
    // egui::Id::new 已弃用(egui-0.38.0 src/id.rs:101-104, 原样委托 Id::unique,
    // 仍是确定性哈希, 不是每次随机), 改用 Id::unique 保持同一 key 命中同一
    // 缓存项不变。
    let id = egui::Id::unique(("sleepy_widget_preview_texture", preview_image_res));
    if let Some(handle) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(handle);
    }
    let image = decode_preview_image(preview_image_res)?;
    if image.width() == 0 || image.height() == 0 {
        return None;
    }
    let handle = ctx.load_texture(preview_image_res, image, PREVIEW_TEXTURE_OPTIONS);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 义务测试①: 15 个变体都能取到图且解码出的宽高大于 0。
    #[test]
    fn all_fifteen_variants_decode_to_positive_size() {
        use crate::widgets::forms::all_widget_variants;
        let variants = all_widget_variants();
        assert_eq!(variants.len(), 15, "ALL_WIDGET_VARIANTS 应为 15 条");
        for variant in variants {
            let image = decode_preview_image(variant.preview_image_res)
                .unwrap_or_else(|| panic!("缺预览图或解码失败: {}", variant.preview_image_res));
            assert!(
                image.width() > 0 && image.height() > 0,
                "{} 解码宽高应大于 0, 实得 {}x{}",
                variant.preview_image_res,
                image.width(),
                image.height()
            );
        }
    }

    /// 义务测试②: 未知名字返回 None。
    #[test]
    fn unknown_name_returns_none() {
        assert!(decode_preview_image("widget_preview_does_not_exist").is_none());
        assert!(decode_preview_image("").is_none());
    }
}
