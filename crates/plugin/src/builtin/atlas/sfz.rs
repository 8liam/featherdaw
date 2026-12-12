//! SFZ text parser for the core opcodes. Headers `<control>`, `<global>`,
//! `<master>`, `<group>` and `<region>` nest in that order, and a region
//! inherits every opcode set above it. `#define` is expanded; `#include` and
//! unknown opcodes are ignored. Regions with a `trigger` other than `attack`
//! are skipped, since only attack triggers play.

use std::path::{Path, PathBuf};

use super::config::{CENTS, MAX_KEY};
use super::patch::{LoopMode, Region};

/// One region with the file its sample comes from.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SfzRegion {
    pub path: PathBuf,
    pub region: Region,
}

type Opcodes = Vec<(String, String)>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Header {
    Control,
    Global,
    Master,
    Group,
    Region,
    Other,
}

impl Header {
    fn parse(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "control" => Self::Control,
            "global" => Self::Global,
            "master" => Self::Master,
            "group" => Self::Group,
            "region" => Self::Region,
            _ => Self::Other,
        }
    }
}

#[derive(Default)]
struct Levels {
    control: Opcodes,
    global: Opcodes,
    master: Opcodes,
    group: Opcodes,
    region: Opcodes,
}

impl Levels {
    fn level(&mut self, header: Header) -> Option<&mut Opcodes> {
        match header {
            Header::Control => Some(&mut self.control),
            Header::Global => Some(&mut self.global),
            Header::Master => Some(&mut self.master),
            Header::Group => Some(&mut self.group),
            Header::Region => Some(&mut self.region),
            Header::Other => None,
        }
    }

    /// Opens a header: it clears its own level and every level below it.
    fn open(&mut self, header: Header) {
        let clear: &mut [&mut Opcodes] = match header {
            Header::Control => &mut [&mut self.control],
            Header::Global => &mut [&mut self.global, &mut self.master, &mut self.group],
            Header::Master => &mut [&mut self.master, &mut self.group],
            Header::Group => &mut [&mut self.group],
            Header::Region => &mut [&mut self.region],
            Header::Other => &mut [],
        };
        for level in clear {
            level.clear();
        }
    }
}

/// Parses SFZ `text`; sample paths resolve against `base`, the folder of the
/// SFZ file.
pub(super) fn parse(text: &str, base: &Path) -> Result<Vec<SfzRegion>, String> {
    let text = expand_defines(&strip_comments(text));
    let mut levels = Levels::default();
    let mut current = Header::Other;
    let mut regions = Vec::new();
    let tokens = Tokens { text: &text, at: 0 };
    for token in tokens {
        match token {
            Token::Header(name) => {
                if current == Header::Region {
                    regions.extend(build(&levels, base));
                }
                current = Header::parse(name);
                levels.open(current);
            }
            Token::Opcode(key, value) => {
                if let Some(level) = levels.level(current) {
                    level.push((key.to_ascii_lowercase(), value.to_owned()));
                }
            }
        }
    }
    if current == Header::Region {
        regions.extend(build(&levels, base));
    }
    if regions.is_empty() {
        return Err("the SFZ file has no playable regions".to_owned());
    }
    Ok(regions)
}

fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("//") {
            rest = after.find('\n').map_or("", |end| &after[end..]);
        } else if let Some(after) = rest.strip_prefix("/*") {
            rest = after.find("*/").map_or("", |end| &after[end + 2..]);
            out.push(' ');
        } else {
            let mut chars = rest.chars();
            if let Some(c) = chars.next() {
                out.push(c);
            }
            rest = chars.as_str();
        }
    }
    out
}

/// Applies `#define $NAME value` lines and drops every `#` directive line.
fn expand_defines(text: &str) -> String {
    let mut defines: Vec<(String, String)> = Vec::new();
    let mut body = String::with_capacity(text.len());
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("#define") {
            let mut parts = rest.split_whitespace();
            if let (Some(name), Some(value)) = (parts.next(), parts.next()) {
                defines.push((name.to_owned(), value.to_owned()));
            }
        } else if !trimmed.starts_with('#') {
            body.push_str(line);
            body.push('\n');
        }
    }
    // Longest names first, so `$AB` is not replaced as `$A` followed by `B`.
    defines.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    for (name, value) in defines {
        body = body.replace(&name, &value);
    }
    body
}

enum Token<'a> {
    Header(&'a str),
    Opcode(&'a str, &'a str),
}

struct Tokens<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        loop {
            let rest = &self.text[self.at..];
            let trimmed = rest.trim_start();
            self.at += rest.len() - trimmed.len();
            if trimmed.is_empty() {
                return None;
            }
            if let Some(after) = trimmed.strip_prefix('<') {
                let end = after.find('>').unwrap_or(after.len());
                self.at += 1 + end + usize::from(end < after.len());
                return Some(Token::Header(&after[..end]));
            }
            let Some(equals) = trimmed.find('=') else {
                self.at = self.text.len();
                return None;
            };
            let key = &trimmed[..equals];
            if key.is_empty() || !key.chars().all(is_name_char) {
                // Stray text: skip one word.
                let skip = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
                self.at += skip.max(1);
                continue;
            }
            let value_start = equals + 1;
            let value_len = value_end(&trimmed[value_start..]);
            self.at += value_start + value_len;
            let value = trimmed[value_start..value_start + value_len].trim();
            return Some(Token::Opcode(key, value));
        }
    }
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// A value runs to the end of the line, a header, or the next `name=`, so
/// sample paths may hold spaces.
fn value_end(text: &str) -> usize {
    let mut index = 0;
    for (at, c) in text.char_indices() {
        index = at;
        if c == '\n' || c == '\r' || c == '<' {
            return at;
        }
        if c.is_whitespace() && next_is_opcode(&text[at..]) {
            return at;
        }
        index += c.len_utf8();
    }
    index
}

