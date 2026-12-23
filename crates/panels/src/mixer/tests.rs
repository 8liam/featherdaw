//! Mixer strip layout.

use gpui::{TestAppContext, VisualTestContext, px, size};
use studio_state::AppState;

use super::Mixer;
use super::config::{FADER_TOP, METER_GAP, STRIP_WIDTHS};

#[gpui::test]
fn the_meter_sits_beside_a_fader_of_the_same_length(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
    });
    let (mixer, cx) = cx.add_window_view(Mixer::new);
    let bounds = |name, cx: &mut VisualTestContext| cx.debug_bounds(name).unwrap();
    for height in [200.0, 400.0, 900.0] {
        cx.simulate_resize(size(px(900.0), px(height)));
        for (label, width) in STRIP_WIDTHS {
            mixer.update(cx, |mixer, cx| mixer.set_strip_width(px(width), cx));
            // The faders fit the height on the frame after it is measured.
            cx.run_until_parked();
            cx.run_until_parked();
            let strip = bounds("mixer-strip-1", cx);
            let fader = bounds("mixer-fader-1", cx);
            let meter = bounds("mixer-meter-1", cx);
            let record = bounds("mixer-record-1", cx);
            assert_eq!(strip.size.width, px(width), "{label}");
            assert_eq!(fader.top() - strip.top(), px(FADER_TOP), "{label}");
            assert_eq!(fader.top(), meter.top(), "{label}");
            assert_eq!(fader.bottom(), meter.bottom(), "{label}");
            // The fader's box keeps the meter's place free at its right end.
            assert_eq!(fader.right(), meter.right(), "{label}");
            let shown = fader.size.width - meter.size.width - px(METER_GAP);
            assert_eq!(
                meter.left() - fader.left(),
                shown + px(METER_GAP),
                "{label}"
            );
            assert!(strip.left() <= record.left(), "{label}");
            assert!(record.right() < strip.right(), "{label}");
            if height >= 400.0 {
                assert_eq!(strip.size.height, px(height), "{label}");
            }
        }
    }
}
