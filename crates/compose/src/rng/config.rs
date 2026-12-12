//! SplitMix64 constants.

pub(super) const INCREMENT: u64 = 0x9E37_79B9_7F4A_7C15;
pub(super) const MIX_A: u64 = 0xBF58_476D_1CE4_E5B9;
pub(super) const MIX_B: u64 = 0x94D0_49BB_1331_11EB;
pub(super) const SHIFT_A: u32 = 30;
pub(super) const SHIFT_B: u32 = 27;
pub(super) const SHIFT_C: u32 = 31;
/// Bits of an `f32` mantissa.
pub(super) const FLOAT_BITS: u32 = 24;
