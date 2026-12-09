//! A controller for processors whose state is only their parameters.

use crate::param::ParamDescriptor;

use super::types::Controller;

/// Serves a fixed parameter list and saves no blob. Built-ins use it.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamController {
    params: Vec<ParamDescriptor>,
}

impl ParamController {
    /// Wraps a parameter list.
    pub fn new(params: Vec<ParamDescriptor>) -> Self {
        Self { params }
    }
}

impl Controller for ParamController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }
}
