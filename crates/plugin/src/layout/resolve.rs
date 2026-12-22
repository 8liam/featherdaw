//! Name to id resolution.

use std::borrow::Cow;
use std::collections::HashSet;

use super::config::{AUTO_ROW, LABEL_UNITS, OTHER_TITLE, PROPER_NAMES};
use super::spec::{ItemSpec, LayoutSpec, Name, SectionSpec};
use super::types::{Control, CurveHandle, Display, Item, ParamLayout, Section, Tab, Widget};
use crate::param::{ParamDescriptor, ParamId, ParamKind};

/// Something wrong with a layout. The editor still shows every parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutIssue {
    /// A name no parameter has.
    Unknown(String),
    /// A parameter placed more than once; later places are dropped.
    Duplicate(String),
    /// A parameter the layout leaves out; it goes to an "Other" section.
    Unplaced(String),
    /// A choice or toggle widget on a parameter of another kind.
    WrongWidget(String),
}

/// The widget a parameter's kind suggests.
pub fn default_widget(param: &ParamDescriptor) -> Widget {
    match param.kind {
        ParamKind::Toggle => Widget::Toggle,
        ParamKind::Choice { .. } => Widget::Choice,
        ParamKind::Stepped { .. } => Widget::Lcd,
        ParamKind::Continuous { .. } => Widget::Knob,
    }
}

/// Whether `widget` can show `param`.
fn fits(widget: Widget, param: &ParamDescriptor) -> bool {
    match widget {
        Widget::Choice => matches!(param.kind, ParamKind::Choice { .. }),
        Widget::Toggle => matches!(param.kind, ParamKind::Toggle),
        Widget::Knob | Widget::Slider | Widget::Lcd => true,
    }
}

struct Resolver<'a> {
    params: &'a [ParamDescriptor],
    placed: HashSet<ParamId>,
    keep_names: bool,
    issues: Vec<LayoutIssue>,
}

impl<'a> Resolver<'a> {
    fn find(&mut self, name: &str) -> Option<&'a ParamDescriptor> {
        let Some(param) = self.params.iter().find(|param| param.name == name) else {
            self.issues.push(LayoutIssue::Unknown(name.to_owned()));
            return None;
        };
        if !self.placed.insert(param.id) {
            self.issues.push(LayoutIssue::Duplicate(name.to_owned()));
            return None;
        }
        Some(param)
    }

    /// Finds a parameter for a picture; pictures may reuse placed ones.
    fn lookup(&mut self, name: &str) -> Option<ParamId> {
        let found = self.params.iter().find(|param| param.name == name);
        if found.is_none() {
            self.issues.push(LayoutIssue::Unknown(name.to_owned()));
        }
        found.map(|param| param.id)
    }

    fn item(&mut self, item: &ItemSpec, prefix: Option<&str>) -> Option<Item> {
        match item {
            ItemSpec::Param {
                name,
                widget,
                label,
                unit,
            } => {
                let param = self.find(name)?;
                let widget = match widget {
                    Some(widget) if fits(*widget, param) => *widget,
                    Some(_) => {
                        self.issues.push(LayoutIssue::WrongWidget(name.to_string()));
                        default_widget(param)
                    }
                    None => default_widget(param),
                };
                let label = label.clone().unwrap_or_else(|| {
                    let short = short_name(&param.name, prefix);
                    if self.keep_names {
                        short
                    } else {
                        Cow::Owned(sentence_case(&short))
                    }
                });
                Some(Item::Control(control(param, label, widget, unit)))
            }
            ItemSpec::Envelope(names) => {
                let [attack, decay, sustain, release] =
                    names.clone().map(|name| self.lookup(&name));
                Some(Item::Display(Display::Envelope {
                    attack: attack?,
                    decay: decay?,
                    sustain: sustain?,
                    release: release?,
                }))
            }
            ItemSpec::Curve(draw) => Some(Item::Display(Display::Curve(*draw))),
            ItemSpec::Points(draw, names) => {
                let handles = names
                    .iter()
                    .map(|[x, y]| {
                        let (x, y) = (self.lookup(x), self.lookup(y));
                        Some(CurveHandle { x: x?, y: y? })
                    })
                    .collect::<Option<Vec<_>>>()?;
                Some(Item::Display(Display::Points {
                    draw: *draw,
                    handles,
                }))
            }
            ItemSpec::Analyzer(draw) => Some(Item::Display(Display::Analyzer(*draw))),
            ItemSpec::Crossovers(draw, splits) => Some(Item::Display(Display::Crossovers {
                draw: *draw,
                splits: *splits,
            })),
            ItemSpec::Wave(draw) => Some(Item::Display(Display::Wave(*draw))),
            ItemSpec::Steps(draw) => Some(Item::Display(Display::Steps(*draw))),
            ItemSpec::Keys(draw) => Some(Item::Display(Display::Keys(*draw))),
            ItemSpec::Sample(draw) => Some(Item::Display(Display::Sample(*draw))),
            ItemSpec::Frames(draw, oscillator) => Some(Item::Display(Display::Frames {
                draw: *draw,
                oscillator: *oscillator,
            })),
            ItemSpec::Graph(draw, style) => Some(Item::Display(Display::Graph {
                draw: *draw,
                style: *style,
            })),
            ItemSpec::Meters(set) => Some(Item::Display(Display::Meters(*set))),
            ItemSpec::GainMeters(count) => Some(Item::Display(Display::GainMeters(*count))),
            ItemSpec::Editable(curve) => Some(Item::Display(Display::Editable(*curve))),
        }
    }

    fn section(&mut self, spec: &SectionSpec) -> Section {
        let prefix = spec.prefix.as_deref();
        let enable = spec
            .enable
            .as_deref()
            .and_then(|name| self.find(name))
            .map(|param| param.id);
        let rows = spec
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .filter_map(|item| self.item(item, prefix))
                    .collect::<Vec<_>>()
            })
            .filter(|row| !row.is_empty())
            .collect();
        Section {
            title: spec.title.clone(),
            enable,
            rows,
        }
    }
}

