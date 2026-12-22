//! What feeds the selected mixer track: tracks routed into it, sends and
//! sidechain sends, and a menu that routes another track's output here.

use gpui::component::{
    Sizable as _,
    menu::{DropdownMenu as _, PopupMenuItem},
};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, div, prelude::FluentBuilder as _, px,
};
use studio_core::{MixerTrackIndex, Project};
use studio_state::AppState;
use studio_ui::{ControlExt as _, FlGlyph, FlIcon, ThemeColors, TooltipExt as _};

use super::config::*;
use super::strip::{can_route, route};
use super::types::Mixer;

/// How a track feeds another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Feed {
    /// Its main output.
    Route,
    /// A post-fader send at this level.
    Send(f32),
    /// A sidechain-only send.
    Sidechain,
}

/// Every track that feeds `index`, in track order. A track can feed it
/// through its output and a send at once only if the send is a sidechain,
/// since a track keeps one link per destination.
pub(crate) fn feeds(project: &Project, index: MixerTrackIndex) -> Vec<(MixerTrackIndex, Feed)> {
    project
        .mixer
        .tracks
        .iter()
        .enumerate()
        .map(|(source, track)| (MixerTrackIndex(source as u16), track))
        .filter(|(source, _)| *source != index && *source != MixerTrackIndex::MASTER)
        .flat_map(|(source, track)| {
            let routed = (track.route_to == index).then_some((source, Feed::Route));
            let sent = track.send(index).map(|send| {
                let feed = if send.sidechain {
                    Feed::Sidechain
                } else {
                    Feed::Send(send.level)
                };
                (source, feed)
            });
            routed.into_iter().chain(sent)
        })
        .collect()
}

/// The inputs list and the "route a track here" menu for `index`.
pub(super) fn input_section(
    index: MixerTrackIndex,
    mixer: WeakEntity<Mixer>,
    cx: &App,
) -> AnyElement {
    let colors = studio_ui::theme(cx).colors;
    let project = AppState::global(cx).project.read(cx).project();
    let rows = feeds(project, index)
        .into_iter()
        .enumerate()
        .map(|(position, (source, feed))| {
            let name = project
                .mixer_track(source)
                .map_or_else(String::new, |track| track.name.clone());
            input_row(position, source, feed, name, mixer.clone(), colors)
        })
        .collect::<Vec<_>>();
    div()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_1()
        .pt_1()
        .border_t_1()
        .border_color(colors.border)
        .child(
            div()
                .text_xs()
                .text_color(colors.text_muted)
                .child(INPUTS_TITLE),
        )
        .when(rows.is_empty(), |section| {
            section.child(
                div()
                    .text_xs()
                    .text_color(colors.text_muted)
                    .child(NO_INPUTS_LABEL),
            )
        })
        .children(rows)
        .child(route_here_button(index, colors))
        .into_any_element()
}

fn input_row(
    position: usize,
    source: MixerTrackIndex,
    feed: Feed,
    name: String,
    mixer: WeakEntity<Mixer>,
    colors: ThemeColors,
) -> AnyElement {
    let tag = match feed {
        Feed::Route => INPUT_ROUTE_TAG.to_owned(),
        Feed::Send(level) => format!("{INPUT_SEND_TAG} {}", studio_ui::format_db(level)),
        Feed::Sidechain => SIDECHAIN_TAG.to_owned(),
    };
    div()
        .id(("input", position))
        .h(px(INPUT_ROW_HEIGHT))
        .flex()
        .items_center()
        .gap_1()
        .px_1()
        .rounded_sm()
        .cursor_pointer()
        .hover(|row| row.bg(colors.panel_header))
        .tip(INPUT_HINT_SELECT)
        .control_in(Role::Button, colors)
        .on_click(move |_, _, cx| {
            let _ = mixer.update(cx, |mixer, cx| mixer.select(source, cx));
        })
        .child(
            FlGlyph::new(FlIcon::Insert)
                .size(px(SEND_GLYPH_SIZE))
                .color(colors.accent),
        )
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(colors.accent)
                .child(source.0.to_string()),
        )
        .child(div().flex_1().min_w_0().truncate().text_xs().child(name))
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(colors.text_muted)
                .child(tag),
        )
        .into_any_element()
}

/// Lists every track that can route its output here; a checked one is
/// routed here already, and picking it sends it back to master.
fn route_here_button(index: MixerTrackIndex, colors: ThemeColors) -> impl IntoElement {
    studio_ui::button("route-here")
        .xsmall()
        .w_full()
        .child(
            FlGlyph::new(FlIcon::Route)
                .size(px(SEND_GLYPH_SIZE))
                .color(colors.text),
        )
        .label(ROUTE_HERE_LABEL)
        .dropdown_menu(move |menu, _, cx| {
            let project = AppState::global(cx).project.read(cx).project();
            project.mixer.tracks.iter().enumerate().skip(1).fold(
                menu.scrollable(true).max_h(px(ROUTE_MENU_HEIGHT)),
                |menu, (source, track)| {
                    let source = MixerTrackIndex(source as u16);
                    if source == index {
                        return menu;
                    }
                    let routed = track.route_to == index;
                    menu.item(
                        PopupMenuItem::new(format!("{}  {}", source.0, track.name))
                            .disabled(!routed && !can_route(project, source, index))
                            .checked(routed)
                            .on_click(move |_, _, cx| toggle_route(source, index, routed, cx)),
                    )
                },
            )
        })
}

fn toggle_route(source: MixerTrackIndex, index: MixerTrackIndex, routed: bool, cx: &mut App) {
    let destination = if routed {
        MixerTrackIndex::MASTER
    } else {
        index
    };
    route(source, destination, cx);
}

#[cfg(test)]
mod tests {
    use studio_core::MixerSend;

    use super::*;

    #[test]
    fn lists_routes_sends_and_sidechains_into_a_track() {
        let mut project = Project::new_default();
        let to = MixerTrackIndex(5);
        project.mixer.tracks[1].route_to = to;
        project.mixer.tracks[2]
            .sends
            .push(MixerSend::audio(to, 0.5));
        let mut key = MixerSend::audio(to, 1.0);
        key.sidechain = true;
        project.mixer.tracks[3].sends.push(key);
        assert_eq!(
            feeds(&project, to),
            vec![
                (MixerTrackIndex(1), Feed::Route),
                (MixerTrackIndex(2), Feed::Send(0.5)),
                (MixerTrackIndex(3), Feed::Sidechain),
            ]
        );
        assert!(feeds(&project, MixerTrackIndex(4)).is_empty());
    }

    #[test]
    fn master_lists_tracks_routed_to_it_but_never_itself() {
        let project = Project::new_default();
        let inputs = feeds(&project, MixerTrackIndex::MASTER);
        assert_eq!(inputs.len(), project.mixer.tracks.len() - 1);
        assert!(
            inputs
                .iter()
                .all(|(source, feed)| *source != MixerTrackIndex::MASTER && *feed == Feed::Route)
        );
    }
}