fn next_is_opcode(text: &str) -> bool {
    let word = text.trim_start();
    let name_len = word.find(|c: char| !is_name_char(c)).unwrap_or(word.len());
    name_len > 0 && word[name_len..].starts_with('=')
}

/// A MIDI key from a number or a note name such as `c4` (60) or `f#-1`.
pub(super) fn parse_key(value: &str) -> Option<u8> {
    let value = value.trim();
    if let Ok(number) = value.parse::<i32>() {
        return Some(number.clamp(0, i32::from(MAX_KEY)) as u8);
    }
    let lower = value.to_ascii_lowercase();
    let mut chars = lower.chars();
    let base = match chars.next()? {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (shift, octave) = if let Some(octave) = rest.strip_prefix('#') {
        (1, octave)
    } else if let Some(octave) = rest.strip_prefix('b').filter(|o| !o.is_empty()) {
        (-1, octave)
    } else {
        (0, rest)
    };
    let octave: i32 = octave.parse().ok()?;
    let key = (octave + 1) * 12 + base + shift;
    Some(key.clamp(0, i32::from(MAX_KEY)) as u8)
}

fn number(value: &str) -> Option<f64> {
    value.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

fn frames(value: &str) -> Option<usize> {
    number(value).map(|v| v.max(0.0) as usize)
}

/// The region the current levels describe, or `None` when it cannot play.
fn build(levels: &Levels, base: &Path) -> Option<SfzRegion> {
    let mut region = Region::default();
    let mut sample = None;
    let mut default_path = String::new();
    let mut loop_mode = None;
    let mut loop_set = false;
    for (key, value) in &levels.control {
        if key == "default_path" {
            default_path = value.replace('\\', "/");
        }
    }
    let inherited = [
        &levels.global,
        &levels.master,
        &levels.group,
        &levels.region,
    ];
    for (key, value) in inherited.into_iter().flatten() {
        let value = value.as_str();
        match key.as_str() {
            "sample" => sample = Some(value.replace('\\', "/")),
            "lokey" => region.lokey = parse_key(value)?,
            "hikey" => region.hikey = parse_key(value)?,
            "key" => {
                let key = parse_key(value)?;
                region.lokey = key;
                region.hikey = key;
                region.keycenter = key;
            }
            "pitch_keycenter" => region.keycenter = parse_key(value)?,
            "lovel" => region.lovel = parse_key(value)?,
            "hivel" => region.hivel = parse_key(value)?,
            "loop_mode" | "loopmode" => {
                loop_mode = Some(match value {
                    "one_shot" => LoopMode::OneShot,
                    "loop_continuous" => LoopMode::Continuous,
                    "loop_sustain" => LoopMode::Sustain,
                    _ => LoopMode::NoLoop,
                });
            }
            "loop_start" | "loopstart" => {
                region.loop_start = frames(value)?;
                loop_set = true;
            }
            // Inclusive in SFZ; stored one past the end.
            "loop_end" | "loopend" => {
                region.loop_end = frames(value)?.saturating_add(1);
                loop_set = true;
            }
            "offset" => region.offset = frames(value)?,
            "end" => region.end = frames(value)?.saturating_add(1),
            "tune" => region.tune += number(value)?,
            "transpose" => region.tune += number(value)? * CENTS,
            "pitch_keytrack" => region.keytrack = number(value)?,
            "volume" => region.gain = 10f64.powf(number(value)? / 20.0),
            "pan" => region.pan = (number(value)? / 100.0).clamp(-1.0, 1.0),
            "ampeg_delay" => region.env.delay = number(value)?.max(0.0),
            "ampeg_attack" => region.env.attack = number(value)?.max(0.0),
            "ampeg_hold" => region.env.hold = number(value)?.max(0.0),
            "ampeg_decay" => region.env.decay = number(value)?.max(0.0),
            "ampeg_sustain" => region.env.sustain = (number(value)? / 100.0).clamp(0.0, 1.0),
            "ampeg_release" => region.env.release = number(value)?.max(0.0),
            "seq_length" => region.seq_length = number(value)?.max(1.0) as u32,
            "seq_position" => region.seq_position = number(value)?.max(1.0) as u32,
            "group" => region.group = number(value)?.max(0.0) as u32,
            "off_by" => region.off_by = number(value)?.max(0.0) as u32,
            "trigger" if value != "attack" => return None,
            _ => {}
        }
    }
    region.loop_mode = loop_mode.unwrap_or(if loop_set {
        LoopMode::Continuous
    } else {
        LoopMode::NoLoop
    });
    if matches!(region.loop_mode, LoopMode::Continuous | LoopMode::Sustain) && region.loop_end == 0
    {
        region.loop_end = usize::MAX;
    }
    let sample = sample.filter(|name| !name.is_empty())?;
    Some(SfzRegion {
        path: base.join(default_path).join(sample),
        region,
    })
}
