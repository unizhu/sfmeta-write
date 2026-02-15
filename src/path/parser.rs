//! Path parser — handles both predicate-based and index-based paths.
//!
//! Supported path formats:
//!   `/CustomObject/fields[fullName='Revenue']/required/#text`   (predicate)
//!   `/CustomObject[0]/fields[5]/required[0]/#text`              (index)

/// A parsed path, consisting of a sequence of segments.
#[derive(Debug, Clone)]
pub struct ParsedPath {
    pub segments: Vec<PathSegment>,
}

/// A single segment in a path (e.g. `fields`, `fields[5]`, `fields[fullName='Revenue']`).
#[derive(Debug, Clone)]
pub struct PathSegment {
    /// Element name (e.g. "fields", "required", "#text")
    pub name: String,
    /// Optional predicate or index selector
    pub selector: Option<Selector>,
}

/// How to select among sibling elements with the same name.
#[derive(Debug, Clone)]
pub enum Selector {
    /// Positional index: `[5]`
    Index(usize),
    /// Key-value predicate: `[fullName='Revenue']`
    Predicate { key: String, value: String },
    /// Wildcard: `[*]`
    Wildcard,
}

impl ParsedPath {
    /// Parse a path string into segments.
    ///
    /// Examples:
    ///   `"/CustomObject/fields[fullName='Revenue']/required/#text"`
    ///   `"/CustomObject[0]/fields[5]/required[0]/#text"`
    pub fn parse(path: &str) -> anyhow::Result<Self> {
        let path = path.trim();
        if path.is_empty() {
            anyhow::bail!("Empty path");
        }

        let mut segments = Vec::new();
        // Remove leading slash
        let path = path.strip_prefix('/').unwrap_or(path);

        for part in split_path_segments(path) {
            let segment = parse_segment(part)?;
            segments.push(segment);
        }

        if segments.is_empty() {
            anyhow::bail!("Path has no segments: {path}");
        }

        Ok(ParsedPath { segments })
    }

    /// Returns true if the last segment is `#text`.
    pub fn targets_text(&self) -> bool {
        self.segments.last().is_some_and(|s| s.name == "#text")
    }

    /// Returns the path without the trailing `#text` segment, if present.
    pub fn without_text(&self) -> ParsedPath {
        let mut segments = self.segments.clone();
        if segments.last().is_some_and(|s| s.name == "#text") {
            segments.pop();
        }
        ParsedPath { segments }
    }
}

/// Split a path by `/` but respect brackets (don't split inside `[...]`).
fn split_path_segments(path: &str) -> Vec<&str> {
    let mut segments = Vec::new();
    let mut depth = 0;
    let mut start = 0;

    for (i, ch) in path.char_indices() {
        match ch {
            '[' => depth += 1,
            ']' => depth -= 1,
            '/' if depth == 0 => {
                if i > start {
                    segments.push(&path[start..i]);
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < path.len() {
        segments.push(&path[start..]);
    }
    segments
}

/// Parse a single segment like "fields[fullName='Revenue']" or "fields[5]".
fn parse_segment(s: &str) -> anyhow::Result<PathSegment> {
    if let Some(bracket_start) = s.find('[') {
        let name = s[..bracket_start].to_string();
        let bracket_content = s[bracket_start + 1..]
            .strip_suffix(']')
            .ok_or_else(|| anyhow::anyhow!("Unclosed bracket in segment: {s}"))?;

        let selector = parse_selector(bracket_content)?;
        Ok(PathSegment {
            name,
            selector: Some(selector),
        })
    } else {
        Ok(PathSegment {
            name: s.to_string(),
            selector: None,
        })
    }
}

/// Parse the content inside brackets: "5", "fullName='Revenue'", "*".
fn parse_selector(content: &str) -> anyhow::Result<Selector> {
    let content = content.trim();

    // Wildcard
    if content == "*" {
        return Ok(Selector::Wildcard);
    }

    // Index: pure digits
    if content.chars().all(|c| c.is_ascii_digit()) {
        let index: usize = content.parse()?;
        return Ok(Selector::Index(index));
    }

    // Predicate: key='value' or key="value"
    if let Some(eq_pos) = content.find('=') {
        let key = content[..eq_pos].trim().to_string();
        let value_part = content[eq_pos + 1..].trim();
        // Strip quotes
        let value = value_part
            .strip_prefix('\'')
            .and_then(|v| v.strip_suffix('\''))
            .or_else(|| {
                value_part
                    .strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
            })
            .ok_or_else(|| anyhow::anyhow!("Predicate value must be quoted: {content}"))?
            .to_string();

        return Ok(Selector::Predicate { key, value });
    }

    anyhow::bail!("Invalid selector: [{content}]");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_predicate_path() {
        let path =
            ParsedPath::parse("/CustomObject/fields[fullName='Revenue']/required/#text").unwrap();
        assert_eq!(path.segments.len(), 4);
        assert_eq!(path.segments[0].name, "CustomObject");
        assert!(path.segments[0].selector.is_none());
        assert_eq!(path.segments[1].name, "fields");
        match &path.segments[1].selector {
            Some(Selector::Predicate { key, value }) => {
                assert_eq!(key, "fullName");
                assert_eq!(value, "Revenue");
            }
            _ => panic!("Expected predicate selector"),
        }
        assert_eq!(path.segments[2].name, "required");
        assert_eq!(path.segments[3].name, "#text");
        assert!(path.targets_text());
    }

    #[test]
    fn test_parse_index_path() {
        let path = ParsedPath::parse("/CustomObject[0]/fields[5]/required[0]/#text").unwrap();
        assert_eq!(path.segments.len(), 4);
        match &path.segments[1].selector {
            Some(Selector::Index(5)) => {}
            _ => panic!("Expected index selector 5"),
        }
    }

    #[test]
    fn test_parse_wildcard_path() {
        let path = ParsedPath::parse("/CustomObject/fields[*]/description/#text").unwrap();
        match &path.segments[1].selector {
            Some(Selector::Wildcard) => {}
            _ => panic!("Expected wildcard selector"),
        }
    }

    #[test]
    fn test_without_text() {
        let path =
            ParsedPath::parse("/CustomObject/fields[fullName='Revenue']/required/#text").unwrap();
        let no_text = path.without_text();
        assert_eq!(no_text.segments.len(), 3);
        assert_eq!(no_text.segments.last().unwrap().name, "required");
    }
}
