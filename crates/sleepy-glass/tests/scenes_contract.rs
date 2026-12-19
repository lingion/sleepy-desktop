//! 场景图层序契约(锁顺序本身,非存在性)。
//! 真源: GlassHost.kt:67-99(drawPrefix/backdropAt)、:41-52(overlayBackdrop)、
//! :111-118(band 创建序)、:137-143(场景录制门);
//! GlassMaterialBackdrop.kt:35-41(采样解析);GlassOverlays.kt:137-157(嵌套弹窗);
//! GlassFilterBands.kt:56-63(band 匹配)。

use sleepy_glass::pipeline::scenes::{
    default_filter_bands, draw_prefix, filter_band_matches, popup_carrier_sampling,
    resolve_sampling, scene_layer_records_live_content, PopupContext, SamplingSource,
    SourceSegment,
};

#[test]
fn prefix_sorts_by_depth_not_registration_order() {
    // GlassHost.kt:70:filter{depth<consumer}.sortedBy{depth}。
    // 注册序故意乱序:深度 2 先注册,深度 0 后注册 → 输出必须 [0, 1, 2]。
    let sources = [
        SourceSegment { depth: 2.0, id: 20 },
        SourceSegment { depth: 0.0, id: 0 },
        SourceSegment { depth: 1.0, id: 10 },
    ];
    let out = draw_prefix(&sources, 3.0);
    assert_eq!(
        out.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![0, 10, 20]
    );
}

#[test]
fn prefix_is_strictly_less_than_consumer_depth() {
    // depth < consumer(严格小于,:70);等深度自身不入前缀(玻璃不采自己)。
    let sources = [
        SourceSegment { depth: 0.0, id: 0 },
        SourceSegment { depth: 1.0, id: 1 },
        SourceSegment { depth: 2.0, id: 2 },
    ];
    let out = draw_prefix(&sources, 1.0);
    assert_eq!(out.iter().map(|s| s.id).collect::<Vec<_>>(), vec![0]);
    let none = draw_prefix(&sources, 0.0);
    assert!(none.is_empty());
}

#[test]
fn equal_depth_sources_keep_insertion_order() {
    // Kotlin sortedBy 稳定;GlassHost.kt:181-183 不相交叶可共深度,
    // 重叠源必须声明不同深度。等深并列保持 LinkedHashSet 插入序。
    let sources = [
        SourceSegment { depth: 1.0, id: 7 },
        SourceSegment { depth: 0.5, id: 3 },
        SourceSegment { depth: 1.0, id: 5 },
        SourceSegment { depth: 1.0, id: 9 },
    ];
    let out = draw_prefix(&sources, 2.0);
    assert_eq!(
        out.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![3, 7, 5, 9]
    );
}

#[test]
fn default_depth_prefix_is_empty_but_band_matches() {
    // LocalGlassDepth 默认 1(GlassHost.kt:25)→ drawPrefix(1) 只取 depth<1。
    let sources = [
        SourceSegment { depth: 1.0, id: 1 },
        SourceSegment { depth: 0.0, id: 0 },
    ];
    assert_eq!(
        draw_prefix(&sources, 1.0)
            .iter()
            .map(|s| s.id)
            .collect::<Vec<_>>(),
        vec![0]
    );
    // filterBand(depth==1||overlay)(GlassHost.kt:57):深度 1 恰可命中 band。
    assert!(filter_band_matches(1.0, false, 2.5, false, 2.5));
    assert!(!filter_band_matches(2.0, false, 2.5, false, 2.5));
    assert!(filter_band_matches(2.0, true, 2.5, true, 2.5));
    // overlay/radius 必须一致(:57)。
    assert!(!filter_band_matches(1.0, false, 2.5, true, 2.5));
    assert!(!filter_band_matches(1.0, false, 12.0, false, 2.5));
}

#[test]
fn band_creation_order_is_overlay_outer_sigma_inner() {
    // rememberGlassHostState(GlassHost.kt:112-113):for overlay in [false,true]
    // 外层,for sigma in [2.5,12,16] 内层 → 6 band 顺序锁定。
    let bands = default_filter_bands();
    assert_eq!(
        bands,
        vec![
            (false, 2.5),
            (false, 12.0),
            (false, 16.0),
            (true, 2.5),
            (true, 12.0),
            (true, 16.0),
        ]
    );
}

#[test]
fn sampling_resolution_prefers_inherited_material() {
    // GlassMaterialBackdrop.kt:36:LocalGlassMaterialBackdrop 命中即返回,
    // 不再看 host/overlay。
    assert_eq!(
        resolve_sampling(true, true, true, true, 1.0),
        SamplingSource::InheritedMaterial
    );
    // 无材质无 host → None(:37)。
    assert_eq!(
        resolve_sampling(false, false, false, false, 1.0),
        SamplingSource::None
    );
    // 非 overlay → backdropAt(depth)(:40)。
    assert_eq!(
        resolve_sampling(false, true, false, false, 2.0),
        SamplingSource::HostPrefix {
            depth_bits: 2.0f32.to_bits()
        }
    );
}

#[test]
fn overlay_sampling_uses_overlay_host_fallback_to_self_host() {
    // :39 samplingHost = LocalGlassOverlaySamplingHost ?: host;
    // overlay → samplingHost.overlayBackdrop(完整场景,非前缀)。
    assert_eq!(
        resolve_sampling(false, true, true, true, 1.0),
        SamplingSource::OverlayScene
    );
    assert_eq!(
        resolve_sampling(false, true, true, false, 1.0),
        SamplingSource::OverlayScene
    );
    // overlay 且无 host 也无 overlaySamplingHost → 无可采样(:37 host null return)。
    assert_eq!(
        resolve_sampling(false, false, true, false, 1.0),
        SamplingSource::None
    );
    // 无 host 但有 overlaySamplingHost → 仍可采其场景(:37-40 host null 时提前 return null,
    // 基线行为:overlaySamplingHost 不能独立于 host 存在)。
    assert_eq!(
        resolve_sampling(false, false, true, true, 1.0),
        SamplingSource::None
    );
}

#[test]
fn nested_popup_carrier_samples_parent_scene_never_itself() {
    // GlassOverlays.kt:137-140:parentScene = LocalGlassPopupScene ?: LocalGlassHost;
    // carrier prefix = parentScene.overlayBackdrop。嵌套弹窗采父的完整场景。
    assert_eq!(
        popup_carrier_sampling(PopupContext {
            parent_is_popup: true,
            host_present: true
        }),
        SamplingSource::OverlayScene
    );
    assert_eq!(
        popup_carrier_sampling(PopupContext {
            parent_is_popup: false,
            host_present: true
        }),
        SamplingSource::OverlayScene
    );
    assert_eq!(
        popup_carrier_sampling(PopupContext {
            parent_is_popup: false,
            host_present: false
        }),
        SamplingSource::None
    );
}

#[test]
fn scene_layer_records_live_content_only_without_native_scenes() {
    // GlassHost.kt:137:enabled && nativeScenes.isEmpty() → 录制完整内容;
    // 否则直绘,native 场景以位图进 overlay(:146-153)。
    assert!(scene_layer_records_live_content(true, true));
    assert!(!scene_layer_records_live_content(true, false));
    assert!(!scene_layer_records_live_content(false, true));
    assert!(!scene_layer_records_live_content(false, false));
}
