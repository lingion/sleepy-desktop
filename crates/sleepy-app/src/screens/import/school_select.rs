//! C05a: 学校选择页状态模型 (SchoolSelectScreen.kt 主干子集直译)。
//! Android parity: com/lingion/sleepy/ui/screen/imports/SchoolSelectScreen.kt
//! (baseline b356e2349), 消费 PR 41 已移植的 sleepy-jw 纯逻辑
//! (catalog/school_sections/school_search/school_recent)。
//!
//! 页面状态涵盖搜索、最近导入、同城推荐和字母索引。桌面通过用户选择城市
//! 得到推荐条件，复用 school_cities 的元数据、城市归一化和筛选语义。
//!
//! 本层只做 UI 状态模型, 不含任何绘制; 渲染消费见
//! `crate::render::school_select`。
//!
//! school-select-look 批: 新增两个像素无关的纯函数——`letter_index_from_ratio`
//! (AlphabetIndexBar.kt:1038-1040 按下/拖动位置换算字母下标) 与
//! `current_letter_for_offset`(:300-310 `activeLetter` 的连续坐标版: 安卓用
//! `firstVisibleItemIndex` 落在某组 `headerIdx..lastSchoolIdx`, 桌面改用滚动
//! 像素偏移与每组标题的记录偏移比较, 语义等价)。`pending_scroll_to`/
//! `section_offsets` 是渲染层(`render::school_select`)跨帧传递索引栏跳转目标
//! 与分组标题位置的会话态, 不含任何绘制。

use std::sync::Arc;

use sleepy_jw::catalog::School;
use sleepy_jw::school_cities;
use sleepy_jw::school_recent;
use sleepy_jw::school_search::SchoolSearchIndex;
use sleepy_jw::school_sections::{group_by_letter, SchoolSection};

/// 目录等待和更新来源校验均阻止选校；失败必须显示原因，不能推断为空目录仍在加载。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum SchoolSelectStage {
    LoadingCatalog,
    CheckingUpdateSource,
    #[default]
    Ready,
    Failed(String),
}

/// 页面持有派生数据及内容快照，命中时只共享切片，不克隆整份目录。
#[derive(Debug, Default, Clone)]
pub struct SchoolSelectCatalogCache {
    source: Option<Vec<School>>,
    schools: Arc<[School]>,
    city_source: Option<Vec<School>>,
    cities: Arc<[String]>,
}

#[cfg(test)]
thread_local! {
    pub(crate) static DERIVED_CATALOG_BUILDS: std::cell::Cell<(usize, usize)> =
        const { std::cell::Cell::new((0, 0)) };
}

/// 选校页会话态 (searchValue rememberSaveable 对位)。
#[derive(Debug, Default, Clone)]
pub struct SchoolSelectState {
    pub query: String,
    pub stage: SchoolSelectStage,
    /// 桌面使用显式城市选择；不在进入页面时请求定位或猜测用户位置。
    pub selected_city: Option<String>,
    pub recommendations_expanded: bool,
    pub catalog_cache: SchoolSelectCatalogCache,
    /// 按下/拖动索引栏后待消费的目标滚动偏移(内容坐标, 相对列表内容顶部)。
    /// 渲染层取走后置回 `None`, 避免同一目标每帧反复把用户后续手动滚动
    /// 弹回去(对位安卓一次性 `scope.launch { listState.scrollToItem(idx) } `)。
    pub pending_scroll_to: Option<f32>,
    /// 上一帧各分组标题相对列表内容顶部的偏移, 按分组出现顺序排列
    /// (`letterToIndex` 对位, 但桌面记的是像素偏移而非虚拟列表下标)。
    pub section_offsets: Vec<(String, f32)>,
    /// school-select-look-custom-url 批新增: 点了自定义教务链接入口行后
    /// 置 true, 渲染层画完搜索框那一帧若看到为 true 就让搜索框拿到输入
    /// 焦点并置回 false(对位安卓 `onClick = { focusRequester.requestFocus() }`,
    /// 这里跨帧一次性消费, 不重复抢焦点)。
    pub focus_search: bool,
}

