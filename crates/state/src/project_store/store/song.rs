//! Song-wide settings. Each call is one undo step.

use gpui::Context;
use studio_core::{Edit, TempoMap, TimeSignature};

use super::ProjectStore;
use crate::error::StateError;

impl ProjectStore {
    /// Song seconds for each tick, following tempo automation. Compiles the
    /// automation each call, so cache it per `ProjectEvent::Changed`.
    pub fn tempo_map(&self) -> TempoMap {
        studio_project::tempo_map(&self.project)
    }

    /// Changes the time signature. Fails with `EditError::InvalidTimeSignature`
    /// unless `signature.is_valid()`.
    pub fn set_time_signature(
        &mut self,
        signature: TimeSignature,
        cx: &mut Context<Self>,
    ) -> Result<(), StateError> {
        if signature == self.project.time_signature {
            return Ok(());
        }
        self.apply(Edit::SetTimeSignature { signature }, cx)
    }
}

#[cfg(test)]
mod tests {
    use gpui::AppContext as _;
    use studio_core::TimeSignature;

    use crate::project_store::ProjectStore;

    #[gpui::test]
    fn time_signature_changes_are_validated_and_undone(cx: &mut gpui::TestAppContext) {
        let store = cx.new(ProjectStore::new);
        let six_eight = TimeSignature {
            numerator: 6,
            denominator: 8,
        };
        store.update(cx, |store, cx| {
            store.set_time_signature(six_eight, cx).unwrap();
            assert_eq!(store.project().time_signature, six_eight);
            let bad = TimeSignature {
                numerator: 6,
                denominator: 7,
            };
            assert!(store.set_time_signature(bad, cx).is_err());
            store.undo(cx);
            assert_eq!(store.project().time_signature, TimeSignature::default());
        });
    }
}
