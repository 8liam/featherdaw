use gpui::component::theme::Theme as ComponentTheme;
use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AppContext as _, Context, Entity, Hsla, IntoElement, ParentElement as _, Render,
    StyleRefinement, Styled as _, TestAppContext, Window, WindowAppearance, div,
};
use studio_core::{Rgb, ThemeChoice};

use super::contrast::contrast;
use super::theme::{palette, resolve};
use super::{Theme, ThemeColors, follow_appearance, init, set_theme, theme, theme_status};

const SHOWN: [ThemeChoice; 4] = [
    ThemeChoice::Dark,
    ThemeChoice::Light,
    ThemeChoice::Classic,
    ThemeChoice::Lagoon,
];
/// WCAG AA for body text.
const TEXT_CONTRAST: f32 = 4.5;
/// WCAG AA for lines and shapes.
const GRAPHIC_CONTRAST: f32 = 3.0;
/// The best two inks can do on a mid tone stays a little under AA.
const INK_CONTRAST: f32 = 3.5;

fn colors(choice: ThemeChoice) -> ThemeColors {
    Theme::new(palette(choice)).colors
}

#[test]
fn every_theme_keeps_its_text_readable() {
    for choice in SHOWN {
        let colors = colors(choice);
        let pairs: [(&str, Hsla, Hsla); 9] = [
            ("text on background", colors.text, colors.background),
            ("text on panel", colors.text, colors.panel),
            ("text_muted on panel", colors.text_muted, colors.panel),
            ("text on selected", colors.text, colors.selected),
            ("accent_ink on accent", colors.accent_ink, colors.accent),
            (
                "tool_active_glyph on active",
                colors.tool_active_glyph,
                colors.active,
            ),
            ("lcd", colors.lcd_digit, colors.lcd_face),
            ("pale field", colors.pale_field_ink, colors.pale_field),
            ("key label", colors.black_key, colors.white_key),
        ];
        for (name, ink, face) in pairs {
            let ratio = contrast(ink, face);
            assert!(ratio >= TEXT_CONTRAST, "{choice:?} {name}: {ratio:.2}");
        }
    }
}

#[test]
fn palettes_are_distinct_and_lit_as_named() {
    for (index, choice) in SHOWN.into_iter().enumerate() {
        let colors = colors(choice);
        for other in &SHOWN[index + 1..] {
            assert_ne!(colors.background, self::colors(*other).background);
        }
        assert_eq!(palette(choice).light, choice == ThemeChoice::Light);
        assert_eq!(colors.background.l > colors.text.l, palette(choice).light);
        // Only the two overlays are translucent.
        assert!(colors.selection.a < 1.0 && colors.timeline_selection.a < 1.0);
    }
}

#[test]
fn ink_reads_on_any_project_color() {
    for choice in SHOWN {
        let colors = colors(choice);
        for gray in 0..=0xff_u32 {
            for color in [gray * 0x01_01_01, gray << 8, gray << 16, gray] {
                let face = Theme::project_color(Rgb(color));
                let ratio = contrast(colors.ink_on(face), face);
                assert!(ratio >= INK_CONTRAST, "{choice:?} #{color:06x}: {ratio:.2}");
            }
        }
    }
}

#[test]
fn only_system_follows_the_window_appearance() {
    let light = WindowAppearance::Light;
    let dark = WindowAppearance::VibrantDark;
    assert_eq!(resolve(ThemeChoice::System, light), ThemeChoice::Light);
    assert_eq!(resolve(ThemeChoice::System, dark), ThemeChoice::Dark);
    for choice in SHOWN {
        assert_eq!(resolve(choice, light), choice);
        assert_eq!(resolve(choice, dark), choice);
    }
}

#[gpui::test]
fn switching_updates_the_studio_and_component_themes(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        init(cx);
        assert_eq!(theme_status(cx).choice, ThemeChoice::Dark);
        for choice in SHOWN {
            set_theme(choice, cx);
            let wanted = colors(choice);
            assert_eq!(theme_status(cx).shown, choice);
            assert_eq!(theme(cx).colors.panel, wanted.panel);
            let component = ComponentTheme::global(cx);
            assert_eq!(component.colors.background, wanted.background);
            assert_eq!(component.colors.popover, wanted.panel);
            assert_eq!(component.is_dark(), choice != ThemeChoice::Light);
        }
        follow_appearance(WindowAppearance::Light, cx);
        assert_eq!(theme_status(cx).shown, ThemeChoice::Lagoon);
        set_theme(ThemeChoice::System, cx);
        for (appearance, shown) in [
            (WindowAppearance::Dark, ThemeChoice::Dark),
            (WindowAppearance::Light, ThemeChoice::Light),
        ] {
            follow_appearance(appearance, cx);
            assert_eq!(theme_status(cx).shown, shown);
            assert_eq!(theme_status(cx).choice, ThemeChoice::System);
            assert_eq!(theme(cx).colors.panel, colors(shown).panel);
        }
    });
}

struct Leaf {
    painted: Rc<Cell<(usize, Option<Hsla>)>>,
}

impl Render for Leaf {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (count, _) = self.painted.get();
        self.painted.set((count + 1, Some(theme(cx).colors.panel)));
        div().size_full()
    }
}

/// Shows its leaf through `cached`, as the editors, rack and mixer do.
struct Page {
    leaf: Entity<Leaf>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            self.leaf
                .clone()
                .cached(StyleRefinement::default().size_full()),
        )
    }
}

#[gpui::test]
fn switching_repaints_cached_views_in_every_window(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        init(cx);
    });
    let windows: [Rc<Cell<_>>; 2] = Default::default();
    for painted in &windows {
        let painted = painted.clone();
        cx.add_window(|_, cx| Page {
            leaf: cx.new(|_| Leaf { painted }),
        });
    }
    cx.run_until_parked();
    // Dark to Lagoon keeps the component mode, so nothing else forces a frame.
    for choice in [ThemeChoice::Lagoon, ThemeChoice::Dark, ThemeChoice::Light] {
        let before = windows.each_ref().map(|painted| painted.get().0);
        cx.update(|cx| set_theme(choice, cx));
        cx.run_until_parked();
        for (painted, before) in windows.iter().zip(before) {
            let (count, panel) = painted.get();
            assert!(count > before, "{choice:?}");
            assert_eq!(panel, Some(colors(choice).panel), "{choice:?}");
        }
    }
}

#[test]
fn pictures_draw_in_inks_that_read_on_their_background() {
    for choice in SHOWN {
        let colors = colors(choice);
        let pictures = colors.for_pictures();
        for (name, ink) in [("accent", pictures.accent), ("playhead", pictures.playhead)] {
            let ratio = contrast(ink, pictures.background);
            assert!(ratio >= GRAPHIC_CONTRAST, "{choice:?} {name}: {ratio:.2}");
        }
        if contrast(colors.accent, colors.background) >= GRAPHIC_CONTRAST {
            assert_eq!(pictures.accent, colors.accent, "{choice:?} kept its accent");
        }
    }
}
