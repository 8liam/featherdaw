//! The rack display filter and its groups: cycle, rename, delete, select.

use gpui::component::input::{InputEvent, InputState};
use gpui::{App, AppContext as _, Context, SharedString, Window};
use studio_core::rack::{channel_groups, rename_channel_group};
use studio_state::AppState;

use super::super::config::*;
use super::super::types::{ChannelRack, RackFilter, apply, batch, select};

impl ChannelRack {
    /// Shows only channels that pass `filter`; `None` shows them all.
    pub(in crate::channel_rack) fn set_filter(
        &mut self,
        filter: Option<RackFilter>,
        cx: &mut Context<Self>,
    ) {
        self.filter = filter;
        cx.notify();
    }

    /// Shows the filter `delta` places after the current one, wrapping
    /// around.
    pub(super) fn cycle_filter(&mut self, delta: isize, cx: &mut Context<Self>) {
        let choices = filter_choices(cx);
        let at = choices
            .iter()
            .position(|choice| *choice == self.filter)
            .unwrap_or(0);
        let next = (at as isize + delta).rem_euclid(choices.len() as isize) as usize;
        self.set_filter(choices[next].clone(), cx);
    }

    /// Shows every channel once the filter's group has no channels left.
    pub(super) fn drop_empty_filter(&mut self, cx: &App) {
        if let Some(RackFilter::Group(group)) = &self.filter {
            let project = AppState::global(cx).project.read(cx).project();
            if !channel_groups(project).contains(&group.as_ref()) {
                self.filter = None;
            }
        }
    }

    /// Opens the name field of `group` in the rack title bar.
    pub(in crate::channel_rack) fn start_group_rename(
        &mut self,
        group: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_value(group.clone(), window, cx);
            input.select_all(window, cx);
            input.focus(window, cx);
            input
        });
        let subscription = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. })
                && let Some((group, ..)) = this.group_rename.take()
            {
                let name = input.read(cx).value();
                this.rename_group(&group, Some(name.trim()), cx);
                if matches!(event, InputEvent::PressEnter { .. }) {
                    window.focus(&this.focus_handle, cx);
                }
                cx.notify();
            }
        });
        self.group_rename = Some((group, input, subscription));
        cx.notify();
    }

    /// Renames `group` on all its channels, cut to the longest name a group
    /// may have; `None` deletes it. A blank name changes nothing. The filter
    /// follows the new name.
    pub(in crate::channel_rack) fn rename_group(
        &mut self,
        group: &str,
        name: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let name = name.map(|name| {
            name.chars()
                .take(studio_core::MAX_CHANNEL_GROUP_CHARS)
                .collect::<String>()
        });
        if name.as_deref() == Some("") {
            return;
        }
        let project = AppState::global(cx).project.read(cx).project();
        let edits = rename_channel_group(project, group, name.as_deref());
        let label = match name {
            Some(_) => RENAME_GROUP,
            None => DELETE_GROUP,
        };
        if edits.is_empty() || !apply(batch(label, edits), cx) {
            return;
        }
        if self.filter == Some(RackFilter::Group(group.to_owned().into())) {
            self.set_filter(name.map(|name| RackFilter::Group(name.into())), cx);
        }
    }

    /// Selects every channel in `group`.
    pub(in crate::channel_rack) fn select_group(&self, group: &str, cx: &mut App) {
        let channels = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .channels
            .iter()
            .filter(|channel| channel.group.as_deref() == Some(group))
            .map(|channel| channel.id)
            .collect();
        select(channels, cx);
    }
}

/// The display filters: all, unsorted, then each group in use in rack order.
pub(in crate::channel_rack) fn filter_choices(cx: &App) -> Vec<Option<RackFilter>> {
    let project = AppState::global(cx).project.read(cx).project();
    [None, Some(RackFilter::Unsorted)]
        .into_iter()
        .chain(
            channel_groups(project)
                .into_iter()
                .map(|group| Some(RackFilter::Group(group.to_owned().into()))),
        )
        .collect()
}
