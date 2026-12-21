//! Key contexts, keys and value steps.

/// Key context of a control that holds the keyboard focus.
pub(super) const CONTROL: &str = "Control";
/// Key contexts of a control whose value the arrow keys change.
pub(super) const SLIDER: &str = "Control Slider";

/// Key context of a group whose items the arrow keys pick, such as the rack
/// rows. Tab passes over the controls of the items that are not picked.
pub(super) const PASSED_OVER: &str = "PassedOver";

/// Keys of any focused control.
pub(super) const IN_CONTROL: Option<&str> = Some("Control");
/// A menu button opens through its popover's own Enter and Space.
pub(super) const IN_BUTTON: Option<&str> = Some("Control && !Popover");
/// A knob has nothing to press, so Space still plays there.
pub(super) const IN_PRESSED_BY_SPACE: Option<&str> = Some("Control && !Popover && !Slider");
/// Keys of a focused knob, fader or number field.
pub(super) const IN_SLIDER: Option<&str> = Some("Slider");

/// Width of the line around a control focused from the keyboard.
pub(super) const FOCUS_LINE_WIDTH: f32 = 2.0;

/// Share of the range one arrow key moves a value.
pub(super) const VALUE_STEP: f32 = 0.025;
/// How much smaller a Shift+arrow step is.
pub(super) const FINE_DIVISOR: f32 = 10.0;
/// Share of the range Page Up and Page Down move a value.
pub(super) const COARSE_STEP: f32 = 0.1;
/// Steps Page Up and Page Down move a number field.
pub(super) const COARSE_COUNT: i32 = 10;
