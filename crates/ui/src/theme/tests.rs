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

/// Fails with every pair of the default theme under `minimum`.
fn assert_default_contrast(minimum: f32, pairs: &[(&str, Hsla, Hsla)]) {
    let short: Vec<String> = pairs
        .iter()
        .map(|(name, ink, face)| (name, contrast(*ink, *face)))
        .filter(|(_, ratio)| *ratio < minimum)
        .map(|(name, ratio)| format!("{name}: {ratio:.2}"))
        .collect();
    assert!(short.is_empty(), "under {minimum}: {short:?}");
}

#[test]
fn default_theme_text_reads_on_every_surface() {
    let c = colors(ThemeChoice::default());
    assert_default_contrast(
        TEXT_CONTRAST,
        &[
            ("text on panel header", c.text, c.panel_header),
            ("text on title bar", c.text, c.title_bar),
            ("text on tool face", c.text, c.tool_face),
            ("text on hover", c.text, c.hover),
            ("text on active", c.text, c.active),
            ("text on ruler", c.text, c.ruler),
            ("muted text on background", c.text_muted, c.background),
            ("muted text on panel header", c.text_muted, c.panel_header),
            ("muted text on title bar", c.text_muted, c.title_bar),
            ("muted text on tool face", c.text_muted, c.tool_face),
            ("muted text on hover", c.text_muted, c.hover),
            ("muted text on selected", c.text_muted, c.selected),
            ("muted text on ruler", c.text_muted, c.ruler),
            ("accent text on panel", c.accent, c.panel),
            ("accent text on selected", c.accent, c.selected),
            ("error text on panel", c.record, c.panel),
            ("success text on panel", c.success, c.panel),
            ("accent ink on hovered accent", c.accent_ink, c.accent_hover),
            (
                "accent ink on pressed accent",
                c.accent_ink,
                c.accent_active,
            ),
            ("active glyph on hover", c.tool_active_glyph, c.hover),
            ("name on audio clip", c.ink_on(c.clip_audio), c.clip_audio),
            (
                "name on pattern clip",
                c.ink_on(c.clip_pattern),
                c.clip_pattern,
            ),
        ],
    );
}

#[test]
fn default_theme_meters_and_lights_stand_out() {
    let c = colors(ThemeChoice::default());
    assert_default_contrast(
        GRAPHIC_CONTRAST,
        &[
            ("low meter on its groove", c.meter_low, c.led_off),
            ("mid meter on its groove", c.meter_mid, c.led_off),
            ("high meter on its groove", c.meter_high, c.led_off),
            ("low meter on background", c.meter_low, c.background),
            ("high meter on background", c.meter_high, c.background),
            ("clip light on the unlit one", c.meter_high, c.border),
            ("lit LED on the unlit one", c.led_on, c.led_off),
            ("lit LED on panel", c.led_on, c.panel),
            ("lit step on an unlit one", c.step_on, c.step_off),
            (
                "lit alt step on an unlit one",
                c.step_on_alt,
                c.step_off_alt,
            ),
            ("record on tool face", c.record, c.tool_face),
            ("fader cap on panel", c.fader_cap, c.panel),
            ("selected fader cap on panel", c.fader_cap_selected, c.panel),
            ("playhead on background", c.playhead, c.background),
            ("note on grid", c.note, c.grid_row),
            ("selected note on grid", c.note_selected, c.grid_row),
        ],
    );
}

#[test]
fn every_theme_shows_the_focus_line() {
    for choice in SHOWN {
        let c = colors(choice);
        for (name, surface) in [
            ("background", c.background),
            ("panel", c.panel),
            ("panel header", c.panel_header),
            ("title bar", c.title_bar),
            ("tool face", c.tool_face),
        ] {
            let ratio = contrast(c.focus, surface);
            assert!(ratio >= GRAPHIC_CONTRAST, "{choice:?} {name}: {ratio:.2}");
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

#[test]
fn an_accented_editor_reads_in_every_theme() {
    for choice in SHOWN {
        let plain = colors(choice);
        let colors = plain.with_accent(plain.aqua);
        assert_eq!(colors.accent, plain.aqua.accent, "{choice:?}");
        assert_eq!(colors.meter_high, plain.meter_high, "{choice:?}");
        let pairs = [
            ("text on background", colors.text, colors.background),
            ("text on panel", colors.text, colors.panel),
            ("text on step_off", colors.text, colors.step_off),
            ("text_muted on panel", colors.text_muted, colors.panel),
            ("accent_ink on accent", colors.accent_ink, colors.accent),
        ];
        for (name, ink, face) in pairs {
            let ratio = contrast(ink, face);
            assert!(ratio >= TEXT_CONTRAST, "{choice:?} {name}: {ratio:.2}");
        }
        for face in [colors.background, colors.panel, colors.panel_header] {
            let ratio = contrast(colors.accent, face);
            assert!(ratio >= GRAPHIC_CONTRAST, "{choice:?} accent: {ratio:.2}");
        }
    }
}