/// `param` shown as `label` on `widget`.
fn control(param: &ParamDescriptor, label: Name, widget: Widget, unit: &'static str) -> Control {
    let choice_chars = match (&param.kind, widget) {
        (ParamKind::Choice { labels }, Widget::Choice) => labels
            .iter()
            .map(|label| label.chars().count())
            .max()
            .unwrap_or(0),
        _ => 0,
    };
    Control {
        param: param.id,
        label,
        widget,
        unit,
        choice_chars,
    }
}

/// `label` in sentence case: "Grain Size" becomes "Grain size" and a name
/// cut from its section's prefix, such as "rate", gets its capital back.
/// Abbreviations ("LFO"), single letters, proper names and words with a
/// number after them ("Op 2") stay as they are.
fn sentence_case(label: &str) -> String {
    let words: Vec<&str> = label.split(' ').collect();
    let is_number =
        |word: &str| !word.is_empty() && word.chars().all(|c| c.is_ascii_digit() || c == '-');
    let first = words.iter().position(|word| !is_number(word)).unwrap_or(0);
    let numbered = |index: usize| words.get(index + 1).is_some_and(|word| is_number(word));
    words
        .iter()
        .enumerate()
        .map(|(index, word)| {
            if index < first || (index > first && numbered(index)) || PROPER_NAMES.contains(word) {
                return (*word).to_owned();
            }
            word.split('-')
                .enumerate()
                .map(|(part, text)| sentence_word(text, index == first && part == 0))
                .collect::<Vec<_>>()
                .join("-")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// One word of a sentence, `leading` when it opens it.
fn sentence_word(word: &str, leading: bool) -> String {
    let mut chars = word.chars();
    let Some(head) = chars.next() else {
        return String::new();
    };
    let tail = chars.as_str();
    let plain = !tail.is_empty() && tail.chars().all(char::is_lowercase);
    match (plain, leading) {
        (true, true) => head.to_uppercase().chain(tail.chars()).collect(),
        (true, false) => head.to_lowercase().chain(tail.chars()).collect(),
        (false, _) => word.to_owned(),
    }
}

/// A parameter name without the section prefix, its unit shortened.
fn short_name(name: &Name, prefix: Option<&str>) -> Name {
    let label = match prefix.and_then(|prefix| name.strip_prefix(prefix)) {
        Some(rest) if !rest.trim().is_empty() => Cow::Owned(rest.trim_start().to_owned()),
        _ => name.clone(),
    };
    LABEL_UNITS
        .iter()
        .find_map(|(unit, mark)| {
            label
                .strip_suffix(unit)
                .map(|stem| Cow::Owned(format!("{stem}{mark}")))
        })
        .unwrap_or(label)
}

/// Resolves `spec` against `params`. Parameters the spec leaves out are
/// appended to an "Other" section of the last tab, so none is ever hidden.
pub fn resolve(spec: &LayoutSpec, params: &[ParamDescriptor]) -> (ParamLayout, Vec<LayoutIssue>) {
    let mut resolver = Resolver {
        params,
        placed: HashSet::new(),
        keep_names: spec.keep_names,
        issues: Vec::new(),
    };
    let mut tabs: Vec<Tab> = spec
        .tabs
        .iter()
        .map(|tab| Tab {
            title: tab.title.clone(),
            sections: tab
                .sections
                .iter()
                .map(|section| resolver.section(section))
                .filter(|section| section.enable.is_some() || !section.rows.is_empty())
                .collect(),
        })
        .collect();
    let leftover: Vec<&ParamDescriptor> = params
        .iter()
        .filter(|param| !resolver.placed.contains(&param.id))
        .collect();
    if !leftover.is_empty() {
        resolver.issues.extend(
            leftover
                .iter()
                .map(|param| LayoutIssue::Unplaced(param.name.to_string())),
        );
        let rows = leftover
            .chunks(AUTO_ROW)
            .map(|chunk| {
                chunk
                    .iter()
                    .map(|param| {
                        let widget = default_widget(param);
                        Item::Control(control(param, param.name.clone(), widget, ""))
                    })
                    .collect()
            })
            .collect();
        let other = Section {
            title: Cow::Borrowed(OTHER_TITLE),
            enable: None,
            rows,
        };
        match tabs.last_mut() {
            Some(tab) => tab.sections.push(other),
            None => tabs.push(Tab {
                title: Cow::Borrowed(OTHER_TITLE),
                sections: vec![other],
            }),
        }
    }
    (
        ParamLayout {
            width: spec.width,
            accent: spec.accent,
            tabs,
        },
        resolver.issues,
    )
}
