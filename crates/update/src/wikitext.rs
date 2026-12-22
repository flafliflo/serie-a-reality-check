//! Small reader for balanced MediaWiki templates, links and their arguments.
use regex::{Captures, Regex};
use std::sync::LazyLock;

/// Comments and footnotes.
static NOISE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<!--.*?-->|<ref\b[^>]*?/\s*>|<ref\b[^>]*>.*?</ref\s*>").expect("valid pattern"));

pub fn without_notes(text: &str) -> String {
    NOISE.replace_all(text, |_: &Captures| "").into_owned()
}

fn closes(open: &[u8]) -> Option<&'static [u8]> {
    match open {
        b"{{" => Some(b"}}"),
        b"[[" => Some(b"]]"),
        _ => None,
    }
}

/// Cuts at every separator that is not inside a template or link.
pub fn split<'a>(text: &'a str, separator: &str) -> Vec<&'a str> {
    let bytes = text.as_bytes();
    let (mut open, mut parts, mut start, mut i) = (vec![], vec![], 0, 0);
    while i < bytes.len() {
        let pair = bytes.get(i..i + 2).unwrap_or_default();
        if let Some(end) = closes(pair) {
            open.push(end);
            i += 2;
        } else if pair == b"}}" || pair == b"]]" {
            if open.last() == Some(&pair) {
                open.pop();
            }
            i += 2;
        } else if bytes[i..].starts_with(separator.as_bytes()) {
            if open.is_empty() {
                parts.push(text[start..i].trim());
                start = i + separator.len();
            }
            i += separator.len();
        } else {
            i += 1;
        }
    }
    parts.push(text[start..].trim());
    parts
}

/// Contents of every closed `{{…}}` or `[[…]]`, inner ones first.
pub fn blocks<'a>(text: &'a str, opening: &str) -> Vec<&'a str> {
    let bytes = text.as_bytes();
    let (mut open, mut found, mut i) = (vec![], vec![], 0);
    while i + 1 < bytes.len() {
        let pair = &bytes[i..i + 2];
        if closes(pair).is_some() {
            open.push((pair, i + 2));
            i += 2;
        } else if pair == b"}}" || pair == b"]]" {
            if let Some((kind, start)) = open.pop_if(|(kind, _)| closes(kind) == Some(pair)) {
                if kind == opening.as_bytes() {
                    found.push(&text[start..i]);
                }
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    found
}

pub struct Template<'a> {
    pub args: Vec<&'a str>,
    /// Named arguments with lower-case names. The last one of a name counts.
    pub fields: Vec<(String, String)>,
}

impl Template<'_> {
    pub fn get(&self, name: &str) -> &str {
        self.fields.iter().find(|f| f.0 == name).map_or("", |f| &f.1)
    }
}

pub fn templates<'a>(text: &'a str, name: &str) -> Vec<Template<'a>> {
    let name = name.to_lowercase();
    let same = |body: &&str| body.split('|').next().is_some_and(|n| n.trim().to_lowercase() == name);
    blocks(text, "{{").into_iter().filter(same).map(|body| {
        let mut t = Template { args: vec![], fields: vec![] };
        for part in split(body, "|").into_iter().skip(1) {
            let pair = split(part, "=");
            if pair.len() == 1 {
                t.args.push(part);
                continue;
            }
            let (key, value) = (pair[0].to_lowercase(), pair[1..].join("="));
            match t.fields.iter_mut().find(|f| f.0 == key) {
                Some(old) => old.1 = value,
                None => t.fields.push((key, value)),
            }
        }
        t
    }).collect()
}

/// Target and visible text of every link.
pub fn links(text: &str) -> Vec<(&str, &str)> {
    blocks(text, "[[").into_iter().map(|body| {
        let parts = split(body, "|");
        (parts[0], parts[parts.len() - 1])
    }).collect()
}

/// The only element of a list, or an error that names what was expected.
pub fn only<T>(mut list: Vec<T>, what: &str) -> crate::Result<T> {
    match list.pop() {
        Some(item) if list.is_empty() => Ok(item),
        Some(_) => Err(format!("more than one {what}").into()),
        None => Err(format!("no {what}").into()),
    }
}
