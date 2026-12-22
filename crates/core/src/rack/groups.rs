//! Channel filter groups. A group exists while a channel is in it.

use crate::edit::{ChannelField, Edit};
use crate::project::Project;

/// Groups channels use, in rack order, once each.
pub fn channel_groups(project: &Project) -> Vec<&str> {
    let mut groups = Vec::new();
    for group in project
        .channels
        .iter()
        .filter_map(|channel| channel.group.as_deref())
    {
        if !groups.contains(&group) {
            groups.push(group);
        }
    }
    groups
}

/// Edits that rename filter group `group` to `name` on every channel in it,
/// or with `None` delete the group and leave its channels unsorted. A name
/// another group has merges the two. Empty when nothing changes.
pub fn rename_channel_group(project: &Project, group: &str, name: Option<&str>) -> Vec<Edit> {
    if name == Some(group) {
        return Vec::new();
    }
    project
        .channels
        .iter()
        .filter(|channel| channel.group.as_deref() == Some(group))
        .map(|channel| Edit::SetChannel {
            id: channel.id,
            field: ChannelField::Group(name.map(str::to_owned)),
        })
        .collect()
}
