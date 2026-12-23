//! Mixer controls for the floating panel title bar.

use gpui::component::button::ButtonVariants as _;
use gpui::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui::component::{Selectable as _, Sizable as _};
use gpui::{
    AnyView, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, WeakEntity, Window, div, px,
};
use studio_ui::TooltipExt as _;
use studio_ui::{FlGlyph, FlIcon, theme};

use super::component::edits::unmute_all;
use super::config::*;
use super::types::Mixer;

/// The mixer menu arrow, the title and the inspector toggle, shown in the
/// panel title bar.
pub struct MixerHeader {
    mixer: WeakEntity<Mixer>,
    _subscription: Subscription,
}

impl MixerHeader {
    /// Header controls that follow `mixer`.
    pub fn new(mixer: &Entity<Mixer>, cx: &mut Context<Self>) -> Self {
        Self {
            mixer: mixer.downgrade(),
            _subscription: cx.observe(mixer, |_, _, cx| cx.notify()),
        }
    }
}

impl Mixer {
    /// The title bar controls for `mixer`, for `FloatingPanel::set_header_controls`.
    pub fn header_controls(mixer: &Entity<Self>, cx: &mut App) -> AnyView {
        cx.new(|cx| MixerHeader::new(mixer, cx)).into()
    }
}

type MixerCommand = fn(&mut Mixer, &mut Window, &mut Context<Mixer>);

impl Render for MixerHeader {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme(cx);
        let (colors, tool) = (palette.colors, palette.sizes.title_tool);
        let mixer = self.mixer.clone();
        let title = self
            .mixer
            .upgrade()
            .map(|mixer| mixer.read(cx).panel_title(cx));
        let inspector = self
            .mixer
            .upgrade()
            .is_some_and(|mixer| mixer.read(cx).inspector_visible);
        let toggle = self.mixer.clone();
        let inspector_button = studio_ui::button("mixer-inspector")
            .ghost()
            .xsmall()
            .size(tool)
            .selected(inspector)
            .tip(INSPECTOR_HINT)
            .child(
                FlGlyph::new(FlIcon::FxSlot)
                    .size(px(INSPECTOR_GLYPH_SIZE))
                    .color(if inspector {
                        colors.accent
                    } else {
                        colors.text_muted
                    }),
            )
            .on_click(move |_, _, cx| {
                let _ = toggle.update(cx, |mixer, cx| mixer.toggle_inspector(cx));
            });
        let menu_button = studio_ui::button("mixer-menu")
            .ghost()
            .xsmall()
            .size(tool)
            .tip(MIXER_MENU)
            .child(
                FlGlyph::new(FlIcon::MenuTriangle)
                    .size(px(HEADER_GLYPH_SIZE))
                    .color(colors.text),
            )
            .dropdown_menu(move |menu, _, cx| {
                let commands: [(&'static str, MixerCommand); 7] = [
                    (MENU_RENAME, |mixer, window, cx| mixer.rename(window, cx)),
                    (MENU_SOLO, |mixer, _, cx| mixer.toggle_solo(cx)),
                    (MENU_LINK, |mixer, _, cx| mixer.link_channels(cx)),
                    (MENU_MOVE_LEFT, |mixer, _, cx| mixer.move_track(-1, cx)),
                    (MENU_MOVE_RIGHT, |mixer, _, cx| mixer.move_track(1, cx)),
                    (MENU_SELECT_ALL, |mixer, _, cx| {
                        mixer.set_selection(mixer.selected, true, cx);
                    }),
                    (MENU_UNMUTE_ALL, |_, _, cx| {
                        unmute_all(cx);
                    }),
                ];
                let menu = commands
                    .into_iter()
                    .fold(menu, |menu, item| command_item(menu, &mixer, item));
                let widths = mixer.upgrade().map(|mixer| mixer.read(cx).strip_width);
                let menu = STRIP_WIDTHS
                    .iter()
                    .fold(menu.separator(), |menu, &(label, width)| {
                        let mixer = mixer.clone();
                        menu.item(
                            PopupMenuItem::new(label)
                                .checked(widths == Some(px(width)))
                                .on_click(move |_, _, cx| {
                                    let _ = mixer.update(cx, |mixer, cx| {
                                        mixer.set_strip_width(px(width), cx)
                                    });
                                }),
                        )
                    });
                let toggle = mixer.clone();
                menu.separator().item(
                    PopupMenuItem::new(MENU_INSPECTOR)
                        .checked(inspector)
                        .on_click(move |_, _, cx| {
                            let _ = toggle.update(cx, |mixer, cx| mixer.toggle_inspector(cx));
                        }),
                )
            });
        div()
            .size_full()
            .flex()
            .items_center()
            .gap(px(HEADER_GAP))
            .child(menu_button)
            .child(div().flex_1().min_w_0().truncate().children(title))
            .child(inspector_button)
    }
}

/// Calls the mixer directly: a title bar click does not focus the mixer, so a
/// dispatched action would miss its key context.
fn command_item(
    menu: PopupMenu,
    mixer: &WeakEntity<Mixer>,
    (label, command): (&'static str, MixerCommand),
) -> PopupMenu {
    let mixer = mixer.clone();
    menu.item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
        let _ = mixer.update(cx, |this, cx| command(this, window, cx));
    }))
}
