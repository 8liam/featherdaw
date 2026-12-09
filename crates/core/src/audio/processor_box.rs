//! Trait impls of `ProcessorBox`, which a derive cannot provide.

use std::fmt;

use super::types::ProcessorBox;

impl fmt::Debug for ProcessorBox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ProcessorBox")
            .field(&std::ptr::addr_of!(*self.0).cast::<()>())
            .finish()
    }
}

impl PartialEq for ProcessorBox {
    /// The same instance, not equal settings.
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(&*self.0, &*other.0)
    }
}
