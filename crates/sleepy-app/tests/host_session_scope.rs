//! shell-3 交付 4: TabSessionState 作用域契约锁。
//! 锁的不变量: 会话态持在被重建的布局作用域之外 (宿主持有);
//! 双栏↔单栏几何突变序列中状态实例恒等 (指针地址不变),
//! 选择/滚动/草稿/route 全部保留。真实渲染树验证归 CI 金像轨。

use sleepy_app::host::session::ShellHostState;
use sleepy_app::shell::back::BackContract;
use sleepy_app::shell::tabs::{ShellRoute, Tab};

#[test]
fn session_state_is_host_held_and_identity_survives_geometry_flips() {
    let mut host = ShellHostState::new("cards");
    let identity = host.session_id();
    host.session_mut().select(Tab::Mine);
    host.session_mut().set_scroll(Tab::Schedule, 123.0);
    host.session_mut().set_draft(Tab::Today, "草稿内容");

    // 几何突变序列: 单栏 → 双栏 → 单栏 → 双栏 (每帧重建布局)。
    let geometries = [
        (420.0, 800.0),
        (1280.0, 800.0),
        (390.0, 844.0),
        (1024.0, 768.0),
    ];
    for (w, h) in geometries {
        host.layout_frame(w, h); // 布局作用域重建
        assert_eq!(host.session_id(), identity, "布局重建后必须同一状态实例");
    }
    assert_eq!(host.session().selected(), Tab::Mine, "tab 选择不丢");
    assert_eq!(
        host.session().scroll(Tab::Schedule).to_bits(),
        123.0_f32.to_bits()
    );
    assert_eq!(host.session().draft(Tab::Today), "草稿内容");
}

#[test]
fn subpage_route_survives_split_flip() {
    // 子页全屏覆盖与窗口类别无关 (不变量 5): 翻转不弹子页。
    let mut host = ShellHostState::new("cards");
    host.session_mut().open_subpage();
    host.layout_frame(1280.0, 800.0);
    assert_eq!(host.session().route(), ShellRoute::Subpage);
    host.layout_frame(420.0, 800.0);
    assert_eq!(host.session().route(), ShellRoute::Subpage);
}

#[test]
fn today_first_session_home_is_today_across_flips() {
    let mut host = ShellHostState::new("today");
    let identity = host.session_id();
    host.layout_frame(1280.0, 800.0);
    assert_eq!(host.session_id(), identity);
    assert_eq!(host.session().selected(), Tab::Today);
    assert_eq!(host.session().home(), Tab::Today);
}

#[test]
fn back_contract_is_host_held_across_flips() {
    // back 状态机同宿主持有: 翻转不重置 last_back_at (双击跨几何突变仍成立)。
    let mut host = ShellHostState::new("cards");
    let back_identity = host.back_id();
    let mut clock_ms = 100_000_u64;
    host.press_back(clock_ms);
    host.layout_frame(1280.0, 800.0);
    assert_eq!(host.back_id(), back_identity);
    clock_ms += 100;
    let outcome = host.press_back(clock_ms);
    assert_eq!(
        outcome,
        sleepy_app::shell::back::BackOutcome::Exit,
        "翻转后 100ms 内第二击仍退出"
    );
}
