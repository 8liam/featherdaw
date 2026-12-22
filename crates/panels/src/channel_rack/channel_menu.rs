//! FL's channel operations menu, opened by right-clicking a channel button.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher as _, Hasher as _};

use gpui::component::menu::{PopupMenu, PopupMenuItem};
use gpui::{App, Context, SharedString, WeakEntity, Window};
use studio_core::rack::{bar_beat_step, channel_groups, steps_per_bar, steps_per_signature_beat};
use studio_core::{
    ChannelField, ChannelIcon, ChannelId, Edit, MAX_LOOP_STEPS, ProcessorKey, Rgb, SampleTarget,
    TimeSignature, target_sample,
};
use studio_state::AppState;
use studio_state::actions::{ResampleSource, request_resample};

use super::actions::RackCommand;
use super::config::*;
use super::types::{ChannelRack, apply, batch, select};
use crate::plugin_sandbox::sandbox_items;

impl ChannelRack {
    /// Makes `id` part of the selection, alone when it was not selected, so
    /// the selection commands act on the clicked channel as in FL.
    fn target_channel(&mut self, id: ChannelId, cx: &mut Context<Self>) {
        if !self.selection.1.contains(&id) {
            let only = [id].into_iter().collect::<studio_state::ChannelSelection>();
            self.selection.1 = only.clone();
            select(only, cx);
        }
    }

    /// Runs `command` on the selection after targeting `id`.
    fn command_on(
        &mut self,
        id: ChannelId,
        command: RackCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.target_channel(id, cx);
        self.command(&command, window, cx);
    }

    /// Recolors the selection after targeting `id`.
    pub(super) fn color_on(&mut self, id: ChannelId, color: Rgb, cx: &mut Context<Self>) {
        self.target_channel(id, cx);
        self.last_color = Some(color);
        let edits = self
            .selection
            .1
            .iter()
            .map(|channel| Edit::SetChannel {
                id: *channel,
                field: ChannelField::Color(color),
            })
            .collect::<Vec<_>>();
        if !edits.is_empty() {
            apply(batch(SET_COLOR, edits), cx);
        }
    }

    /// Sets the loop length of the selection after targeting `id`; `None`
    /// follows the pattern.
    pub(super) fn loop_on(&mut self, id: ChannelId, steps: Option<u32>, cx: &mut Context<Self>) {
        self.target_channel(id, cx);
        self.set_selection(SET_LOOP, || ChannelField::LoopSteps(steps), cx);
    }

    /// Puts the selection in filter group `group` after targeting `id`;
    /// `None` is unsorted.
    pub(super) fn group_on(
        &mut self,
        id: ChannelId,
        group: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.target_channel(id, cx);
        let group = group.map(|group| group.to_string());
        self.set_selection(SET_GROUP, || ChannelField::Group(group.clone()), cx);
    }

    /// Sets `field` on every selected channel as one undo step.
    fn set_selection(
        &mut self,
        label: &'static str,
        field: impl Fn() -> ChannelField,
        cx: &mut Context<Self>,
    ) {
        let edits = self
            .selection
            .1
            .iter()
            .map(|channel| Edit::SetChannel {
                id: *channel,
                field: field(),
            })
            .collect::<Vec<_>>();
        if !edits.is_empty() {
            apply(batch(label, edits), cx);
        }
    }

    /// Recolors the selection after targeting `id` with a palette color that
    /// differs from `id`'s current one.
    pub(super) fn random_color_on(&mut self, id: ChannelId, cx: &mut Context<Self>) {
        let current = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .channel(id)
            .map(|channel| channel.color);
        let others: Vec<Rgb> = CHANNEL_COLORS
            .into_iter()
            .map(|(_, color)| color)
            .filter(|color| Some(*color) != current)
            .collect();
        let pick = RandomState::new().build_hasher().finish();
        if let Some(color) = usize::try_from(pick % others.len().max(1) as u64)
            .ok()
            .and_then(|index| others.get(index))
        {
            self.color_on(id, *color, cx);
        }
    }

