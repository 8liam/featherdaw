//! The right-click menu of a launch slot.

use gpui::component::menu::{PopupMenu, PopupMenuItem};
use gpui::{Context, Window, px};
use studio_core::{ChannelKind, ClipSource, LaunchContent, LaunchSlot, PlaylistTrackId, Tick};
use studio_state::{AppState, start_launch_learn};

use super::config::*;
use super::edits::{clear, fill, set_slot, slot_at, whole};

/// Picks what the cell launches, and its mode and MIDI key once it is filled.
pub(super) fn slot_menu(
    menu: PopupMenu,
    track: PlaylistTrackId,
    scene: u8,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let project = AppState::global(cx).project.read(cx).project();
    let patterns = project.patterns.iter().map(|pattern| {
        let source = ClipSource::Pattern {
            pattern: pattern.id,
            offset: Tick::ZERO,
        };
        (pattern.name.clone(), source)
    });
    let patterns: Vec<_> = patterns.collect();
    let audio = project
        .channels
        .iter()
        .filter(|channel| matches!(channel.kind, ChannelKind::AudioClip { .. }));
    let audio: Vec<_> = audio
        .map(|channel| {
            let source = ClipSource::Audio {
                channel: channel.id,
                offset_frames: 0,
                audio: Default::default(),
            };
            (channel.name.clone(), source)
        })
        .collect();
    let menu = source_menu(menu, MENU_PATTERN, patterns, (track, scene), window, cx);
    let menu = if audio.is_empty() {
        menu.item(PopupMenuItem::new(MENU_AUDIO).disabled(true))
    } else {
        source_menu(menu, MENU_AUDIO, audio, (track, scene), window, cx)
    };
    let menu = menu.item(
        PopupMenuItem::new(MENU_STOP)
            .on_click(move |_, _, cx| fill(track, scene, LaunchContent::Stop, cx)),
    );
    let Some(slot) = slot_at(track, scene, cx) else {
        return menu;
    };
    let menu = menu
        .separator()
        .submenu(MENU_MODE, window, cx, move |menu, _, _| {
            MODE_LABELS.into_iter().fold(menu, |menu, (mode, label)| {
                menu.item(
                    PopupMenuItem::new(label)
                        .checked(slot.mode == mode)
                        .on_click(move |_, _, cx| set_slot(LaunchSlot { mode, ..slot }, cx)),
                )
            })
        })
        .item(
            PopupMenuItem::new(MENU_LEARN)
                .on_click(move |_, _, cx| start_launch_learn(track, scene, cx)),
        );
    let menu = if slot.key.is_some() {
        menu.item(
            PopupMenuItem::new(MENU_FORGET)
                .on_click(move |_, _, cx| set_slot(LaunchSlot { key: None, ..slot }, cx)),
        )
    } else {
        menu
    };
    menu.separator()
        .item(PopupMenuItem::new(MENU_CLEAR).on_click(move |_, _, cx| clear(track, scene, cx)))
}

/// A submenu that fills the cell with one of `sources`.
fn source_menu(
    menu: PopupMenu,
    label: &'static str,
    sources: Vec<(String, ClipSource)>,
    (track, scene): (PlaylistTrackId, u8),
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    menu.submenu(label, window, cx, move |menu, _, _| {
        let menu = menu.scrollable(true).max_h(px(LIST_HEIGHT));
        sources.iter().fold(menu, |menu, (name, source)| {
            let source = *source;
            menu.item(
                PopupMenuItem::new(name.clone())
                    .on_click(move |_, _, cx| fill(track, scene, whole(source), cx)),
            )
        })
    })
}