impl SchoolSelectState {
    pub fn new() -> Self {
        Self::default()
    }

    /// 完整比较内容，覆盖原地修改、状态及网址更新，不依赖地址或条目数。
    pub fn cached_catalog(&mut self, schools: &[School]) -> Arc<[School]> {
        let cache = &mut self.catalog_cache;
        if cache.source.as_deref() != Some(schools) {
            cache.schools = catalog_with_cities(schools).into();
            cache.source = Some(schools.to_vec());
        }
        Arc::clone(&cache.schools)
    }

    /// 绘制层也可直接接收已附城市的目录，沿用原输入并独立缓存城市选项。
    pub fn cached_cities(&mut self, schools: &[School]) -> Arc<[String]> {
        let cache = &mut self.catalog_cache;
        if cache.city_source.as_deref() != Some(schools) {
            cache.cities = available_cities(schools).into();
            cache.city_source = Some(schools.to_vec());
        }
        Arc::clone(&cache.cities)
    }

    /// 对位 rememberSaveable(city)：同一城市保留展开状态，切换城市后收起。
    pub fn select_city(&mut self, city: Option<String>) {
        if self.selected_city != city {
            self.selected_city = city;
            self.recommendations_expanded = false;
        }
    }
}

/// 与 Android ViewModel 一样，在目录交给页面前附上独立城市元数据。
pub fn catalog_with_cities(schools: &[School]) -> Vec<School> {
    #[cfg(test)]
    DERIVED_CATALOG_BUILDS.with(|counts| {
        let (catalogs, cities) = counts.get();
        counts.set((catalogs + 1, cities));
    });
    static CITIES: std::sync::OnceLock<std::collections::HashMap<String, Vec<String>>> =
        std::sync::OnceLock::new();
    let index = CITIES.get_or_init(|| {
        school_cities::parse_school_cities(include_str!(
            "../../../../sleepy-jw/assets/school_cities.json"
        ))
        .unwrap_or_default()
    });
    school_cities::apply_cities(schools, index)
}

/// 下拉框仅列出目录学校声明的城市；同一地级市的别名只保留一项。
pub fn available_cities(schools: &[School]) -> Vec<String> {
    #[cfg(test)]
    DERIVED_CATALOG_BUILDS.with(|counts| {
        let (catalogs, cities) = counts.get();
        counts.set((catalogs, cities + 1));
    });
    let mut cities: Vec<String> = schools
        .iter()
        .flat_map(|school| &school.cities)
        .map(|city| school_cities::normalize_city(city))
        .filter(|city| !city.is_empty())
        .collect();
    cities.sort();
    cities.dedup();
    cities
}

pub fn recommended_schools(city: Option<&str>, schools: &[School]) -> Vec<School> {
    city.map(|city| school_cities::schools_in_city(schools, city))
        .unwrap_or_default()
}

/// `AlphabetIndexBar` 的 `pointerInput`(:1038-1040) 直译: 按 y 相对索引栏高度
/// 的比例换算字母下标。`ratio` 钳制到 `[0, 0.999]`(安卓同一下界/上界), 再乘
/// 字母数后向下取整。`letter_count == 0` 或 `bar_height <= 0.0` 时无字母可选,
/// 返回 `None`(安卓 `idx in letters.indices` 判定的空列表分支)。
pub fn letter_index_from_ratio(y: f32, bar_height: f32, letter_count: usize) -> Option<usize> {
    if letter_count == 0 || bar_height <= 0.0 {
        return None;
    }
    let ratio = (y / bar_height).clamp(0.0, 0.999);
    let idx = (ratio * letter_count as f32).floor() as usize;
    Some(idx.min(letter_count - 1))
}

