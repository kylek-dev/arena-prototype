use crate::practice_window_settings;

#[test]
fn browser_hud_focus_does_not_enable_event_driven_low_power_updates() {
    use bevy::winit::UpdateMode;
    let settings = practice_window_settings(true);
    for focused in [true, false] {
        assert!(matches!(
            settings.update_mode(focused),
            UpdateMode::Continuous
        ));
    }
    assert!(matches!(
        practice_window_settings(false).unfocused_mode,
        UpdateMode::Reactive { .. }
    ));
}
