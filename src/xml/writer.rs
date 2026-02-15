//! XML writer — converts an XmlNode tree back to XML text.
//!
//! This is the "write" counterpart to the parser in resolver.rs.
//! It produces properly indented XML with namespace declarations preserved.

use crate::path::resolver::XmlNode;

/// Write an XmlNode tree back to XML string with proper formatting.
pub fn write_xml(node: &XmlNode, indent: usize) -> String {
    let mut output = String::new();

    if indent == 0 {
        output.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    }

    write_node(&mut output, node, indent);
    output
}

fn write_node(out: &mut String, node: &XmlNode, indent: usize) {
    let pad = "    ".repeat(indent);

    // Opening tag
    out.push_str(&pad);
    out.push('<');
    out.push_str(&node.name);

    // Attributes
    for (key, value) in &node.attributes {
        out.push(' ');
        out.push_str(key);
        out.push_str("=\"");
        out.push_str(&escape_xml_attr(value));
        out.push('"');
    }

    // Self-closing if no children and no text
    if node.children.is_empty() && node.text.is_none() {
        out.push_str("/>\n");
        return;
    }

    out.push('>');

    // Text-only element (no children)
    if node.children.is_empty()
        && let Some(text) = &node.text
    {
        out.push_str(&escape_xml_text(text));
        out.push_str("</");
        out.push_str(&node.name);
        out.push_str(">\n");
        return;
    }

    // Has children
    out.push('\n');

    // If there's text before children, write it
    if let Some(text) = &node.text {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            out.push_str(&"    ".repeat(indent + 1));
            out.push_str(&escape_xml_text(trimmed));
            out.push('\n');
        }
    }

    for child in &node.children {
        write_node(out, child, indent + 1);
    }

    out.push_str(&pad);
    out.push_str("</");
    out.push_str(&node.name);
    out.push_str(">\n");
}

fn escape_xml_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_xml_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_write_simple_element() {
        let node = XmlNode {
            name: "fullName".to_string(),
            text: Some("Revenue".to_string()),
            children: Vec::new(),
            attributes: Vec::new(),
        };
        let xml = write_xml(&node, 0);
        assert!(xml.contains("<fullName>Revenue</fullName>"));
    }

    #[test]
    fn test_write_with_attributes() {
        let mut node = XmlNode::new("CustomObject");
        node.attributes.push((
            "xmlns".to_string(),
            "http://soap.sforce.com/2006/04/metadata".to_string(),
        ));
        let mut child = XmlNode::new("fullName");
        child.text = Some("Account".to_string());
        node.children.push(child);

        let xml = write_xml(&node, 0);
        assert!(xml.contains("xmlns=\"http://soap.sforce.com/2006/04/metadata\""));
        assert!(xml.contains("<fullName>Account</fullName>"));
    }

    #[test]
    fn test_roundtrip_escape() {
        let mut node = XmlNode::new("formula");
        node.text = Some("Value < 0 && Name == \"test\"".to_string());
        let xml = write_xml(&node, 0);
        assert!(xml.contains("&lt;"));
        assert!(xml.contains("&amp;"));
    }
}
