//! What a check found, worst first.

use serde::Serialize;

/// How much a finding matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Severity {
    /// Most listeners would hear it as a fault.
    Fix,
    /// Right for some styles; look or listen before changing it.
    Check,
}

/// One thing that stands out, with a way to change it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(super) struct Finding {
    pub severity: Severity,
    /// Where: "master", a track, a lane or a section.
    pub place: String,
    /// What was measured.
    pub found: String,
    /// What to try, naming the tool.
    #[serde(rename = "try")]
    pub remedy: String,
}

/// Findings in the order they were made, sorted when read. The same fault in
/// several places is one finding that names them all.
#[derive(Debug, Default)]
pub(super) struct Findings(Vec<Finding>);

impl Findings {
    pub fn fix(&mut self, place: impl Into<String>, found: String, remedy: impl Into<String>) {
        self.push(Severity::Fix, place.into(), found, remedy.into());
    }

    pub fn check(&mut self, place: impl Into<String>, found: String, remedy: impl Into<String>) {
        self.push(Severity::Check, place.into(), found, remedy.into());
    }

    fn push(&mut self, severity: Severity, place: String, found: String, remedy: String) {
        let same = |known: &&mut Finding| {
            known.severity == severity && known.found == found && known.remedy == remedy
        };
        if let Some(known) = self.0.iter_mut().find(same) {
            if !known.place.split(", ").any(|named| named == place) {
                known.place = format!("{}, {place}", known.place);
            }
            return;
        }
        self.0.push(Finding {
            severity,
            place,
            found,
            remedy,
        });
    }

    /// Faults first, each group in the order it was found.
    pub fn sorted(mut self) -> Vec<Finding> {
        self.0.sort_by_key(|finding| finding.severity);
        self.0
    }
}
