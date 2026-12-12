//! Template types.

/// A template that ships with the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltinTemplate {
    /// No channels and no effects.
    Empty,
    /// The default channels with a limiter on the master.
    Basic,
    /// 140 BPM drums and bass.
    Trap,
    /// 124 BPM four-on-the-floor drums and bass.
    House,
    /// 90 BPM swung drums and bass.
    HipHop,
}