/// `activeLetter`(:299-310) 连续坐标版: 取 `section_offsets` 中偏移不超过
/// 当前滚动偏移的最后一组——即列表顶部所在(或已越过)的那一组。顶部仍在首组
/// 标题之前(最近学校卡片区)时没有任何偏移满足条件, 返回 `None`, 对位安卓
/// `firstVisible` 落在 `sectionStartIndex` 之前的推荐卡/最近卡区间。
/// `section_offsets` 必须按出现顺序(偏移递增)排列, 调用方(渲染层逐组绘制
/// 累加)已保证这一点。
pub fn current_letter_for_offset(
    section_offsets: &[(String, f32)],
    scroll_offset: f32,
) -> Option<String> {
    const EPSILON: f32 = 0.5;
    let mut current: Option<&str> = None;
    for (letter, offset) in section_offsets {
        if *offset <= scroll_offset + EPSILON {
            current = Some(letter.as_str());
        } else {
            break;
        }
    }
    current.map(str::to_string)
}

/// 选校页对外产出的唯一动作: 用户点中一所可导入的学校。
#[derive(Debug, Clone)]
pub enum SchoolSelectAction {
    SchoolSelected(School),
}

/// `val filtered = searchIndex.search(query)` 直译, 每帧按当前查询重算
/// (调用方按需 remember/缓存, 本函数保持无状态纯函数)。
pub fn filtered_schools(query: &str, schools: &[School]) -> Vec<School> {
    SchoolSearchIndex::new(schools).search(query)
}

/// `val sections = groupByLetter(filtered)` 直译: 不论是否在搜索, 过滤
/// 结果恒按字母分组(安卓只在 `showIndexBar` 上区分有无搜索, 分组本身与
/// 查询是否为空无关——这一点容易被误读成"搜索时不分组", 特此注明)。
pub fn sections_for(filtered: &[School]) -> Vec<SchoolSection> {
    group_by_letter(filtered)
}

