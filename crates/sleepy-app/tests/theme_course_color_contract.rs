//! 课程色契约锁 (task shell-2) — 安卓五测试类逐条移植。
//! 源: 冻结参照树 b356e2349 util/CourseColorUtil.kt(:24-527)、util/CourseColorWriteGlue.kt、
//! CourseColorUtilTest.kt / CourseColorHarmonyTest.kt / CourseColorRecalcTest.kt /
//! CourseColorUtilCacheTest.kt / CourseColorPersistedHueTest.kt。
//! 色值断言逐位 u32 ARGB; 色相断言 f32 位相等 (黄金值由 Kotlin/JVM f32 运算逐位仿真生成)。
//! CourseColorPersistedHueTest 的键字面量测试已由 core-2 prefs_keys_contract 覆盖, 此处不重复。

use egui::Color32;
use sleepy_app::theme::course_color::{
    group_source_color_hex, has_custom_color, has_custom_color_hex, hsl_to_color, hsl_to_color_int,
    hue_of_argb, hue_of_color, is_palette_dark, kotlin_is_blank, luminance_argb, luminance_color,
    pick_course_color_compose, pick_course_color_compose_with_group_rows, pick_course_color_int,
    pick_course_color_int_with_group_rows, plan_hues_for_groups, resolve_anchor,
    resolve_hue_with_spacing, safe_arc_hue, stable_hue, text_color_on_color, text_color_on_int,
    to_argb_color, CourseColorCache, CourseColorDao, CourseHueStore, FakeDao, GoldenAngleColor,
    WriteGlue, MIN_SEP_DEG,
};
use sleepy_app::theme::palette::{
    color_from_argb, dark_course_palette_primary, light_course_palette_primary, to_argb,
};
use sleepy_core::model::{course_color_mode, Course, CourseColor};
use sleepy_core::prefs::keys::{
    COURSE_COLOR_MODE_CLASSIC, COURSE_COLOR_MODE_CUSTOM, COURSE_COLOR_MODE_FOLLOW_THEME,
    COURSE_COLOR_SEED_UNSET,
};