    /// Gives the selection `icon` after targeting `id`.
    pub(super) fn icon_on(
        &mut self,
        id: ChannelId,
        icon: Option<ChannelIcon>,
        cx: &mut Context<Self>,
    ) {
        self.target_channel(id, cx);
        let edits = self
            .selection
            .1
            .iter()
            .map(|channel| Edit::SetChannel {
                id: *channel,
                field: ChannelField::Icon(icon),
            })
            .collect::<Vec<_>>();
        if !edits.is_empty() {
            apply(batch(SET_ICON, edits), cx);
        }
    }
}

/// The channel operations menu for `id`.
pub(super) fn channel_menu(
    menu: PopupMenu,
    rack: WeakEntity<ChannelRack>,
    id: ChannelId,
    name: String,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let rename = rack.clone();
    let graph = rack.clone();
    let menu = menu
        .item(
            PopupMenuItem::new(MENU_PIANO_ROLL).on_click(move |_, _, cx| {
                let workspace = AppState::global(cx).workspace.clone();
                workspace.update(cx, |state, cx| state.open_piano_roll(None, id, cx));
            }),
        )
        .item(
            PopupMenuItem::new(MENU_RENAME).on_click(move |_, window, cx| {
                let _ = rename.update(cx, |rack, cx| {
                    rack.start_rename(id, &name, window, cx);
                });
            }),
        )
        .item(
            PopupMenuItem::new(MENU_GRAPH_EDITOR).on_click(move |_, _, cx| {
                let _ = graph.update(cx, |rack, cx| {
                    rack.selection.1 = [id].into_iter().collect();
                    select(rack.selection.1.clone(), cx);
                    rack.graph.visible = true;
                    cx.notify();
                });
            }),
        )
        .item(
            PopupMenuItem::new(MENU_CHANNEL_SETTINGS).on_click(move |_, window, cx| {
                super::settings::open_settings_dialog(id, window, cx);
            }),
        );
    let target = SampleTarget::Channel(id);
    let sample = target_sample(AppState::global(cx).project.read(cx).project(), target).ok();
    let menu = match sample {
        Some(path) => menu.item(
            PopupMenuItem::new(MENU_EDIT_SAMPLE).on_click(move |_, _, cx| {
                let workspace = AppState::global(cx).workspace.clone();
                workspace.update(cx, |state, cx| {
                    state.open_audio_editor(path.clone(), Some(target), cx);
                });
            }),
        ),
        None => menu,
    };
    let cuts_itself = AppState::global(cx)
        .project
        .read(cx)
        .project()
        .channel(id)
        .is_some_and(|channel| channel.voice.cuts_itself());
    let menu = menu.item(
        PopupMenuItem::new(MENU_CUT_ITSELF)
            .checked(cuts_itself)
            .on_click(move |_, _, cx| super::voice_settings::toggle_cut_itself(id, cx)),
    );
    let colors = rack.clone();
    let menu = menu.submenu(MENU_COLOR, window, cx, move |menu, _, _| {
        CHANNEL_COLORS
            .into_iter()
            .fold(menu, |menu, (label, color)| {
                let rack = colors.clone();
                menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                    let _ = rack.update(cx, |rack, cx| rack.color_on(id, color, cx));
                }))
            })
    });
    let random = rack.clone();
    let menu = menu.item(
        PopupMenuItem::new(MENU_RANDOM_COLOR).on_click(move |_, _, cx| {
            let _ = random.update(cx, |rack, cx| rack.random_color_on(id, cx));
        }),
    );
    let current_icon = AppState::global(cx)
        .project
        .read(cx)
        .project()
        .channel(id)
        .and_then(|channel| channel.icon);
    let icons = rack.clone();
    let menu = menu.submenu(MENU_ICON, window, cx, move |menu, _, _| {
        studio_ui::CHANNEL_ICON_CHOICES
            .into_iter()
            .fold(menu, |menu, (label, icon)| {
                let rack = icons.clone();
                menu.item(
                    PopupMenuItem::new(label)
                        .checked(icon == current_icon)
                        .on_click(move |_, _, cx| {
                            let _ = rack.update(cx, |rack, cx| rack.icon_on(id, icon, cx));
                        }),
                )
            })
    });
    let menu = [
        (MENU_CLONE, RackCommand::Clone),
        (MENU_DELETE, RackCommand::Delete),
        (MENU_MOVE_UP, RackCommand::Move(-1)),
        (MENU_MOVE_DOWN, RackCommand::Move(1)),
        (MENU_ROUTE, RackCommand::Route),
    ]
    .into_iter()
    .fold(menu.separator(), |menu, item| {
        targeted_item(menu, &rack, id, item)
    });
    let menu = [(MENU_RESAMPLE, false), (MENU_RESAMPLE_REPLACE, true)]
        .into_iter()
        .fold(menu.separator(), |menu, (label, replace)| {
            menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                request_resample(ResampleSource::Channel(id), replace, cx);
            }))
        });
    let menu = FILL_SPACINGS
        .into_iter()
        .fold(menu.separator(), |menu, (every, offset)| {
            let label = fill_label(every, offset);
            let rack = rack.clone();
            menu.item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
                let _ = rack.update(cx, |this, cx| {
                    this.command_on(id, RackCommand::Fill { every, offset }, window, cx);
                });
            }))
        });
    let menu = [
        (MENU_REVERSE, RackCommand::Reverse),
        (MENU_RANDOMIZE, RackCommand::Randomize),
    ]
    .into_iter()
    .fold(menu, |menu, item| targeted_item(menu, &rack, id, item));
    let (current_loop, current_group, groups, signature) = {
        let project = AppState::global(cx).project.read(cx).project();
        let channel = project.channel(id);
        (
            channel.and_then(|channel| channel.loop_steps),
            channel.and_then(|channel| channel.group.clone()),
            group_choices(project),
            project.time_signature,
        )
    };
    let loops = rack.clone();
    let loop_menu = match current_loop {
        Some(steps) => format!("{MENU_LOOP}: {}", loop_label(steps, signature)),
        None => MENU_LOOP.to_owned(),
    };
    let menu = menu.submenu(loop_menu, window, cx, move |menu, _, _| {
        let pattern = loops.clone();
        let menu = menu.item(
            PopupMenuItem::new(MENU_LOOP_PATTERN)
                .checked(current_loop.is_none())
                .on_click(move |_, _, cx| {
                    let _ = pattern.update(cx, |rack, cx| rack.loop_on(id, None, cx));
                }),
        );
        let units = [
            (LOOP_BAR, steps_per_bar(signature), LOOP_BAR_CHOICES),
            (
                LOOP_BEAT,
                steps_per_signature_beat(signature),
                LOOP_BEAT_CHOICES,
            ),
        ]
        .into_iter()
        .flat_map(|(unit, size, counts)| counts.map(|count| (count * size, counted(count, unit))))
        .chain(LOOP_CHOICES.map(|steps| (steps, loop_label(steps, signature))))
        .filter(|(steps, _)| *steps <= MAX_LOOP_STEPS);
        units.fold(menu, |menu, (steps, label)| {
            let rack = loops.clone();
            menu.item(
                PopupMenuItem::new(label)
                    .checked(current_loop == Some(steps))
                    .on_click(move |_, _, cx| {
                        let _ = rack.update(cx, |rack, cx| rack.loop_on(id, Some(steps), cx));
                    }),
            )
        })
    });
    let grouping = rack.clone();
    let menu = menu.submenu(MENU_GROUP, window, cx, move |menu, _, _| {
        let none = grouping.clone();
        let menu = menu.item(
            PopupMenuItem::new(MENU_GROUP_NONE)
                .checked(current_group.is_none())
                .on_click(move |_, _, cx| {
                    let _ = none.update(cx, |rack, cx| rack.group_on(id, None, cx));
                }),
        );
        let menu = groups.iter().cloned().fold(menu, |menu, group| {
            let rack = grouping.clone();
            let checked = current_group.as_deref() == Some(group.as_ref());
            let label = group.clone();
            menu.item(
                PopupMenuItem::new(label)
                    .checked(checked)
                    .on_click(move |_, _, cx| {
                        let group = group.clone();
                        let _ = rack.update(cx, |rack, cx| rack.group_on(id, Some(group), cx));
                    }),
            )
        });
        match &current_group {
            Some(group) => group_items(menu.separator(), grouping.clone(), group.clone().into()),
            None => menu,
        }
    });
    let menu = [
        (MENU_CUT, RackCommand::Cut),
        (MENU_COPY, RackCommand::Copy),
        (MENU_PASTE, RackCommand::Paste),
    ]
    .into_iter()
    .fold(menu.separator(), |menu, item| {
        targeted_item(menu, &rack, id, item)
    });
    let menu = sandbox_items(menu, ProcessorKey::Channel(id), window, cx);
    crate::controllers::channel_items(menu, id, window, cx)
}

