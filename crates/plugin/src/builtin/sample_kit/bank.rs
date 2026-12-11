//! Global parameters followed by one block of fields per pad or slice.

use std::borrow::Cow;

use super::super::instrument::{Param, descriptors};
use crate::{ParamDescriptor, ParamId};

/// A field of each group, indexed from 0 inside the group.
pub(in crate::builtin) type Field = usize;

/// Keeps every field's own default.
pub(in crate::builtin) fn same_default(_: usize, _: Field, default: f64) -> f64 {
    default
}

/// Ids run globals first, then `count` groups of `fields`, group 0 first.
pub(in crate::builtin) struct Bank {
    pub globals: &'static [Param],
    pub fields: &'static [Param],
    pub count: usize,
    /// Group name in parameter names, as in "Pad 3 Tune".
    pub group: &'static str,
    /// Default of `field` in group `index`, given the field's own default.
    pub default_for: fn(usize, Field, f64) -> f64,
}

impl Bank {
    /// Id of `field` in group `index`.
    pub(in crate::builtin) fn id(&self, index: usize, field: Field) -> usize {
        self.globals.len() + index * self.fields.len() + field
    }

    /// Every descriptor, named "<group> <n> <field>" for group fields.
    pub(in crate::builtin) fn descriptors(&self) -> Vec<ParamDescriptor> {
        let mut all = descriptors(self.globals);
        let template = descriptors(self.fields);
        for index in 0..self.count {
            for (field, base) in template.iter().enumerate() {
                let mut descriptor = base.clone();
                descriptor.id = ParamId(self.id(index, field) as u32);
                descriptor.name = Cow::Owned(format!("{} {} {}", self.group, index + 1, base.name));
                descriptor.default = (self.default_for)(index, field, base.default);
                all.push(descriptor);
            }
        }
        all
    }
}