/// CourseColorHarmonyTest groupIds: UUID.nameUUIDFromBytes("course-$i") i=1..200
/// (MD5 UUID v3 无命名空间; 黄金字符串离线生成, 避免引入 uuid 依赖)。
const GROUP_IDS: [&str; 200] = [
    "fcae2d66-770e-3acb-b690-c5000ef0e6a3",
    "6b9a009a-d173-3800-933f-0644640f72fc",
    "25908cdd-e743-3946-9183-b34305b43cc0",
    "64854c92-dad5-30d3-956f-51062fa7641b",
    "a846dab8-e60b-38d3-824b-2824be484567",
    "b799c82c-73f3-3d60-89b9-4d30ee5a08df",
    "bee1a4dd-8cf2-3b04-94e6-21b718057f68",
    "ea354b7e-7719-3272-9d09-d7d70d07cd85",
    "66da78df-6aa5-358a-a047-447cfca2eb75",
    "b047336b-df17-3c1d-9de3-fde9478f7252",
    "f8e23f6c-6b51-3945-a64f-2bf36eb33f1e",
    "4703458d-900e-39f3-850a-4870f9234e15",
    "8fab8976-f234-379e-ac22-655eb3a46aeb",
    "958e9cd8-b8ef-34d1-ae16-5e3fadc75188",
    "f22ffe26-fa9f-316d-be6f-c200fd5df520",
    "10ba67b7-b573-337c-9e2c-d91c3cef66c6",
    "7aefe4d2-13c0-3783-afef-868af747d91d",
    "69b56a75-e01e-390b-b9d7-995e01197324",
    "b682c2ba-04a5-3b9d-9ea2-8331e25fa5ab",
    "32114d5e-0e50-3570-b212-2271c41ee74f",
    "1ed7103a-d4bf-334f-812f-4c183f810538",
    "9f3f1c96-9e80-33fb-89c5-d5c6c025c475",
    "e2660bad-6838-3dfc-b9df-6e23bdb7a8c1",
    "926953b2-b62e-3085-85c6-b20eeac39569",
    "15cf35c7-5be6-34c7-9cfd-69960c1f88fe",
    "173c1f9f-1662-34e2-a4d1-b06d8508f778",
    "5154b2ae-f6e6-3b42-ac0c-3c5334139a4a",
    "5f513887-67d4-386b-8a7c-11eca9a633fb",
    "e1be93a0-52c0-302a-b384-c2c624d1d18a",
    "e9ebd51a-dbdf-3754-be9c-f868b62adbb3",
    "ad2d34e7-92ab-3001-a402-5f72663f0b65",
    "2c9e97cd-4a11-36fa-ac39-8e8b9a254a1c",
    "f1f95449-da06-329e-8537-72613e84f6f6",
    "dc0c86b5-86c3-3d64-b314-1d8fe247e056",
    "b6a097fc-5b4f-34ba-8562-ff21d7fdf4cb",
    "57399eee-7bba-3ec8-be7f-234a19d78e17",
    "98c9742c-5a67-3035-af60-b1191ad47eba",
    "dd3032a6-f816-3d3c-bcb4-b819ace96ecc",
    "54784e9e-dde1-343d-b9e3-4f99d789178d",
    "30089939-791c-3e30-b8c8-9d4da7dd9505",
    "d4560e8b-6149-35aa-b828-3d6113276ce8",
    "b2b98d2e-1717-3a8d-91d5-734eb649577d",
    "c23baff5-0a34-36c9-8ff0-815fdc4b995a",
    "fcd49b80-8781-3b8d-ad98-00814fdb0a8f",
    "a4e2e63b-bfc0-3938-960d-3df7511b9e04",
    "9f069031-0353-3f75-b99b-ab7f91a8d023",
    "862ab72f-d0dc-37e5-ba1b-e9f31d127197",
    "e6197cf9-745c-34a7-8d0b-512057bac257",
    "32f06311-7a71-3ff1-8677-5a7d85d0cbe7",
    "2e755835-e163-39f9-82fb-8622fc42dbdd",
    "7d33f3d0-f4c1-3191-a9a5-0eb8a022a161",
    "1fb398e2-3681-34e2-ad6c-9cdaa89261f0",
    "7d648f9a-61d3-30b4-96d4-ec3103115418",
    "97103231-8f27-3886-93a2-c5b0b86cba9e",
    "79f9b983-7a17-3be5-ac13-ed4701898d4d",
    "0a94e6f0-fb05-3ffe-a618-09aad34d0adb",
    "2a0b6b3f-be45-3b5c-bc9b-fa048ee6402b",
    "897f2ba2-d275-355e-94ec-55c0b0357aed",
    "c9778398-656c-3a3c-a1e0-ab4cb0363f4c",
    "c8b82c98-2cbf-3fd7-a9ad-d79ed44834ec",
    "bb0fc605-9351-39aa-b2fe-8d3b14b14a06",
    "8c8063c9-7636-31c5-8b7f-cbdb05a79799",
    "37abe401-0695-3999-ab14-31b9e386cbe7",
    "26856950-0b60-39c3-bf29-6046d27d4d91",
    "3ebaaa4a-6e61-3250-98a6-f1e9b9a54736",
    "a13fa831-7d07-3769-97c3-748971016a52",
    "08fbea65-0188-32e2-ab7c-2297eeea3402",
    "09453659-a2dd-3042-b4a6-5f4b1f3e2697",
    "55af04f5-2470-3cda-bdc1-d484ae24c34a",
    "52e1b4d0-2900-3b7e-82ca-48124eb6fc82",
    "10fcd0c0-062c-3e16-b8b7-e3a9c810ed42",
    "5e89ddd4-b988-3e6d-a3e9-7628be1e70b2",
    "f6b5ecfd-8be3-3051-aabf-b0a38aeb1b41",
    "7a7bbba3-8754-3037-9399-81d468c98a3a",
    "4cff448e-79b7-3e88-adef-fe16003fdae3",
    "26e2bba9-f928-3986-81fd-b6e098879c86",
    "6e66de52-81a8-351b-9be3-5ca7388478f6",
    "5fb5975f-95b2-3ad5-b54e-e1f07843fd92",
    "c7032249-e905-3732-9a6d-6a77e3e21d1d",
    "e133b636-bdbf-3f2a-b3e5-c2cab1c54535",
    "6a9aeac2-c9da-37fb-b41e-0255ddb1e414",
    "d085a5e2-534d-3ef7-b4dc-b212e4ccf5a0",
    "525181f3-11f2-348c-a1ff-9842fa83b77c",
    "ae342e8f-cdf2-37aa-805d-fe423cee7393",
    "46946494-bebb-3060-bd49-9ec58c991893",
    "79e2e1a2-ad08-3683-956d-4c4bb6c04890",
    "d61c4d41-1848-3c36-aff6-779d65827c3e",
    "f8032e58-d31f-3bea-baed-6fdeacca2eb9",
    "c5bad76f-6368-3239-92bd-4a6841ad0274",
    "886f9666-af72-3eae-b1e7-e0bf143ff7d1",
    "e46a8468-8929-320f-855f-2364cfbee6df",
    "44d541ea-d8b0-3e24-94c8-5ea30bd4e49a",
    "0df08711-8e2d-38af-9b78-153c8342b3e9",
    "01c05439-ae15-3bd7-9271-53de7c605bf8",
    "6e3cb5ab-b424-36f9-9a99-55c6a297207d",
    "dfa17a6f-ea9c-3c7c-8eaf-a1cb47060cb3",
    "53ee299a-9faf-3040-95a9-9574b41477d8",
    "23f84074-f2a0-31c8-b71c-ad177e690752",
    "5420c811-ac51-371c-b445-2552f080bf45",
    "1555629b-4c3a-342d-ba49-dff2c29a8f4e",
    "3853d5ab-fff2-34e4-b919-56d44dc0ecae",
    "8472680a-2a24-3afc-aba8-8917bda8ea1c",
    "60fdd37f-34bb-37cf-9d60-3f86d916a587",
    "102e5fdf-4dfa-33b7-8472-9abc63dbf67e",
    "8af12b90-8e7c-3ee8-b68e-8579b0fe0367",
    "f751ba8e-993c-3099-8329-c5c316c7100a",
    "110668a0-753c-3322-9dbc-c35629425d9c",
    "5020c04e-3998-38ac-b48f-88c8adfa2c43",
    "bfb6c59c-494f-3fa5-a643-00d99056fde8",
    "2f7ed6ad-93b3-3a69-8878-deecc034af40",
    "3a73b9a8-7960-3d4c-944e-01d3ab1ab095",
    "6901e73d-55e8-3cc8-93bb-7cf9fa6ccad1",
    "131ff8b5-6c32-31bd-b1e5-ca899d442c84",
    "9141562a-42bc-3999-8fd3-dcdf09ece868",
    "a1633477-d0f3-3b5a-8e57-e424ab1bc3ec",
    "c947dd33-067c-35dc-9255-476f38686ac1",
    "7afa4531-fa72-3072-9219-6f4c2375e6e9",
    "0ca02066-908b-3348-9dc7-211b856d48a6",
    "7a814fee-87bf-3d82-b9da-7a4d5a350245",
    "48953c62-a4a7-35a0-ac21-06190f0eda86",
    "4cca3747-3bb5-33b1-a76d-26cce8e2c2bb",
    "5c0bc48d-2f84-3d80-a98b-c23570b84de3",
    "67072439-c61a-33da-8aee-d8ccbfd721ca",
    "7caa036b-3fa8-3fcb-94d1-85ca5feb9c10",
    "4a84857a-2067-31a2-bf49-9ccf91e2b4ca",
    "cf96c6a0-a390-32a3-a4b0-6e51ffe9d03c",
    "1dbe3ee7-1cac-320a-bd4c-6f56183dcff1",
    "71f23edb-d35a-3330-858b-df08f70743af",
    "35b6e9fb-6bc7-3066-b404-22b1cdf72a10",
    "f67761fd-a392-3cdc-9b2e-ddd7bc48a6cb",
    "c9621016-438d-34c4-8932-a1cf0b3dfc7f",
    "f9b0b701-988d-3081-bbf2-2db63b1e3e44",
    "d20a7da6-dab8-3111-9be6-57ac51c91356",
    "6f9f1d4e-cb9d-31a0-8770-e15eddc95ebc",
    "5952d668-091c-3a47-9c43-73e67d1628c2",
    "e62d7ed9-192e-38e8-92c9-9a3f57771f7b",
    "c5a651d2-86dd-302d-a921-86e35ba6e57f",
    "54164810-e917-330f-b200-73a37a9e8671",
    "d024a1f6-0674-35ca-9dff-379183db74c2",
    "bd9c7a0f-bc1b-3658-b8a3-97d21f0988c9",
    "1322ea32-5b9b-3567-91dc-9853a1dda314",
    "62271cca-e226-396f-b9bb-5280e90cb9dd",
    "f9580be4-02c2-3d1b-a8cd-362aa50b09a4",
    "dd985647-f869-360f-b7d9-bb1976ab20c8",
    "c2915f57-427a-328e-ab8c-bfbf6d5f6188",
    "49dc7a02-11d7-342c-9279-8b035cebc96c",
    "e6610a63-1900-3f66-92a6-9f7abd056f73",
    "da622e22-bb27-3269-b500-ab0cf2f199ec",
    "bc8a2b40-ae91-380f-997e-de0ea5d97499",
    "e58af933-08ac-3b33-ba04-8c86fbc662bf",
    "40e1d0cc-456f-34ce-84b1-c9851a117346",
    "07996d63-8c42-3d63-a7f8-0b7381508a99",
    "441dabdf-062c-3211-a83a-9f314e950edc",
    "2840d46b-eb17-369d-a81a-90ceeca24be9",
    "2cff6ec8-9494-3ecf-b94b-252b5aff9fce",
    "c984db8b-6a1e-32ff-822e-bd5c740ff288",
    "1a257d23-c334-3926-b738-e34d1453534a",
    "730c1292-f60f-32f1-8787-73e7a5b46311",
    "5a738d2b-8f41-3b56-94ff-3c62f92704c1",
    "48fa0dfe-972f-3eea-b160-ea99646b45e4",
    "80f8b7f5-105f-374c-bf83-f746e4d5d191",
    "04ecaed4-70db-391a-8c8f-0991c7649588",
    "b4a33999-0454-370c-a037-d752f272f999",
    "29e7c191-f974-3169-8322-ddd3a4ddd706",
    "3ca7a999-c486-30c3-82aa-31464441189c",
    "20a2a2eb-1b78-3f0a-ad32-e8a37c47e602",
    "f0a596cf-ea1e-315d-b6f6-c16bd187cd32",
    "ce1d8fe7-657a-32e1-b5ae-2a1896048578",
    "7560f01e-34b7-33b1-ab5d-d086be8e8b37",
    "ba324f20-7c5d-329f-8d52-c15e7e4805fa",
    "bc74e68a-499d-35cb-b6cc-1e09272b76bc",
    "fb14d59a-6014-3ffc-80f0-b48033663073",
    "594fc2f9-a492-3bcc-b2e8-b65ce1236eb3",
    "b5696bff-9ba6-3d0c-b6e5-1d2b8834dc75",
    "b8bd7e24-4db0-39ad-b102-1dfdb1d08640",
    "47e6723c-f851-3809-9420-6cc1ed7e86ac",
    "1b7c8415-691e-360d-93bc-8ed88f8c90e4",
    "dbb5df46-1bc7-3474-9f81-17cf2f497b5f",
    "25f696f6-959a-3e2b-a281-5bee051fea25",
    "9723855d-3975-3e66-8dd4-33e95707cbcf",
    "9bf3777f-8afe-37ec-9dae-ea6b2a1e25ab",
    "1e895a80-6e0d-3066-9579-2234601a4f33",
    "52494680-45bf-3989-aa80-ef33df607a87",
    "c3e3c07e-2f7d-3375-8d4f-2e90dec337cb",
    "5bf4ab8d-c88d-321b-9bc0-ae4718f3f180",
    "9830b1c7-92e6-3df8-9c8b-159768a23e5b",
    "e59dfd20-b879-3500-bffe-f31c2a5018d5",
    "9b3b48b9-3ce7-3cb5-8677-85b142eb074a",
    "4bc5b3c4-594b-371d-b76e-3ad5c7d713d1",
    "9bd02582-59bf-3747-a3cf-68973e2be2ff",
    "53e1b82c-6fcf-34dd-b120-00d0bca5dd8f",
    "4d91fbb2-b58b-3b54-9dea-d4c5c653c628",
    "85346801-8127-3ecb-8f02-eee375e2b1ff",
    "44da4604-1a4f-3797-8779-794ef9eaef01",
    "61397d31-95da-3d8d-8c21-d4f17bc7c051",
    "99ef0a5f-971e-3810-b644-3b703db4cfbe",
    "97cfaf9d-cd91-36d7-b2fd-73dc0bd9bf2b",
    "4b639489-1ff4-32fe-b8a9-a86f09f5f818",
    "f4f28c96-354c-3a8c-8e15-aa35da594c49",
    "8e1988cb-490e-32a7-9e01-fe4892dea5bb",
];