/// "1 bar", "2 bars".
fn counted(count: u32, unit: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural}")
}

/// A loop length in steps and as Bar:Beat:Step: "5 steps (0:1:1)".
pub(super) fn loop_label(steps: u32, signature: TimeSignature) -> String {
    format!(
        "{} ({})",
        counted(steps, LOOP_STEP),
        bar_beat_step(steps, signature)
    )
}

/// Select, rename and delete items for a filter group in use.
pub(super) fn group_items(
    menu: PopupMenu,
    rack: WeakEntity<ChannelRack>,
    group: SharedString,
) -> PopupMenu {
    let (select_rack, select_name) = (rack.clone(), group.clone());
    let (rename_rack, rename_name) = (rack.clone(), group.clone());
    menu.item(
        PopupMenuItem::new(format!("{MENU_GROUP_SELECT} {group}")).on_click(move |_, _, cx| {
            let _ = select_rack.update(cx, |rack, cx| rack.select_group(&select_name, cx));
        }),
    )
    .item(
        PopupMenuItem::new(format!("{MENU_GROUP_RENAME} {group}...")).on_click(
            move |_, window, cx| {
                let _ = rename_rack.update(cx, |rack, cx| {
                    rack.start_group_rename(rename_name.clone(), window, cx)
                });
            },
        ),
    )
    .item(
        PopupMenuItem::new(format!("{MENU_GROUP_DELETE} {group}")).on_click(move |_, _, cx| {
            let _ = rack.update(cx, |rack, cx| rack.rename_group(&group, None, cx));
        }),
    )
}

