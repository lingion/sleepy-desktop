//! 主题切换色彩缓动。对位安卓 Theme.kt:470-531 的 transitioning 色彩槽:
//! 每个角色各自 animateColorAsState, 规格 MotionScheme.expressive().defaultEffectsSpec
//! (临界阻尼, 质量 1, 刚度 1600)。首次出现直接是目标色, 不播动画。
//! 深浅标志、界面风格、课程色板不经过本模块, 由调用方立即切换。

use crate::render::segmented::lerp_color;
use crate::theme::palette::WakeUpColorScheme;
use sleepy_glass::physics::{SpringDescription, SpringState};

#[derive(Clone)]
pub struct SchemeMotion {
    from: WakeUpColorScheme,
    target: WakeUpColorScheme,
    progress: SpringState,
    time: f64,
}

macro_rules! lerp_scheme {
    ($from:expr, $to:expr, $fraction:expr, $($role:ident),+ $(,)?) => {
        WakeUpColorScheme {
            $($role: lerp_color($from.$role, $to.$role, $fraction),)+
        }
    };
}

impl SchemeMotion {
    pub fn new(scheme: WakeUpColorScheme, now: f64) -> Self {
        Self {
            from: scheme,
            target: scheme,
            progress: SpringState::new(1.0),
            time: now,
        }
    }

    pub fn sample(&mut self, target: WakeUpColorScheme, now: f64) -> WakeUpColorScheme {
        self.progress.tick_delta((now - self.time).max(0.0));
        self.time = now;
        if target != self.target {
            self.from = self.current();
            self.target = target;
            self.progress.jump_to(0.0);
            self.progress.spring_to(
                1.0,
                SpringDescription::with_damping_ratio(1.0, 1600.0, 1.0)
                    .expect("constant effects spring"),
            );
        }
        self.current()
    }

    pub fn is_running(&self) -> bool {
        self.progress.is_running
    }

    fn current(&self) -> WakeUpColorScheme {
        if !self.progress.is_running {
            return self.target;
        }
        lerp_scheme!(
            self.from,
            self.target,
            self.progress.value,
            primary,
            on_primary,
            primary_container,
            on_primary_container,
            secondary,
            on_secondary,
            secondary_container,
            on_secondary_container,
            tertiary,
            on_tertiary,
            tertiary_container,
            on_tertiary_container,
            background,
            on_background,
            surface,
            on_surface,
            surface_variant,
            on_surface_variant,
            surface_container_lowest,
            surface_container_low,
            surface_container,
            surface_container_high,
            surface_container_highest,
            outline,
            outline_variant,
            scrim,
            error,
            on_error,
            error_container,
            on_error_container,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::palette::by_key;
    use egui::Color32;

    fn light_and_dark() -> (WakeUpColorScheme, WakeUpColorScheme) {
        let preset = by_key(None);
        (preset.light, preset.dark)
    }

    fn assert_color_close(actual: Color32, expected: Color32) {
        let pairs = [
            (actual.r(), expected.r()),
            (actual.g(), expected.g()),
            (actual.b(), expected.b()),
            (actual.a(), expected.a()),
        ];
        for (got, want) in pairs {
            assert!(
                got.abs_diff(want) <= 1,
                "{actual:?} 与 {expected:?} 相差超过 1"
            );
        }
    }

    #[test]
    fn first_sample_is_target_without_animation() {
        let (light, _) = light_and_dark();
        let mut motion = SchemeMotion::new(light, 0.0);
        assert_eq!(motion.sample(light, 0.0), light);
        assert!(!motion.is_running());
    }

    #[test]
    fn theme_switch_eases_every_role_and_settles() {
        let (light, dark) = light_and_dark();
        let mut motion = SchemeMotion::new(light, 0.0);
        assert_eq!(motion.sample(dark, 1.0), light);
        assert!(motion.is_running());
        let mid = motion.sample(dark, 1.05);
        let low = light.background.r().min(dark.background.r());
        let high = light.background.r().max(dark.background.r());
        let r = mid.background.r();
        assert!(
            r > low && r < high,
            "中途 r={r} 应位于 {low} 与 {high} 之间"
        );
        assert_eq!(motion.sample(dark, 2.0), dark);
        assert!(!motion.is_running());
    }

    #[test]
    fn interrupted_switch_starts_from_current_color() {
        let (light, dark) = light_and_dark();
        let mut motion = SchemeMotion::new(light, 0.0);
        motion.sample(dark, 1.0);
        let mid = motion.sample(dark, 1.05);
        let reversed = motion.sample(light, 1.05);
        assert_color_close(reversed.background, mid.background);
        assert_eq!(motion.sample(light, 3.0), light);
    }
}