fn neutral() -> Color32 {
    color_from_argb(0xFF00FF00)
}

fn course(color: &str, group_id: &str) -> Course {
    Course {
        id: 1,
        group_id: group_id.to_string(),
        table_id: 1,
        course_name: "高等数学".to_string(),
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        color: color.to_string(),
        ..Default::default()
    }
}

fn multi_course(id: i64, color: &str, mode: i32) -> Course {
    Course {
        id,
        group_id: "g1".to_string(),
        table_id: 1,
        course_name: "x".to_string(),
        room: format!("room{id}"),
        day: 1,
        start_node: 1,
        step: 1,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: color.to_string(),
        color_mode: mode,
        ..Default::default()
    }
}

fn ring_delta(a: f32, b: f32) -> f32 {
    let d = ((a - b) % 360.0 + 360.0) % 360.0;
    if d > 180.0 {
        360.0 - d
    } else {
        d
    }
}

fn zone_dist(hue: f32, anchor: f32) -> f32 {
    ((hue - anchor) % 360.0 + 360.0) % 360.0
}

fn assert_in_allowed_arc(hue: f32, anchor: f32, ctx: &str) {
    let dist = zone_dist(hue, anchor);
    assert!(
        (30.0..150.0).contains(&dist) || (210.0..330.0).contains(&dist),
        "{ctx} hue={hue} anchor={anchor} dist={dist} 落入禁区"
    );
}

fn assert_f32_bits(actual: f32, expected: f32, ctx: &str) {
    assert_eq!(
        actual.to_bits(),
        expected.to_bits(),
        "{ctx}: {actual} != {expected}"
    );
}

// ============================ CourseColorUtilTest ============================

#[test]
fn stable_hue_same_group_id_is_deterministic() {
    assert_f32_bits(stable_hue("grp-A"), stable_hue("grp-A"), "stableHue 确定性");
}

#[test]
fn stable_hue_value_in_360_range() {
    for g in ["grp-A", "grp-B", "grp-C", "高等数学", "英语", "物理实验"] {
        let h = stable_hue(g);
        assert!((0.0..360.0).contains(&h), "hue 必须在 [0,360): {g} -> {h}");
    }
}

/// stableHue + 双路 HSL 黄金值 (Java String.hashCode × 137.508f, Kotlin/JVM f32 逐位)。
#[test]
fn stable_hue_and_hsl_golden_values_bit_exact() {
    const TABLE: [(&str, u32, u32, u32); 8] = [
        ("grp-A", 0x43980000, 0xFFEAB8E7, 0xFF632A60),
        ("grp-B", 0x43980000, 0xFFEAB8E7, 0xFF632A60),
        ("grp-C", 0x43980000, 0xFFEAB8E7, 0xFF632A60),
        ("高等数学", 0x43800000, 0xFFC5B8EA, 0xFF3A2A63),
        ("英语", 0x43280000, 0xFFB8EAE0, 0xFF2A6358),
        ("物理实验", 0x41C00000, 0xFFEACCB8, 0xFF63412A),
        ("grp-X", 0x42A00000, 0xFFDAEAB8, 0xFF50632A),
        ("0", 0x42F0C480, 0xFFB8EAB8, 0xFF2A632B),
    ];
    for (gid, hue_bits, light, dark) in TABLE {
        assert_eq!(
            stable_hue(gid).to_bits(),
            hue_bits,
            "{gid} stableHue 位漂移"
        );
        assert_eq!(
            to_argb(hsl_to_color(f32::from_bits(hue_bits), 0.55, 0.82)),
            light,
            "{gid} Compose 路径 HSL 位漂移"
        );
        assert_eq!(
            hsl_to_color_int(f32::from_bits(hue_bits), 0.40, 0.28),
            dark,
            "{gid} Canvas 路径 HSL 位漂移"
        );
    }
}

#[test]
fn java_hash_code_matches_jvm() {
    // Java String.hashCode 契约 (stableHue/seedT 的种子函数)。
    use sleepy_app::theme::course_color::java_string_hash_code;
    assert_eq!(java_string_hash_code("grp-A"), 98627929);
    assert_eq!(java_string_hash_code("高等数学"), 1212073767);
    assert_eq!(java_string_hash_code(""), 0);
}

#[test]
fn has_custom_color_custom_value_is_true() {
    assert!(has_custom_color(&course("#FF5722", "grp-A")));
}

#[test]
fn has_custom_color_sentinel_is_false() {
    assert!(!has_custom_color(&course("#FF6750A4", "grp-A")));
}

#[test]
fn has_custom_color_sentinel_case_insensitive_is_false() {
    assert!(!has_custom_color(&course("#ff6750a4", "grp-A")));
}

#[test]
fn has_custom_color_blank_is_false() {
    assert!(!has_custom_color(&course("", "grp-A")));
    assert!(!has_custom_color(&course("  ", "grp-A")));
}

#[test]
fn matrix_no_custom_with_colorless_returns_neutral() {
    let mut cache = CourseColorCache::new();
    let r = pick_course_color_compose(
        &course("#FF6750A4", "grp-A"),
        false,
        neutral(),
        true,
        None,
        &mut cache,
    );
    assert_eq!(r, neutral());
}

#[test]
fn matrix_no_custom_without_colorless_returns_hsl() {
    let mut cache = CourseColorCache::new();
    let r = pick_course_color_compose(
        &course("#FF6750A4", "grp-A"),
        false,
        neutral(),
        false,
        None,
        &mut cache,
    );
    assert_ne!(r, neutral());
    // 逐位: stableHue("grp-A") 黄金值
    assert_eq!(to_argb(r), 0xFFEAB8E7);
}

#[test]
fn custom_priority_not_overridden_in_any_colorless_state() {
    let mut cache = CourseColorCache::new();
    let c = course("#FF5722", "grp-A");
    let r_false = pick_course_color_compose(&c, false, neutral(), false, None, &mut cache);
    let r_true = pick_course_color_compose(&c, false, neutral(), true, None, &mut cache);
    assert_eq!(r_false, r_true);
    assert_ne!(r_false, neutral());
    // 真 parseColor 路径 (安卓 JVM 测试为桩, 桌面为真实现): #FF5722 → 0xFFFF5722
    assert_eq!(to_argb(r_false), 0xFFFF5722);
}

#[test]
fn same_group_id_default_hsl_is_stable_across_calls() {
    let mut cache = CourseColorCache::new();
    let a = pick_course_color_compose(
        &course("", "grp-A"),
        false,
        neutral(),
        false,
        None,
        &mut cache,
    );
    let b = pick_course_color_compose(
        &course("", "grp-A"),
        false,
        neutral(),
        false,
        None,
        &mut cache,
    );
    assert_eq!(a, b);
}

#[test]
fn with_group_rows_group_mode_falls_back_to_stable_hue() {
    let mut cache = CourseColorCache::new();
    let c = multi_course(1, "#FF6750A4", course_color_mode::GROUP);
    let color = pick_course_color_compose_with_group_rows(
        &c,
        std::slice::from_ref(&c),
        false,
        neutral(),
        false,
        None,
        &mut cache,
    );
    assert_ne!(color, neutral());
    assert_eq!(to_argb(color), 0xFFB8EAB9); // stableHue("g1") 黄金值
}

