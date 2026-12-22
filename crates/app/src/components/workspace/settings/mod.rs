//! The settings window: one dialog with FL's tab strip.

mod appearance;
mod apply;
mod config;
mod devices;
mod tabs;
mod types;

use std::rc::Rc;

use gpui::component::{
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::DialogFooter,
    input::{InputState, TextareaState},
    tab::TabBar,
};
use gpui::{AppContext as _, Context, ParentElement as _, Styled as _, Window, div, px};
use studio_core::{MPE_MEMBERS_MAX, MpeMode, TIME_SIGNATURE_NUMERATOR_MAX, TimeSignature};
use studio_state::{AppState, SettingsTab};

use self::config::*;
use self::types::{Draft, Fields, InfoFields, ProjectFields};
use super::types::Workspace;
use crate::audio;

impl Workspace {
    /// Opens the settings window on `tab`.
    pub(super) fn open_settings(
        &mut self,
        tab: SettingsTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_dialog(cx) {
            return;
        }
        let fields = fields(window, cx);
        let current = audio::settings(cx);
        let recording = AppState::global(cx).workspace.read(cx).record_filter;
        let draft = cx.new(|_| Draft {
            tab,
            recording,
            midi_all: current.midi_inputs.is_none(),
            midi_selected: current.midi_inputs.unwrap_or_default(),
            debug_overlay: self.overlay.shown(),
        });
        let workspace = cx.weak_entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let selected = draft.read(cx).tab;
            let strip = TabBar::new("settings-tabs")
                .underline()
                .selected_index(selected.index())
                .children(SettingsTab::ALL.map(|tab| studio_ui::tab(tab.label(), cx)))
                .on_click({
                    let draft = draft.clone();
                    move |index, _, cx| {
                        if let Some(tab) = SettingsTab::ALL.get(*index).copied() {
                            draft.update(cx, |draft, cx| {
                                draft.tab = tab;
                                cx.notify();
                            });
                        }
                    }
                });
            let apply = {
                let draft = draft.clone();
                let fields = fields.clone();
                let workspace = workspace.clone();
                move |window: &mut Window, cx: &mut gpui::App| {
                    apply::apply(&draft, &fields, &workspace, window, cx);
                }
            };
            dialog
                .title(TITLE)
                .w(px(WIDTH))
                .child(
                    div().flex().flex_col().gap_3().child(strip).child(
                        div()
                            .h(px(BODY_HEIGHT))
                            .child(tabs::body(selected, &draft, &fields, cx)),
                    ),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("settings-cancel")
                                .label(CANCEL)
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("settings-apply")
                                .primary()
                                .label(APPLY)
                                .on_click(move |_, window, cx| apply(window, cx)),
                        ),
                )
        });
    }
}

fn fields(window: &mut Window, cx: &mut Context<Workspace>) -> Fields {
    let current = audio::settings(cx);
    let project = AppState::global(cx).project.read(cx).project();
    let tempo = project.tempo.0.to_string();
    let signature: TimeSignature = project.time_signature;
    let mpe = project.mpe;
    let meta = project.meta.clone();
    let numerators: Vec<u32> = (1..=u32::from(TIME_SIGNATURE_NUMERATOR_MAX)).collect();
    let autosave_minutes = studio_utils::paths::config_dir()
        .ok()
        .and_then(|config| crate::autosave::interval_minutes(&config).ok())
        .unwrap_or(AUTOSAVE_MINUTES[2]);
    let text = |value: String, window: &mut Window, cx: &mut Context<Workspace>| {
        cx.new(|cx| InputState::new(window, cx).default_value(value))
    };
    Fields {
        devices: Rc::new(devices::devices(&current, window, cx)),
        ports: Rc::new(devices::midi_ports(&current)),
        autosave: devices::numeric_choice(&AUTOSAVE_MINUTES, autosave_minutes, window, cx),
        count_in_bars: devices::numeric_choice(
            &COUNT_IN_BAR_CHOICES,
            u32::from(AppState::global(cx).workspace.read(cx).count_in_bars),
            window,
            cx,
        ),
        theme: Rc::new(appearance::theme_field(window, cx)),
        project: Rc::new(ProjectFields {
            tempo: text(tempo, window, cx),
            numerator: devices::numeric_choice(
                &numerators,
                u32::from(signature.numerator),
                window,
                cx,
            ),
            denominator: devices::numeric_choice(
                &DENOMINATORS,
                u32::from(signature.denominator),
                window,
                cx,
            ),
            mpe_mode: devices::make_choice(
                MpeMode::ALL.map(|mode| mpe_label(mode).into()).to_vec(),
                MpeMode::ALL
                    .iter()
                    .position(|mode| *mode == mpe.mode)
                    .unwrap_or(0),
                window,
                cx,
            ),
            mpe_members: devices::numeric_choice(
                &(1..=u32::from(MPE_MEMBERS_MAX)).collect::<Vec<_>>(),
                u32::from(mpe.members),
                window,
                cx,
            ),
            mpe_bend_range: devices::numeric_choice(
                &MPE_BEND_RANGES,
                u32::from(mpe.bend_range),
                window,
                cx,
            ),
        }),
        info: Rc::new(InfoFields {
            title: text(meta.info.title, window, cx),
            genre: text(meta.info.genre, window, cx),
            author: text(meta.author, window, cx),
            text: cx.new(|cx| TextareaState::new(window, cx).default_value(meta.info.text)),
        }),
    }
}
