//! Android v1.1.0 Theme.kt:419-424，SleepyTheme.Buttons。

pub const REGULAR_BUTTON_HEIGHT_DP: f32 = 48.0;
pub const CTA_BUTTON_HEIGHT_DP: f32 = 56.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_heights_match_android() {
        assert_eq!(REGULAR_BUTTON_HEIGHT_DP, 48.0);
        assert_eq!(CTA_BUTTON_HEIGHT_DP, 56.0);
    }
}