#[test]
fn golden_angle_auto_mode_idx_0_1_2_advances_by_golden_angle() {
    let rows = [
        multi_course(1, "#FFFF0000", course_color_mode::GROUP),
        multi_course(2, "", course_color_mode::AUTO),
        multi_course(3, "", course_color_mode::AUTO),
        multi_course(4, "", course_color_mode::AUTO),
    ];
    let h1 = GoldenAngleColor::for_row(&rows[1], &rows, Some("#FFFF0000"), None);
    let h2 = GoldenAngleColor::for_row(&rows[2], &rows, Some("#FFFF0000"), None);
    let h3 = GoldenAngleColor::for_row(&rows[3], &rows, Some("#FFFF0000"), None);
    assert!((h1 - 137.508).abs() <= 0.5);
    assert!((h2 - 275.016).abs() <= 0.5);
    assert!((h3 - 52.524).abs() <= 0.5);
    // f32 位黄金值 (真 parseColor 红=0°)
    assert_eq!(h1.to_bits(), 0x4309820C);
    assert_eq!(h2.to_bits(), 0x4389820C);
    assert_eq!(h3.to_bits(), 0x42521890);
}

#[test]
fn golden_angle_deterministic_same_inputs_same_hue() {
    let rows = [
        multi_course(5, "#FF112233", course_color_mode::GROUP),
        multi_course(10, "", course_color_mode::AUTO),
    ];
    let h1 = GoldenAngleColor::for_row(&rows[1], &rows, Some("#FF112233"), None);
    let h2 = GoldenAngleColor::for_row(&rows[1], &rows, Some("#FF112233"), None);
    assert_f32_bits(h1, h2, "GoldenAngle 确定性");
}

#[test]
fn golden_angle_base_hue_boundary_wraps_past_360() {
    // 安卓原测试以 "#FFFF00C8 hue≈350, idx1 落 (100,150)" 为断言, 但该断言基于
    // 纯 JVM parseColor 桩(恒0)/错误心算 — 真 parseColor 下 baseHue=312.94116,
    // idx1 = 90.44916。桌面按真语义逐位锁黄金值, 差异记录报告(缺陷保留原则:
    // 算法本身无缺陷, 是安卓测试的环境性失真)。
    let rows = [
        multi_course(1, "#FFFF00C8", course_color_mode::GROUP),
        multi_course(2, "", course_color_mode::AUTO),
    ];
    let h = GoldenAngleColor::for_row(&rows[1], &rows, Some("#FFFF00C8"), None);
    assert_f32_bits(
        h,
        f32::from_bits(0x42B4E5F8),
        "baseHue 312.94116 + 黄金角回绕",
    );
}

#[test]
fn with_group_rows_custom_mode_uses_row_color_over_neutral() {
    let mut cache = CourseColorCache::new();
    let c = multi_course(1, "#FF112233", course_color_mode::CUSTOM);
    let color = pick_course_color_compose_with_group_rows(
        &c,
        std::slice::from_ref(&c),
        false,
        neutral(),
        false,
        None,
        &mut cache,
    );
    assert_ne!(color, neutral());
    assert_eq!(to_argb(color), 0xFF112233);
}

#[test]
fn with_group_rows_int_variant_matches_compose_bits() {
    // int 版与 compose 版逐位一致: CUSTOM 无哨兵检查缺陷同样保留
    let mut cache = CourseColorCache::new();
    let c = multi_course(1, "#FF6750A4", course_color_mode::CUSTOM);
    let as_int = pick_course_color_int_with_group_rows(
        &c,
        std::slice::from_ref(&c),
        false,
        0xFF808080,
        false,
        None,
        &mut cache,
    );
    let as_compose = pick_course_color_compose_with_group_rows(
        &c,
        std::slice::from_ref(&c),
        false,
        color_from_argb(0xFF808080),
        false,
        None,
        &mut cache,
    );
    // 哨兵串在 WithGroupRows CUSTOM 分支被当真色解析(缺陷保留)
    assert_eq!(as_int, 0xFF6750A4);
    assert_eq!(as_int, to_argb(as_compose));
}

#[test]
fn with_group_rows_int_variant_auto_uses_group_source() {
    let mut cache = CourseColorCache::new();
    let rows = [
        multi_course(1, "#FFFF0000", course_color_mode::GROUP),
        multi_course(2, "#FF00FF00", course_color_mode::AUTO),
    ];
    let as_int = pick_course_color_int_with_group_rows(
        &rows[1], &rows, false, 0xFF808080, false, None, &mut cache,
    );
    // int 路径走 hslToColorInt 的 Canvas 截断量化, 与 compose +0.5 量化不同(源语义)
    assert_eq!(
        as_int,
        hsl_to_color_int(f32::from_bits(0x4309820C), 0.55, 0.82)
    );
    // colorless 时回退中性色
    let colorless = pick_course_color_int_with_group_rows(
        &rows[1], &rows, false, 0xFF808080, true, None, &mut cache,
    );
    assert_eq!(colorless, 0xFF808080);
}

#[test]
fn with_group_rows_auto_mode_ignores_row_color_field() {
    let mut cache = CourseColorCache::new();
    let rows = [
        multi_course(1, "#FFFF0000", course_color_mode::GROUP),
        multi_course(2, "#FF00FF00", course_color_mode::AUTO),
    ];
    let color = pick_course_color_compose_with_group_rows(
        &rows[1],
        &rows,
        false,
        neutral(),
        false,
        None,
        &mut cache,
    );
    assert_ne!(color, neutral());
    // AUTO 消费组色源(红 0°) + idx1 黄金角, 不消费 row.color 绿
    assert_eq!(
        to_argb(color),
        to_argb(hsl_to_color(f32::from_bits(0x4309820C), 0.55, 0.82))
    );
}

#[test]
fn has_custom_color_hex_matches_entity_version() {
    for hex in ["#FF5722", "#FF6750A4", "#ff6750a4", "", "  "] {
        assert_eq!(
            has_custom_color(&multi_course(1, hex, course_color_mode::GROUP)),
            has_custom_color_hex(hex),
            "hex={hex} 两版判定应一致"
        );
    }
}

#[test]
fn group_source_color_hex_picks_min_id_group_row() {
    let rows = [
        multi_course(3, "#FF0000FF", course_color_mode::GROUP),
        multi_course(1, "#FFFF0000", course_color_mode::GROUP),
        multi_course(2, "#FF00FF00", course_color_mode::CUSTOM),
    ];
    assert_eq!(group_source_color_hex(&rows), "#FFFF0000");
}

#[test]
fn kotlin_is_blank_jdk_edge_chars_1c_1f_true_nel_false() {
    // JDK Character.isWhitespace: U+001C..U+001F true, NEL U+0085 false。
    // 组 id 过滤/哨兵判定共用此口径(与 core format 同判定式)。
    for c in ['\u{1C}', '\u{1D}', '\u{1E}', '\u{1F}'] {
        assert!(
            kotlin_is_blank(&c.to_string()),
            "U+{:04X} 应为 blank",
            c as u32
        );
    }
    assert!(!kotlin_is_blank("\u{85}"), "NEL 非 blank");
    assert!(!kotlin_is_blank("\u{85}g1\u{85}"), "NEL 包裹组 id 非 blank");
}

#[test]
fn kotlin_is_blank_figure_space_and_narrow_nbsp_true() {
    // isSpaceChar 对全部 Zs 为 true: U+2007/U+202F 经并集应 blank。
    // U+202F 是回归证明 — ca877d0 旧实现 true, Fix round 1 误改 false, 本轮修回。
    assert!(kotlin_is_blank("\u{2007}"), "FIGURE SPACE 应 blank");
    assert!(kotlin_is_blank("\u{202F}"), "NARROW NBSP 应 blank");
    assert!(kotlin_is_blank("\u{202F}\u{2007}\u{A0}"), "Zs 混合应 blank");
}

#[test]
fn group_source_color_hex_falls_back_to_min_id_row() {
    let rows = [
        multi_course(2, "#FF00FF00", course_color_mode::CUSTOM),
        multi_course(1, "#FFFF0000", course_color_mode::AUTO),
    ];
    assert_eq!(group_source_color_hex(&rows), "#FFFF0000");
}