/// `RecentJwSchools.resolve` 消费面, 限 `MAX_ENTRIES`(3)条。
pub fn recent_schools(keys: &[String], schools: &[School]) -> Vec<School> {
    school_recent::resolve(keys, schools, school_recent::MAX_ENTRIES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_city_collapses_recommendations_but_repainting_does_not() {
        let mut state = SchoolSelectState::new();
        state.select_city(Some("北京".to_owned()));
        state.recommendations_expanded = true;
        state.select_city(Some("北京".to_owned()));
        assert!(state.recommendations_expanded);
        state.select_city(Some("上海".to_owned()));
        assert!(!state.recommendations_expanded);
        state.recommendations_expanded = true;
        state.select_city(None);
        assert!(!state.recommendations_expanded);
    }

    #[test]
    fn bundled_city_metadata_reaches_the_picker_without_changing_login_details() {
        let original = school("beijing", "北京大学", "https://pku.example");
        let catalog = catalog_with_cities(std::slice::from_ref(&original));
        assert!(available_cities(&catalog).contains(&"北京".to_owned()));
        let matched = recommended_schools(Some("北京市"), &catalog);
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].url, original.url);
        assert_eq!(matched[0].ty, original.ty);
        assert_eq!(matched[0].stable_key(), original.stable_key());
        assert!(recommended_schools(None, &catalog).is_empty());
    }

    fn school(sort_key: &str, name: &str, url: &str) -> School {
        let mut s = School::new(sort_key, name, url, Some("shuwei_m"));
        s.sort_key_full = sort_key.to_string();
        s.catalog_id = name.to_string();
        s
    }

    #[test]
    fn empty_query_groups_all_schools_by_letter() {
        let schools = vec![
            school(
                "haerbingongchengdaxue",
                "哈尔滨工程大学",
                "https://a.example",
            ),
            school("beijingdaxue", "北京大学", "https://b.example"),
        ];
        let filtered = filtered_schools("", &schools);
        assert_eq!(filtered.len(), 2, "空查询原样返回全部, 不过滤");
        let sections = sections_for(&filtered);
        let letters: Vec<&str> = sections.iter().map(|s| s.letter.as_str()).collect();
        assert_eq!(letters, vec!["B", "H"], "按首字母分组且保持字典序");
    }

    #[test]
    fn non_empty_query_still_groups_filtered_results_by_letter() {
        // G04-28 补审注记: 安卓 `sections` 恒对 `filtered` 分组, 搜索时
        // 只是不显示右侧字母索引栏(showIndexBar), 分组本身不受影响。
        let schools = vec![
            school(
                "haerbingongchengdaxue",
                "哈尔滨工程大学",
                "https://a.example",
            ),
            school("beijingdaxue", "北京大学", "https://b.example"),
        ];
        let filtered = filtered_schools("ha", &schools);
        assert_eq!(filtered.len(), 1);
        let sections = sections_for(&filtered);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].letter, "H");
    }

    #[test]
    fn recent_schools_caps_at_three_and_keeps_order() {
        let schools: Vec<School> = ["甲", "乙", "丙", "丁"]
            .iter()
            .map(|n| school(n, n, "https://x.example"))
            .collect();
        let keys: Vec<String> = schools.iter().map(|s| s.stable_key()).collect();
        let resolved = recent_schools(&keys, &schools);
        assert_eq!(resolved.len(), 3, "MAX_ENTRIES=3");
        assert_eq!(resolved[0].name, "甲");
        assert_eq!(resolved[2].name, "丙");
    }

    #[test]
    fn recent_schools_skips_delisted_keys_without_gaps() {
        let schools: Vec<School> = ["甲", "乙"]
            .iter()
            .map(|n| school(n, n, "https://x.example"))
            .collect();
        let keys = vec!["下架学校".to_string(), schools[0].stable_key()];
        let resolved = recent_schools(&keys, &schools);
        assert_eq!(resolved.len(), 1, "已下架 key 跳过, 不留占位");
        assert_eq!(resolved[0].name, "甲");
    }

    #[test]
    fn letter_index_from_ratio_top_is_first_letter() {
        assert_eq!(letter_index_from_ratio(0.0, 300.0, 5), Some(0));
    }

    #[test]
    fn letter_index_from_ratio_bottom_is_last_letter() {
        // y == bar_height 对应 ratio 钳制到 0.999, 仍落在最后一个字母上。
        assert_eq!(letter_index_from_ratio(300.0, 300.0, 5), Some(4));
    }

    #[test]
    fn letter_index_from_ratio_out_of_range_clamps_to_ends() {
        assert_eq!(letter_index_from_ratio(-50.0, 300.0, 5), Some(0));
        assert_eq!(letter_index_from_ratio(3000.0, 300.0, 5), Some(4));
    }

    #[test]
    fn letter_index_from_ratio_mid_point_rounds_down() {
        // ratio=0.5 * 5 = 2.5 → floor = 2。
        assert_eq!(letter_index_from_ratio(150.0, 300.0, 5), Some(2));
    }

    #[test]
    fn letter_index_from_ratio_no_letters_or_zero_height_is_none() {
        assert_eq!(letter_index_from_ratio(10.0, 300.0, 0), None);
        assert_eq!(letter_index_from_ratio(10.0, 0.0, 5), None);
    }

    #[test]
    fn current_letter_for_offset_before_first_section_is_none() {
        let offsets = vec![("A".to_string(), 120.0), ("B".to_string(), 400.0)];
        assert_eq!(current_letter_for_offset(&offsets, 0.0), None);
    }

    #[test]
    fn current_letter_for_offset_picks_last_offset_not_exceeding_scroll() {
        let offsets = vec![("A".to_string(), 120.0), ("B".to_string(), 400.0)];
        assert_eq!(
            current_letter_for_offset(&offsets, 150.0),
            Some("A".to_string())
        );
        assert_eq!(
            current_letter_for_offset(&offsets, 400.0),
            Some("B".to_string())
        );
        assert_eq!(
            current_letter_for_offset(&offsets, 999.0),
            Some("B".to_string())
        );
    }

    #[test]
    fn current_letter_for_offset_empty_sections_is_none() {
        assert_eq!(current_letter_for_offset(&[], 500.0), None);
    }
}
