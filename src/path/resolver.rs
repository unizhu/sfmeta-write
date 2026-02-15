//! Path resolver — resolve parsed paths to nodes in a quick-xml DOM tree.
//!
//! Uses quick-xml events to build an in-memory tree, then walks it to find
//! the node(s) matching a given ParsedPath.

use quick_xml::Reader;
use quick_xml::events::Event;
use std::path::Path;

use super::parser::{ParsedPath, PathSegment, Selector};

/// A minimal in-memory XML tree node.
#[derive(Debug, Clone)]
pub struct XmlNode {
    /// Element name (local, namespace-prefix stripped)
    pub name: String,
    /// Text content (for leaf text nodes)
    pub text: Option<String>,
    /// Child elements
    pub children: Vec<XmlNode>,
    /// Attributes as (name, value) pairs
    pub attributes: Vec<(String, String)>,
}

impl XmlNode {
    pub fn new(name: impl Into<String>) -> Self {
        XmlNode {
            name: name.into(),
            text: None,
            children: Vec::new(),
            attributes: Vec::new(),
        }
    }

    /// Get the text content of a direct child element by name.
    pub fn child_text(&self, name: &str) -> Option<&str> {
        self.children
            .iter()
            .find(|c| c.name == name)
            .and_then(|c| c.text.as_deref())
    }

    /// Resolve a parsed path to matching node(s).
    ///
    /// The first segment is expected to match the root element's name.
    /// Subsequent segments navigate into children.
    pub fn resolve(&self, path: &ParsedPath) -> Vec<ResolvedNode<'_>> {
        if path.segments.is_empty() {
            return vec![];
        }

        // The first segment must match the root element name
        let first = &path.segments[0];
        if first.name != self.name {
            return vec![];
        }

        let mut current = vec![ResolvedNode {
            node: self,
            indices: Vec::new(),
        }];

        // Resolve remaining segments against children
        for segment in &path.segments[1..] {
            let mut next = Vec::new();
            for resolved in &current {
                let matches = resolve_segment(resolved.node, segment);
                for (node, idx) in matches {
                    let mut indices = resolved.indices.clone();
                    indices.push(idx);
                    next.push(ResolvedNode { node, indices });
                }
            }
            current = next;
        }

        current
    }
}

/// A resolved path result — holds a reference to the matched node and the
/// index path taken to reach it.
#[derive(Debug)]
pub struct ResolvedNode<'a> {
    pub node: &'a XmlNode,
    pub indices: Vec<usize>,
}

/// Resolve one path segment against a node's children.
fn resolve_segment<'a>(node: &'a XmlNode, segment: &PathSegment) -> Vec<(&'a XmlNode, usize)> {
    // Handle #text — it returns the node itself (text is a property, not a child)
    if segment.name == "#text" {
        return vec![(node, 0)];
    }

    let matching_children: Vec<(usize, &XmlNode)> = node
        .children
        .iter()
        .enumerate()
        .filter(|(_, c)| c.name == segment.name)
        .collect();

    match &segment.selector {
        None => {
            // No selector — match all children with this name
            // If there's exactly one, return it. Otherwise return all.
            if matching_children.len() == 1 {
                vec![(matching_children[0].1, matching_children[0].0)]
            } else {
                matching_children.into_iter().map(|(i, n)| (n, i)).collect()
            }
        }
        Some(Selector::Index(idx)) => {
            // Return the Nth matching child (not Nth overall child!)
            matching_children
                .get(*idx)
                .map(|(i, n)| vec![(*n, *i)])
                .unwrap_or_default()
        }
        Some(Selector::Predicate { key, value }) => {
            // Find matching children where child element `key` has text == `value`
            matching_children
                .into_iter()
                .filter(|(_, n)| n.child_text(key).is_some_and(|t| t == value))
                .map(|(i, n)| (n, i))
                .collect()
        }
        Some(Selector::Wildcard) => {
            // Return all matching children
            matching_children.into_iter().map(|(i, n)| (n, i)).collect()
        }
    }
}

/// Parse an XML file into our in-memory tree.
pub fn parse_xml_file(path: &Path) -> anyhow::Result<(XmlNode, String)> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("Failed to read {}: {}", path.display(), e))?;
    let root = parse_xml_string(&content)?;
    Ok((root, content))
}