#[test]
fn group_row_saved_color_changes_render() {
    let mut cache = CourseColorCache::new();
    let rows = [
        multi_course(1, "#FF6750A4", course_color_mode::GROUP),
        multi_course(2, "#FF6750A4", course_color_mode::GROUP),
    ];
    let before = pick_course_color_compose_with_group_rows(
        &rows[0],
        &rows,
        false,
        neutral(),
        false,
        None,
        &mut cache,
    );
    let after: Vec<Course> = rows
        .iter()
        .map(|r| {
            let mut r = r.clone();
            r.color = "#FF123456".to_string();
            r
        })
        .collect();
    let after_color = pick_course_color_compose_with_group_rows(
        &after[0],
        &after,
        false,
        neutral(),
        false,
        None,
        &mut cache,
    );
    assert_ne!(before, after_color);
    assert_eq!(to_argb(after_color), 0xFF123456);
}

#[test]
fn auto_row_hue_consumes_group_source() {
    let rows = [
        multi_course(1, "#FFFF0000", course_color_mode::GROUP),
        multi_course(2, "#FFFF0000", course_color_mode::GROUP),
    ];
    let hue1 = GoldenAngleColor::for_row(&rows[0], &rows, Some("#FFFF0000"), None);
    let hue2 = GoldenAngleColor::for_row(&rows[1], &rows, Some("#FFFF0000"), None);
    assert_f32_bits(
        hue1,
        GoldenAngleColor::for_row(&rows[0], &rows, Some("#FFFF0000"), None),
        "同输入确定性",
    );
    assert!(
        ((hue2 - hue1 + 360.0) % 360.0 - 137.508).abs() <= 0.01,
        "hue 应按行序号黄金角发散"
    );
}

// ============================ CourseColorHarmonyTest ============================

#[test]
fn safe_arc_hue_never_falls_into_forbidden_zones() {
    let mut anchor = 0.0f32;
    while anchor < 360.0 {
        for gid in GROUP_IDS {
            let hue = safe_arc_hue(anchor, gid);
            assert_in_allowed_arc(hue, anchor, &format!("safeArcHue gid={gid}"));
        }
        anchor += 15.0;
    }
}

#[test]
fn resolve_hue_never_falls_into_forbidden_zones_even_with_taken_crowding() {
    let anchor = 264.0f32;
    let mut taken: Vec<f32> = Vec::new();
    for gid in GROUP_IDS.iter().take(30) {
        let hue = resolve_hue_with_spacing(anchor, gid, &taken, MIN_SEP_DEG);
        assert_in_allowed_arc(hue, anchor, &format!("resolve gid={gid}"));
        taken.push(hue);
    }
}

#[test]
fn safe_arc_hue_is_deterministic() {
    for gid in GROUP_IDS.iter().take(50) {
        assert_f32_bits(
            safe_arc_hue(264.0, gid),
            safe_arc_hue(264.0, gid),
            "safeArcHue 确定性",
        );
    }
}

#[test]
fn resolve_hue_is_deterministic() {
    let taken: Vec<f32> = GROUP_IDS
        .iter()
        .take(5)
        .map(|g| safe_arc_hue(120.0, g))
        .collect();
    for _ in 0..3 {
        assert_f32_bits(
            resolve_hue_with_spacing(120.0, GROUP_IDS[42], &taken, MIN_SEP_DEG),
            resolve_hue_with_spacing(120.0, GROUP_IDS[42], &taken, MIN_SEP_DEG),
            "resolveHue 确定性",
        );
    }
}

#[test]
fn safe_arc_hue_output_range_is_always_normalized() {
    for anchor in [0.0f32, 90.0, 180.0, 270.0, 350.0] {
        for gid in GROUP_IDS {
            let hue = safe_arc_hue(anchor, gid);
            assert!((0.0..360.0).contains(&hue), "hue={hue} 越界");
        }
    }
}

#[test]
fn incremental_assign_13_courses_keep_minimum_separation() {
    let anchor = 264.0f32;
    let mut assigned: Vec<f32> = Vec::new();
    for gid in GROUP_IDS.iter().take(13) {
        assigned.push(resolve_hue_with_spacing(
            anchor,
            gid,
            &assigned,
            MIN_SEP_DEG,
        ));
    }
    for i in 0..assigned.len() {
        for j in i + 1..assigned.len() {
            assert!(
                ring_delta(assigned[i], assigned[j]) >= 10.0,
                "第 {i}/{j} 门课 hue 间距不足: {} vs {}",
                assigned[i],
                assigned[j]
            );
        }
    }
}

#[test]
fn empty_anchor_also_separates() {
    let anchor = 45.0f32;
    let mut assigned: Vec<f32> = Vec::new();
    for gid in GROUP_IDS.iter().take(13) {
        assigned.push(resolve_hue_with_spacing(
            anchor,
            gid,
            &assigned,
            MIN_SEP_DEG,
        ));
    }
    for i in 0..assigned.len() {
        for j in i + 1..assigned.len() {
            assert!(ring_delta(assigned[i], assigned[j]) >= 10.0);
        }
    }
}

#[test]
fn existing_hues_are_pinned_when_new_course_joins() {
    let anchor = 264.0f32;
    let mut first10: Vec<f32> = Vec::new();
    for gid in GROUP_IDS.iter().take(10) {
        first10.push(resolve_hue_with_spacing(anchor, gid, &first10, MIN_SEP_DEG));
    }
    let mut with11 = first10.clone();
    with11.push(resolve_hue_with_spacing(
        anchor,
        GROUP_IDS[10],
        &with11,
        MIN_SEP_DEG,
    ));
    for i in 0..10 {
        assert_f32_bits(first10[i], with11[i], "钉死性");
    }
}

#[test]
fn over_saturated_arc_does_not_panic_and_stays_in_arc() {
    let anchor = 180.0f32;
    let mut taken: Vec<f32> = Vec::new();
    for gid in GROUP_IDS.iter().take(40) {
        let hue = resolve_hue_with_spacing(anchor, gid, &taken, MIN_SEP_DEG);
        assert_in_allowed_arc(hue, anchor, &format!("over-sat gid={gid}"));
        taken.push(hue);
    }
}

#[test]
fn hue_of_parses_argb_int_to_hue() {
    assert!((hue_of_argb(0xFFFF0000) - 0.0).abs() <= 0.01);
    assert!((hue_of_argb(0xFF00FF00) - 120.0).abs() <= 0.01);
    assert!((hue_of_argb(0xFF0000FF) - 240.0).abs() <= 0.01);
    let purple = hue_of_argb(0xFF6750A4);
    assert!(
        (240.0..=300.0).contains(&purple),
        "6750A4 应在紫色区 240..300, 实测 {purple}"
    );
    assert_f32_bits(hue_of_argb(0xFF808080), 0.0, "灰阶 hue 归零");
    assert!((hue_of_argb(0xFFFFFF00) - 60.0).abs() <= 0.01);
}

#[test]
fn safe_arc_and_spacing_golden_values_bit_exact() {
    // Kotlin/JVM f32 逐位仿真黄金值 (course-1 UUID = GROUP_IDS[0])。
    assert_f32_bits(
        safe_arc_hue(264.0, GROUP_IDS[0]),
        330.0,
        "safeArcHue(264, course-1)",
    );
    assert_f32_bits(
        safe_arc_hue(0.0, GROUP_IDS[0]),
        66.0,
        "safeArcHue(0, course-1)",
    );
    let taken: Vec<f32> = GROUP_IDS
        .iter()
        .take(5)
        .map(|g| safe_arc_hue(120.0, g))
        .collect();
    assert_f32_bits(
        resolve_hue_with_spacing(120.0, GROUP_IDS[42], &taken, MIN_SEP_DEG),
        218.0,
        "resolveHueWithSpacing(120, course-43, taken5)",
    );
    // planHuesForGroups(280, [], [g1,g2,g3]) 逐位
    let plan = plan_hues_for_groups(
        Some(280.0),
        &[],
        &["g1".to_string(), "g2".to_string(), "g3".to_string()],
    );
    assert_eq!(plan.len(), 3);
    assert_eq!(plan[0].0, "g1");
    assert_f32_bits(plan[0].1, 132.0, "plan g1");
    assert_f32_bits(plan[1].1, 143.0, "plan g2");
    assert_f32_bits(plan[2].1, 154.0, "plan g3");
}

