use gpui::TestAppContext;
use studio_plugin::{ProcessorId, builtin};
use studio_state::AppState;

use super::component::{Pick, pick};

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
    });
}

#[gpui::test]
fn instruments_add_a_selected_channel_and_effects_go_to_its_track(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        let synth = ProcessorId::new(builtin::SYNTH_ID);
        let picked = pick(&synth, cx);
        let id = AppState::global(cx).workspace.read(cx).selected_channels[0];
        assert_eq!(picked, Ok(Pick::Channel(id)));
        let app = AppState::global(cx);
        assert_eq!(app.workspace.read(cx).selected_channels.first(), Some(&id));
        let track = app
            .project
            .read(cx)
            .project()
            .channel(id)
            .unwrap()
            .mixer_track;
        let reverb = ProcessorId::new(builtin::REVERB_ID);
        assert_eq!(pick(&reverb, cx), Ok(Pick::Effect(track)));
        let project = AppState::global(cx).project.read(cx).project();
        let effects = &project.mixer_track(track).unwrap().effects;
        assert_eq!(effects.last().unwrap().processor.processor, reverb);
        assert!(pick(&ProcessorId::new("nobody.nothing"), cx).is_err());
    });
}