/// Parse an XML string into an XmlNode tree.
pub fn parse_xml_string(xml: &str) -> anyhow::Result<XmlNode> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut stack: Vec<XmlNode> = vec![XmlNode::new("__root__")];

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                let name = strip_ns(std::str::from_utf8(e.name().as_ref())?);
                let mut node = XmlNode::new(name);
                // Collect attributes
                for attr in e.attributes().flatten() {
                    let key = std::str::from_utf8(attr.key.as_ref())?.to_string();
                    let val = attr
                        .decode_and_unescape_value(reader.decoder())?
                        .to_string();
                    node.attributes.push((key, val));
                }
                stack.push(node);
            }
            Ok(Event::End(_)) => {
                let node = stack
                    .pop()
                    .ok_or_else(|| anyhow::anyhow!("Unbalanced XML"))?;
                let parent = stack
                    .last_mut()
                    .ok_or_else(|| anyhow::anyhow!("Unbalanced XML"))?;
                parent.children.push(node);
            }
            Ok(Event::Empty(ref e)) => {
                let name = strip_ns(std::str::from_utf8(e.name().as_ref())?);
                let mut node = XmlNode::new(name);
                for attr in e.attributes().flatten() {
                    let key = std::str::from_utf8(attr.key.as_ref())?.to_string();
                    let val = attr
                        .decode_and_unescape_value(reader.decoder())?
                        .to_string();
                    node.attributes.push((key, val));
                }
                let parent = stack
                    .last_mut()
                    .ok_or_else(|| anyhow::anyhow!("Unbalanced XML"))?;
                parent.children.push(node);
            }
            Ok(Event::Text(ref e)) => {
                let text = e.decode()?.to_string();
                let trimmed = text.trim();
                if !trimmed.is_empty()
                    && let Some(current) = stack.last_mut()
                {
                    match &current.text {
                        Some(existing) => {
                            current.text = Some(format!("{existing}{text}"));
                        }
                        None => {
                            current.text = Some(text);
                        }
                    }
                }
            }
            Ok(Event::CData(ref e)) => {
                let text = std::str::from_utf8(e)?.to_string();
                if let Some(current) = stack.last_mut() {
                    match &current.text {
                        Some(existing) => {
                            current.text = Some(format!("{existing}{text}"));
                        }
                        None => {
                            current.text = Some(text);
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {} // Skip PI, comments, etc.
            Err(e) => anyhow::bail!(
                "XML parse error at position {}: {}",
                reader.error_position(),
                e
            ),
        }
    }

    // The stack should have exactly one element (the root wrapper)
    if stack.len() != 1 {
        anyhow::bail!(
            "Unbalanced XML: {} elements remaining on stack",
            stack.len()
        );
    }

    let root = stack.pop().unwrap();
    // Return the first child (the actual document root)
    root.children
        .into_iter()
        .next()
        .ok_or_else(|| anyhow::anyhow!("Empty XML document"))
}

/// Strip namespace prefix from an element name (e.g. "ns:element" → "element").
fn strip_ns(name: &str) -> String {
    match name.find(':') {
        Some(pos) => name[pos + 1..].to_string(),
        None => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path::parser::ParsedPath;

    const SAMPLE_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<CustomObject xmlns="http://soap.sforce.com/2006/04/metadata">
    <fullName>Account</fullName>
    <fields>
        <fullName>AnnualRevenue</fullName>
        <type>Currency</type>
        <required>false</required>
        <label>Annual Revenue</label>
    </fields>
    <fields>
        <fullName>Industry</fullName>
        <type>Picklist</type>
        <required>false</required>
        <label>Industry</label>
    </fields>
    <fields>
        <fullName>Name</fullName>
        <type>Text</type>
        <required>true</required>
        <label>Account Name</label>
    </fields>
</CustomObject>"#;

    #[test]
    fn test_parse_and_resolve_predicate() {
        let root = parse_xml_string(SAMPLE_XML).unwrap();

        let path =
            ParsedPath::parse("/CustomObject/fields[fullName='AnnualRevenue']/required/#text")
                .unwrap();
        let results = root.resolve(&path);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].node.text.as_deref(), Some("false"));
    }

    #[test]
    fn test_resolve_by_index() {
        let root = parse_xml_string(SAMPLE_XML).unwrap();

        // fields[1] should be "Industry"
        let path = ParsedPath::parse("/CustomObject/fields[1]/fullName/#text").unwrap();
        let results = root.resolve(&path);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].node.text.as_deref(), Some("Industry"));
    }

    #[test]
    fn test_resolve_wildcard() {
        let root = parse_xml_string(SAMPLE_XML).unwrap();

        let path = ParsedPath::parse("/CustomObject/fields[*]/fullName/#text").unwrap();
        let results = root.resolve(&path);
        assert_eq!(results.len(), 3);
    }

    #[test]
    fn test_resolve_nonexistent() {
        let root = parse_xml_string(SAMPLE_XML).unwrap();

        let path = ParsedPath::parse("/CustomObject/fields[fullName='NonExistent']/required/#text")
            .unwrap();
        let results = root.resolve(&path);
        assert!(results.is_empty());
    }
}
