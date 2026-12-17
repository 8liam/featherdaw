//! Sample class from words in the file name and its folders.

mod config;
#[cfg(test)]
mod tests;

use std::path::Path;

use self::config::{
    CLASS_PRIORITY, CLASS_WORDS, MAX_PARENT_FOLDERS, MIN_AFFIX_WORD_LEN, PLURAL_SUFFIXES,
};
use crate::types::SampleClass;

/// The class named by `path`, or `None` when no name word matches.
///
/// The file stem is read first, then up to `MAX_PARENT_FOLDERS` parent
/// folders, innermost first; the first name with a class word decides.
/// Names are split into lower-case words at anything that is not a letter or
/// digit and between letters and digits ("808s" is "808" and "s"). A word
/// matches a known word directly, after stripping a plural ending, or by
/// ending or starting with a known word of 4 or more letters ("cclaps" is a
/// clap). Two adjacent words are also tried joined ("open hat"). When a name
/// holds words of several classes, `CLASS_PRIORITY` picks one.
pub fn class_from_path(path: &Path) -> Option<SampleClass> {
    let stem = path.file_stem().and_then(|stem| stem.to_str());
    let parents = path
        .ancestors()
        .skip(1)
        .take(MAX_PARENT_FOLDERS)
        .filter_map(|folder| folder.file_name().and_then(|name| name.to_str()));
    stem.into_iter().chain(parents).find_map(class_from_name)
}

/// The class named by one file or folder name.
pub fn class_from_name(name: &str) -> Option<SampleClass> {
    let words = tokenize(name);
    let joined = words.windows(2).map(|pair| pair.concat());
    let found: Vec<SampleClass> = words
        .iter()
        .cloned()
        .chain(joined)
        .filter_map(|word| lookup(&word))
        .collect();
    CLASS_PRIORITY
        .iter()
        .copied()
        .find(|class| found.contains(class))
}

fn tokenize(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut last_digit = None;
    for character in name.chars() {
        if !character.is_alphanumeric() {
            push_word(&mut words, &mut current);
            last_digit = None;
            continue;
        }
        let digit = character.is_ascii_digit();
        if last_digit.is_some_and(|last| last != digit) {
            push_word(&mut words, &mut current);
        }
        current.extend(character.to_lowercase());
        last_digit = Some(digit);
    }
    push_word(&mut words, &mut current);
    words
}

fn push_word(words: &mut Vec<String>, current: &mut String) {
    if !current.is_empty() {
        words.push(std::mem::take(current));
    }
}

fn lookup(word: &str) -> Option<SampleClass> {
    exact(word)
        .or_else(|| singular(word).find_map(exact))
        .or_else(|| affix(word))
        .or_else(|| singular(word).find_map(affix))
}

fn exact(word: &str) -> Option<SampleClass> {
    CLASS_WORDS
        .iter()
        .find(|(known, _)| *known == word)
        .map(|(_, class)| *class)
}

fn singular(word: &str) -> impl Iterator<Item = &str> {
    PLURAL_SUFFIXES
        .iter()
        .filter_map(move |suffix| word.strip_suffix(suffix))
        .filter(|stem| !stem.is_empty())
}

fn affix(word: &str) -> Option<SampleClass> {
    CLASS_WORDS
        .iter()
        .filter(|(known, _)| known.len() >= MIN_AFFIX_WORD_LEN && known.len() < word.len())
        .filter(|(known, _)| word.ends_with(known) || word.starts_with(known))
        .max_by_key(|(known, _)| known.len())
        .map(|(_, class)| *class)
}