#[test]
fn plan_hues_null_anchor_returns_empty() {
    let plan = plan_hues_for_groups(None, &[100.0], &["g1".to_string()]);
    assert!(plan.is_empty());
}

#[test]
fn plan_hues_skips_duplicate_gids_in_same_batch() {
    let plan = plan_hues_for_groups(
        Some(280.0),
        &[],
        &["g1".to_string(), "g1".to_string(), "g2".to_string()],
    );
    assert_eq!(plan.len(), 2);
    assert_eq!(plan[0].0, "g1");
    assert_eq!(plan[1].0, "g2");
}

// ============================ CourseColorRecalcTest (fake DAO) ============================

#[test]
fn classic_null_anchor_writes_nothing_red_line() {
    let mut dao = FakeDao::new();
    let plan = WriteGlue::recalc_with_anchor(None, &mut dao, &["g1".to_string(), "g2".to_string()]);
    assert!(plan.is_empty(), "CLASSIC 重算必须零写(表不动)");
    assert!(dao.written.is_empty(), "CLASSIC 重算必须零写(DAO 零调用)");
}

#[test]
fn recalc_covers_every_non_blank_distinct_gid_only() {
    let mut dao = FakeDao::new();
    let gids: Vec<String> = ["g1", "g2", "  ", "", "g1", "g3"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let plan = WriteGlue::recalc_with_anchor(Some(280.0), &mut dao, &gids);
    let keys: Vec<&str> = plan.iter().map(|(g, _)| g.as_str()).collect();
    assert_eq!(keys, ["g1", "g2", "g3"], "空白/重复 gid 须被过滤去重");
    assert_eq!(plan.len(), dao.written.len(), "落库行数 = 规划行数");
    assert!(dao
        .written
        .iter()
        .all(|r| r.table_key == CourseColor::GLOBAL_TABLE_KEY));
    for (gid, hue) in &plan {
        let row = dao.written.iter().find(|r| &r.group_id == gid).unwrap();
        assert_f32_bits(row.hue, *hue, "落库 hue 与规划一致");
    }
}

#[test]
fn recalc_result_satisfies_arc_and_spacing_invariants() {
    let mut dao = FakeDao::new();
    let anchor = 120.0f32;
    let gids: Vec<String> = (1..=20).map(|i| format!("recalc-g{i}")).collect();
    let plan = WriteGlue::recalc_with_anchor(Some(anchor), &mut dao, &gids);
    assert_eq!(plan.len(), 20);
    for (_, h) in &plan {
        assert_in_allowed_arc(*h, anchor, "重算安全弧不变量");
    }
    let hues: Vec<f32> = plan.iter().map(|(_, h)| *h).collect();
    for i in 0..hues.len() {
        for j in i + 1..hues.len() {
            assert!(
                ring_delta(hues[i], hues[j]) >= MIN_SEP_DEG,
                "容量内重算间距 g{i}/g{j}={} vs {}",
                hues[i],
                hues[j]
            );
        }
    }
}

#[test]
fn recalc_arc_saturation_degrades_to_spacing_compromise_but_arc_holds() {
    let mut dao = FakeDao::new();
    let gids: Vec<String> = (1..=30).map(|i| format!("over-g{i}")).collect();
    let plan = WriteGlue::recalc_with_anchor(Some(120.0), &mut dao, &gids);
    assert_eq!(plan.len(), 30);
    for (_, h) in &plan {
        assert_in_allowed_arc(*h, 120.0, "弧饱和仍不出禁区");
    }
}

#[test]
fn recalc_different_anchor_relays_out_all_groups_approved_behavior() {
    let gids: Vec<String> = (1..=12).map(|i| format!("g{i}")).collect();
    let purple = WriteGlue::recalc_with_anchor(Some(280.0), &mut FakeDao::new(), &gids);
    let warm = WriteGlue::recalc_with_anchor(Some(40.0), &mut FakeDao::new(), &gids);
    let pk: Vec<&str> = purple.iter().map(|(g, _)| g.as_str()).collect();
    let wk: Vec<&str> = warm.iter().map(|(g, _)| g.as_str()).collect();
    assert_eq!(pk, wk, "gid 覆盖一致");
    let pv: Vec<u32> = purple.iter().map(|(_, h)| h.to_bits()).collect();
    let wv: Vec<u32> = warm.iter().map(|(_, h)| h.to_bits()).collect();
    assert_ne!(pv, wv, "换 anchor 必须整体重排(用户批准的目标行为)");
    for (_, h) in &purple {
        assert_in_allowed_arc(*h, 280.0, "紫主题重算");
    }
    for (_, h) in &warm {
        assert_in_allowed_arc(*h, 40.0, "暖主题重算");
    }
}

#[test]
fn recalc_deterministic_same_anchor_same_gids() {
    let gids: Vec<String> = ["高数", "英语", "大物", "体育", "实验"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let a = WriteGlue::recalc_with_anchor(Some(200.0), &mut FakeDao::new(), &gids);
    let b = WriteGlue::recalc_with_anchor(Some(200.0), &mut FakeDao::new(), &gids);
    assert_eq!(a.len(), b.len());
    for ((ga, ha), (gb, hb)) in a.iter().zip(b.iter()) {
        assert_eq!(ga, gb);
        assert_f32_bits(*ha, *hb, "同 (anchor,gids) 两次重算逐 bit 相等");
    }
    // Kotlin/JVM f32 逐位黄金值
    let golden = [318.0f32, 242.0, 232.0, 293.0, 308.0];
    for (i, (_, h)) in a.iter().enumerate() {
        assert_f32_bits(*h, golden[i], "recalc200 黄金值");
    }
}

#[test]
fn recalc_empty_gid_list_writes_nothing() {
    let mut dao = FakeDao::new();
    let plan = WriteGlue::recalc_with_anchor(Some(280.0), &mut dao, &[]);
    assert!(plan.is_empty());
    assert!(dao.written.is_empty());
}

// ============================ WriteGlue persistNewGroupHues ============================

#[test]
fn persist_new_group_hues_pins_existing_and_skips_blank() {
    let mut dao = FakeDao::new();
    // 既有组 pre-1 已在表
    dao.upsert_all(&[CourseColor {
        table_key: CourseColor::GLOBAL_TABLE_KEY.to_string(),
        group_id: "pre-1".to_string(),
        hue: 100.0,
    }]);
    let entities = [
        course("", "pre-1"), // 既有 → 跳过
        course("", "new-1"),
        course("", "  "),    // 空白 → 过滤
        course("", "new-1"), // 重复 → distinct
        course("", "new-2"),
    ];
    let written = WriteGlue::persist_new_group_hues(
        COURSE_COLOR_MODE_FOLLOW_THEME,
        Some(280.0),
        &mut dao,
        &entities,
    );
    let keys: Vec<&str> = written.iter().map(|(g, _)| g.as_str()).collect();
    assert_eq!(keys, ["new-1", "new-2"]);
    // 既有 pre-1 hue 一位不动
    assert_f32_bits(
        dao.get_hue(CourseColor::GLOBAL_TABLE_KEY, "pre-1").unwrap(),
        100.0,
        "钉死性",
    );
}

#[test]
fn persist_new_group_hues_classic_returns_empty_without_dao_read() {
    let mut dao = FakeDao::new();
    let entities = [course("", "g1")];
    let written =
        WriteGlue::persist_new_group_hues(COURSE_COLOR_MODE_CLASSIC, None, &mut dao, &entities);
    assert!(written.is_empty());
    assert!(dao.written.is_empty());
    assert_eq!(dao.read_count, 0, "CLASSIC 档连读表都不发生");
}

#[test]
fn persist_new_group_hues_all_existing_returns_empty() {
    let mut dao = FakeDao::new();
    dao.upsert_all(&[CourseColor {
        table_key: CourseColor::GLOBAL_TABLE_KEY.to_string(),
        group_id: "g1".to_string(),
        hue: 100.0,
    }]);
    let entities = [course("", "g1")];
    let before = dao.written.len();
    let written = WriteGlue::persist_new_group_hues(
        COURSE_COLOR_MODE_CUSTOM,
        Some(280.0),
        &mut dao,
        &entities,
    );
    assert!(written.is_empty());
    assert_eq!(dao.written.len(), before, "无新组零写");
}

// ============================ CourseHueStore 快照语义 ============================

#[test]
fn hue_store_classic_mode_refresh_yields_empty_snapshot() {
    let mut dao = FakeDao::new();
    dao.upsert_all(&[CourseColor {
        table_key: CourseColor::GLOBAL_TABLE_KEY.to_string(),
        group_id: "g1".to_string(),
        hue: 100.0,
    }]);
    let mut store = CourseHueStore::new();
    store.refresh(COURSE_COLOR_MODE_CLASSIC, &mut dao);
    assert_eq!(
        store.hue_for("g1"),
        None,
        "CLASSIC 档空快照 → 渲染走 stableHue"
    );
    store.refresh(COURSE_COLOR_MODE_FOLLOW_THEME, &mut dao);
    assert_eq!(
        store.hue_for("g1").map(f32::to_bits),
        Some(100.0f32.to_bits())
    );
    assert_eq!(store.hue_for("missing"), None);
}

// ============================ CourseColorUtilCacheTest ============================

#[test]
fn pick_course_color_returns_identical_values_for_repeated_calls() {
    let mut cache = CourseColorCache::new();
    let c = Course {
        group_id: "group-math".to_string(),
        room: "A101".to_string(),
        teacher: "张老师".to_string(),
        course_name: "高等数学".to_string(),
        table_id: 1,
        ..course("", "group-math")
    };
    let neutral = color_from_argb(0xFFCCCCCC); // Color.LightGray
    let c1 = pick_course_color_compose_with_group_rows(
        &c,
        std::slice::from_ref(&c),
        false,
        neutral,
        false,
        None,
        &mut cache,
    );
    let c2 = pick_course_color_compose_with_group_rows(
        &c,
        std::slice::from_ref(&c),
        false,
        neutral,
        false,
        None,
        &mut cache,
    );
    assert_eq!(c1, c2, "两次计算颜色值必须相等");
    assert_eq!(cache.hsl_compose_len(), 1, "HSL Compose 缓存命中");
}

#[test]
fn custom_color_parse_is_cached_and_safe() {
    let mut cache = CourseColorCache::new();
    let c = Course {
        color: "#FF3366".to_string(),
        ..course("#FF3366", "group-math")
    };
    let neutral = color_from_argb(0xFFCCCCCC);
    let c1 = pick_course_color_compose_with_group_rows(
        &c,
        std::slice::from_ref(&c),
        false,
        neutral,
        false,
        None,
        &mut cache,
    );
    let c2 = pick_course_color_compose_with_group_rows(
        &c,
        std::slice::from_ref(&c),
        false,
        neutral,
        false,
        None,
        &mut cache,
    );
    assert_eq!(to_argb(c1), 0xFFFF3366);
    assert_eq!(c1, c2);
    assert_eq!(cache.parsed_len(), 1);
}

#[test]
fn parsed_color_cache_caps_at_256_entries() {
    let mut cache = CourseColorCache::new();
    for i in 0..300 {
        let hex = format!("#{:06X}", i);
        let v = cache.safe_parse_color_int(&hex);
        assert_eq!(v, Some(0xFF000000 | i));
    }
    assert_eq!(
        cache.parsed_len(),
        256,
        "缓存上限 256 (超限不逐出, 停止收新)"
    );
    // 超限后仍可正确解析(只是不入缓存)
    assert_eq!(cache.safe_parse_color_int("#ABCDEF"), Some(0xFFABCDEF));
    assert_eq!(cache.parsed_len(), 256);
}

#[test]
fn text_color_on_adapts_correctly() {
    let dark_bg = color_from_argb(0xFF101010);
    let light_bg = color_from_argb(0xFFEEEEEE);
    let on_surface = color_from_argb(0xFF333333);
    assert_eq!(
        text_color_on_color(dark_bg, false, on_surface),
        Color32::WHITE,
        "深色底必须用白字"
    );
    assert_eq!(
        text_color_on_color(light_bg, false, on_surface),
        on_surface,
        "浅色底浅色模式用 onSurface"
    );
    assert_eq!(
        text_color_on_color(light_bg, true, on_surface),
        Color32::BLACK,
        "浅色底暗色主题用黑字"
    );
    // Canvas 版同一决策树
    assert_eq!(text_color_on_int(0xFF101010, false, 0xFF333333), 0xFFFFFFFF);
    assert_eq!(text_color_on_int(0xFFEEEEEE, false, 0xFF333333), 0xFF333333);
    assert_eq!(text_color_on_int(0xFFEEEEEE, true, 0xFF333333), 0xFF000000);
}

#[test]
fn luminance_bt601_weights() {
    assert_f32_bits(luminance_argb(0xFFFFFFFF), 1.0, "白亮度");
    assert_f32_bits(luminance_argb(0xFF000000), 0.0, "黑亮度");
    assert_f32_bits(
        luminance_color(color_from_argb(0xFFFFFFFF)),
        1.0,
        "Color 版白亮度",
    );
    // 0xFF101010: 16/255 同通道 → (0.299+0.587+0.114)*16/255
    let v = luminance_argb(0xFF101010);
    assert!((v - 0.0627451).abs() < 1e-6, "BT.601 加权 {v}");
}

#[test]
fn is_palette_dark_reads_probe_not_scheme_primary() {
    assert!(!is_palette_dark(light_course_palette_primary()));
    assert!(is_palette_dark(dark_course_palette_primary()));
    // WakeUpColorScheme.primary 亮色 0xFF6750A4 亮度 0.38 会被误判暗 — 探针必须用 CoursePalette
    assert!(is_palette_dark(color_from_argb(0xFF6750A4)));
}

// ============================ CourseColorPersistedHueTest ============================

#[test]
fn classic_path_null_persisted_hue_equals_stable_hue_v1_0_61() {
    let mut cache = CourseColorCache::new();
    for gid in ["grp-A", "grp-B", "英语", "物理实验", "0"] {
        let c = course("#FF6750A4", gid);
        let legacy = pick_course_color_compose(&c, false, neutral(), false, None, &mut cache);
        let with_null = pick_course_color_compose(&c, false, neutral(), false, None, &mut cache);
        assert_eq!(legacy, with_null);
        assert_eq!(
            legacy,
            hsl_to_color(stable_hue(gid), 0.55, 0.82),
            "默认档 hue/S/L 钉死 v1.0.61"
        );
    }
}

#[test]
fn classic_canvas_path_null_persisted_hue_equals_stable_hue() {
    let mut cache = CourseColorCache::new();
    let gid = "grp-X";
    let c = course("#FF6750A4", gid);
    let legacy = pick_course_color_int(&c, true, 0xFF112233, false, None, &mut cache);
    let with_null = pick_course_color_int(&c, true, 0xFF112233, false, None, &mut cache);
    assert_eq!(legacy, with_null);
    assert_eq!(legacy, hsl_to_color_int(stable_hue(gid), 0.40, 0.28));
    assert_eq!(legacy, 0xFF50632A); // 逐位黄金值
}

#[test]
fn with_group_rows_classic_unchanged_by_null() {
    let mut cache = CourseColorCache::new();
    let rows = [
        multi_course(1, "#FF6750A4", course_color_mode::GROUP),
        multi_course(2, "", course_color_mode::AUTO),
    ];
    let legacy = pick_course_color_compose_with_group_rows(
        &rows[0],
        &rows,
        false,
        neutral(),
        false,
        None,
        &mut cache,
    );
    let with_null = pick_course_color_compose_with_group_rows(
        &rows[0],
        &rows,
        false,
        neutral(),
        false,
        None,
        &mut cache,
    );
    assert_eq!(legacy, with_null);
    assert_eq!(
        pick_course_color_compose_with_group_rows(
            &rows[1],
            &rows,
            false,
            neutral(),
            false,
            None,
            &mut cache
        ),
        pick_course_color_compose_with_group_rows(
            &rows[1],
            &rows,
            false,
            neutral(),
            false,
            None,
            &mut cache
        )
    );
}

#[test]
fn persisted_hue_overrides_stable_hue_in_derived_mode() {
    let mut cache = CourseColorCache::new();
    let c = course("#FF6750A4", "grp-A");
    let derived = pick_course_color_compose(&c, false, neutral(), false, Some(100.0), &mut cache);
    let classic = pick_course_color_compose(&c, false, neutral(), false, None, &mut cache);
    assert_ne!(
        classic, derived,
        "派生档 persistedHue 必须覆盖实时 stableHue"
    );
    assert_eq!(derived, hsl_to_color(100.0, 0.55, 0.82));
    assert_eq!(to_argb(derived), 0xFFC9EAB8); // 逐位黄金值
}

#[test]
fn persisted_hue_dark_flip_only_sl_changes_hue_constant() {
    let mut cache = CourseColorCache::new();
    let c = course("#FF6750A4", "grp-A");
    let light = pick_course_color_compose(&c, false, neutral(), false, Some(233.0), &mut cache);
    let dark = pick_course_color_compose(&c, true, neutral(), false, Some(233.0), &mut cache);
    assert_eq!(light, hsl_to_color(233.0, 0.55, 0.82));
    assert_eq!(dark, hsl_to_color(233.0, 0.40, 0.28));
    assert_eq!(to_argb(light), 0xFFB8BEEA);
    assert_eq!(to_argb(dark), 0xFF2B3264);
    assert!(
        (hue_of_color(light) - hue_of_color(dark)).abs() <= 0.5,
        "hue 跨深浅恒定(8bit 量化容差 0.5)"
    );
}

#[test]
fn custom_course_color_still_wins_over_persisted_hue() {
    let mut cache = CourseColorCache::new();
    let c = course("#FF5722", "grp-A");
    let r = pick_course_color_compose(&c, false, neutral(), false, Some(100.0), &mut cache);
    assert_ne!(
        hsl_to_color(100.0, 0.55, 0.82),
        r,
        "自定义色不得被 persistedHue 覆盖"
    );
    assert_eq!(to_argb(r), 0xFFFF5722);
}

#[test]
fn colorless_still_wins_over_persisted_hue() {
    let mut cache = CourseColorCache::new();
    let c = course("#FF6750A4", "grp-A");
    let r = pick_course_color_compose(&c, false, neutral(), true, Some(100.0), &mut cache);
    assert_eq!(r, neutral());
    let ri = pick_course_color_int(&c, false, 0xFF112233, true, Some(100.0), &mut cache);
    assert_eq!(ri, 0xFF112233);
}

#[test]
fn with_group_rows_auto_base_hue_follows_persisted_hue_when_present() {
    let mut cache = CourseColorCache::new();
    let rows = [
        multi_course(1, "#FF6750A4", course_color_mode::GROUP),
        multi_course(2, "", course_color_mode::AUTO),
        multi_course(3, "", course_color_mode::AUTO),
    ];
    let persisted = 70.0f32;
    let c2 = pick_course_color_compose_with_group_rows(
        &rows[1],
        &rows,
        false,
        neutral(),
        false,
        Some(persisted),
        &mut cache,
    );
    let c3 = pick_course_color_compose_with_group_rows(
        &rows[2],
        &rows,
        false,
        neutral(),
        false,
        Some(persisted),
        &mut cache,
    );
    assert_eq!(c2, hsl_to_color(207.508, 0.55, 0.82));
    assert_eq!(c3, hsl_to_color(345.016, 0.55, 0.82));
    assert_eq!(to_argb(c2), 0xFFB8D3EA);
    assert_eq!(to_argb(c3), 0xFFEAB8C4);
    let c1 = pick_course_color_compose_with_group_rows(
        &rows[0],
        &rows,
        false,
        neutral(),
        false,
        Some(persisted),
        &mut cache,
    );
    assert_eq!(c1, hsl_to_color(persisted, 0.55, 0.82));
}

#[test]
fn with_group_rows_custom_mode_blank_color_falls_to_neutral_without_sentinel_check() {
    // 源语义(:414-416): CUSTOM 分支 safeParse?:neutral, 不做哨兵判定 —
    // 哨兵色在 CUSTOM 模式下被当作真实自定义色返回(缺陷保留)。
    let mut cache = CourseColorCache::new();
    let sentinel = multi_course(1, "#FF6750A4", course_color_mode::CUSTOM);
    let r = pick_course_color_compose_with_group_rows(
        &sentinel,
        std::slice::from_ref(&sentinel),
        false,
        neutral(),
        true,
        None,
        &mut cache,
    );
    assert_eq!(
        to_argb(r),
        0xFF6750A4,
        "CUSTOM 分支不检哨兵不检 colorless(源语义)"
    );
    let blank = multi_course(2, "", course_color_mode::CUSTOM);
    let rb = pick_course_color_compose_with_group_rows(
        &blank,
        std::slice::from_ref(&blank),
        false,
        neutral(),
        false,
        None,
        &mut cache,
    );
    assert_eq!(rb, neutral(), "CUSTOM 空白 → neutral");
}

#[test]
fn resolve_anchor_classic_is_null() {
    assert_eq!(
        resolve_anchor(COURSE_COLOR_MODE_CLASSIC, 0xFF6750A4, 120.0),
        None
    );
}

#[test]
fn resolve_anchor_follow_theme_uses_theme_primary_hue() {
    let theme_purple = 0xFF6750A4u32;
    let anchor = resolve_anchor(COURSE_COLOR_MODE_FOLLOW_THEME, theme_purple, -1.0).unwrap();
    assert!((hue_of_argb(theme_purple) - anchor).abs() <= 0.001);
    assert_f32_bits(anchor, f32::from_bits(0x438036DC), "紫 anchor f32 黄金位");
}

#[test]
fn resolve_anchor_custom_uses_seed_but_falls_back_to_theme_when_unset() {
    let theme_purple = 0xFF6750A4u32;
    assert!(
        (resolve_anchor(COURSE_COLOR_MODE_CUSTOM, theme_purple, 300.0).unwrap() - 300.0).abs()
            <= 0.001
    );
    let fallback = resolve_anchor(
        COURSE_COLOR_MODE_CUSTOM,
        theme_purple,
        COURSE_COLOR_SEED_UNSET,
    )
    .unwrap();
    assert!((hue_of_argb(theme_purple) - fallback).abs() <= 0.001);
}

#[test]
fn hue_of_compose_and_canvas_paths_agree() {
    let argb = 0xFF6750A4u32;
    let compose = color_from_argb(argb);
    assert!((hue_of_argb(argb) - hue_of_color(compose)).abs() <= 1.5);
    let h = hue_of_color(compose);
    assert!((0.0..=360.0).contains(&h));
    // 8bit 不透明色两路逐位一致(无量化损失)
    assert_f32_bits(
        hue_of_argb(argb),
        hue_of_color(compose),
        "不透明 8bit 色两路逐位一致",
    );
}

// ============================ toArgb / parseColor 边界 ============================

#[test]
fn to_argb_color_roundtrips_opaque_presets() {
    for argb in [0xFF6750A4u32, 0xFF000000, 0xFFFFFFFF, 0xFF123456] {
        assert_eq!(to_argb_color(color_from_argb(argb)), argb);
    }
}

#[test]
fn safe_parse_color_int_named_colors_and_bad_inputs() {
    let mut cache = CourseColorCache::new();
    assert_eq!(cache.safe_parse_color_int("red"), Some(0xFFFF0000));
    assert_eq!(cache.safe_parse_color_int("BLACK"), Some(0xFF000000));
    assert_eq!(cache.safe_parse_color_int("#FF0000"), Some(0xFFFF0000));
    assert_eq!(cache.safe_parse_color_int("#80FF0000"), Some(0x80FF0000));
    assert_eq!(cache.safe_parse_color_int(""), None);
    assert_eq!(cache.safe_parse_color_int("  "), None);
    assert_eq!(cache.safe_parse_color_int("#FFF"), None, "3 位 hex 不支持");
    assert_eq!(cache.safe_parse_color_int("garbage"), None);
    assert_eq!(cache.safe_parse_color_int("#GGGGGG"), None);
    assert_eq!(cache.safe_parse_color_int("#1122334455"), None, "超长非法");
}