/// Filter groups to offer: the default names, then any other group a
/// channel uses, in rack order.
pub(super) fn group_choices(project: &studio_core::Project) -> Vec<SharedString> {
    let mut groups = GROUP_CHOICES
        .into_iter()
        .map(SharedString::new_static)
        .collect::<Vec<_>>();
    for group in channel_groups(project) {
        if !groups.iter().any(|known| known.as_ref() == group) {
            groups.push(SharedString::from(group.to_owned()));
        }
    }
    groups
}

/// "Fill each N steps", plus "from step M" (counted from 1) when offset.
pub(super) fn fill_label(every: u32, offset: u32) -> String {
    if offset == 0 {
        format!("{MENU_FILL} {every} {MENU_FILL_ITEM}")
    } else {
        format!(
            "{MENU_FILL} {every} {MENU_FILL_ITEM} {MENU_FILL_FROM} {}",
            offset + 1
        )
    }
}

fn targeted_item(
    menu: PopupMenu,
    rack: &WeakEntity<ChannelRack>,
    id: ChannelId,
    (label, command): (&'static str, RackCommand),
) -> PopupMenu {
    let rack = rack.clone();
    menu.item(
        PopupMenuItem::new(label).on_click(move |_, window, cx: &mut App| {
            let _ = rack.update(cx, |this, cx| this.command_on(id, command, window, cx));
        }),
    )
}
