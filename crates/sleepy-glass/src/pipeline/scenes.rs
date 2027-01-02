//! GlassHost 场景图层序模型(纯数据+排序/决策函数)。
//! 真源: GlassHost.kt(drawPrefix:67-86 / backdropAt:88-99 / overlayBackdrop:41-52 /
//! rememberGlassHostState:107-120 / GlassHost:123-162 / recordGlassPopupScene:226-235),
//! GlassMaterialBackdrop.kt(rememberGlassSamplingBackdrop:35-41 / GlassMaterialScope:49-86),
//! GlassOverlays.kt(alert:137-157 嵌套弹窗 CompositionLocal 重排),
//! GlassFilterBands.kt(band 匹配与 raw 回退,GlassHost.kt:56-63)。
//!
//! 层序不变量(嵌套弹窗逐层):
//! 1. 宿主背景 drawRect(background) 永远最先(drawPrefix:69)。
//! 2. 普通源段按 depth 升序进入前缀,严格 depth<consumer(:70);等深保持插入序。
//! 3. 玻璃 pane 采 backdropAt(自身 depth) 的严格前缀,永不采自己或更晚内容。
//! 4. 子控件采父级导出材质(GlassMaterialScope=前缀+父光学材质,不含父前景)。
//! 5. 弹窗载体采 parentScene.overlayBackdrop=父完整场景层(recordGlassPopupScene
//!    录 drawContent 全量),parentScene=LocalGlassPopupScene ?: LocalGlassHost。
//! 6. 嵌套弹窗的 OverlaySamplingHost=parentScene,故弹窗内控件也采父完整场景;
//!    弹窗自己的 PopupScene 只发布给更晚的弹窗,永不给自己(GlassHost.kt:222)。

/// 普通源段(GlassHost.kt:102 GlassSourceSegment)。深度由所有者声明,
/// 不由注册顺序推断(GlassBackdropSource.kt:16-17)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceSegment {
    pub depth: f32,
    pub id: u32,
}

/// drawPrefix(GlassHost.kt:70):sources.filter{depth<consumer}.sortedBy{depth}。
/// Kotlin sortedBy 稳定排序 → 等深度并列保持插入序(LinkedHashSet)。
pub fn draw_prefix(sources: &[SourceSegment], consumer_depth: f32) -> Vec<SourceSegment> {
    let mut filtered: Vec<SourceSegment> = sources
        .iter()
        .copied()
        .filter(|s| s.depth < consumer_depth)
        .collect();
    filtered.sort_by(|a, b| {
        a.depth
            .partial_cmp(&b.depth)
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    filtered
}

/// 采样宿主解析(GlassMaterialBackdrop.kt:35-41)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SamplingSource {
    /// LocalGlassMaterialBackdrop:父级已完成材质(不含父前景)。
    InheritedMaterial,
    /// host.backdropAt(depth):严格前缀。
    HostPrefix { depth_bits: u32 },
    /// overlay: samplingHost.overlayBackdrop 完整场景层。
    OverlayScene,
    /// 无宿主无材质:不采样(经典路径)。
    None,
}

/// rememberGlassSamplingBackdrop 决策(:36-40):
/// 材质命中即返回;host null 即 None(overlaySamplingHost 不能独立于 host);
/// overlay → (overlaySamplingHost ?: host).overlayBackdrop;否则 backdropAt(depth)。
pub fn resolve_sampling(
    inherited_material: bool,
    host_present: bool,
    overlay: bool,
    _overlay_sampling_host_present: bool,
    consumer_depth: f32,
) -> SamplingSource {
    if inherited_material {
        return SamplingSource::InheritedMaterial; // :36
    }
    if !host_present {
        return SamplingSource::None; // :37
    }
    if overlay {
        SamplingSource::OverlayScene // :39-40(samplingHost 是谁不影响源种类)
    } else {
        SamplingSource::HostPrefix {
            depth_bits: consumer_depth.to_bits(),
        } // :40
    }
}

/// 嵌套弹窗上下文(GlassOverlays.kt:137-140)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopupContext {
    /// LocalGlassPopupScene 非 null(父本身是弹窗)。
    pub parent_is_popup: bool,
    pub host_present: bool,
}

/// 弹窗载体采样源 = parentScene.overlayBackdrop(:138-140):
/// parentScene = LocalGlassPopupScene ?: LocalGlassHost;两者皆无 → None。
pub fn popup_carrier_sampling(ctx: PopupContext) -> SamplingSource {
    if ctx.parent_is_popup || ctx.host_present {
        SamplingSource::OverlayScene
    } else {
        SamplingSource::None
    }
}

/// GlassHost.kt:56-57 filterBand 匹配:
/// (depth==1 || overlay) && band.overlay==overlay && band.radiusDp==radiusDp。
pub fn filter_band_matches(
    consumer_depth: f32,
    consumer_overlay: bool,
    consumer_radius_dp: f32,
    band_overlay: bool,
    band_radius_dp: f32,
) -> bool {
    (consumer_depth == 1.0 || consumer_overlay)
        && band_overlay == consumer_overlay
        && band_radius_dp == consumer_radius_dp
}

/// rememberGlassHostState(GlassHost.kt:112-113):overlay∈{false,true} 外层 ×
/// sigma∈{2.5,12,16} 内层的 band 创建顺序(firstOrNull 匹配依赖此序)。
pub fn default_filter_bands() -> Vec<(bool, f32)> {
    let mut bands = Vec::with_capacity(6);
    for overlay in [false, true] {
        for sigma in [2.5f32, 12.0, 16.0] {
            bands.push((overlay, sigma));
        }
    }
    bands
}

/// GlassHost.kt:137:enabled && nativeScenes.isEmpty() 才录制完整场景层;
/// 否则直绘内容,native 场景以已合成位图进 overlay 图谱(:146-153)。
pub fn scene_layer_records_live_content(enabled: bool, native_scenes_empty: bool) -> bool {
    enabled && native_scenes_empty
}
