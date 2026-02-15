//! Operation executor — applies operations to an in-memory XmlNode tree.

use anyhow::{Context, Result, bail};

use crate::instruction::{Action, Operation};
use crate::path::parser::ParsedPath;
use crate::path::resolver::XmlNode;

/// Result of executing a single operation.
#[allow(dead_code)]
#[derive(Debug)]
pub struct OpResult {
    pub index: usize,
    pub action: Action,
    pub path: String,
    pub success: bool,
    pub message: String,
}

/// Execute all operations against the XML tree.
///
/// In atomic mode (default), all operations are validated first, then applied.
/// In partial mode, each operation is applied independently.
pub fn execute_operations(
    root: &mut XmlNode,
    operations: &[Operation],
    variables: &std::collections::HashMap<String, String>,
    partial: bool,
) -> Result<Vec<OpResult>> {
    let mut results = Vec::new();

    // First pass: validate all operations (in atomic mode)
    if !partial {
        for (i, op) in operations.iter().enumerate() {
            if let Err(e) = validate_operation(root, op, variables) {
                bail!(
                    "Operation {} ({}) failed validation: {}",
                    i + 1,
                    op.action,
                    e
                );
            }
        }
    }

    // Second pass: apply operations
    for (i, op) in operations.iter().enumerate() {
        match apply_operation(root, op, variables) {
            Ok(msg) => {
                results.push(OpResult {
                    index: i + 1,
                    action: op.action,
                    path: effective_path(op),
                    success: true,
                    message: msg,
                });
            }
            Err(e) => {
                if partial {
                    results.push(OpResult {
                        index: i + 1,
                        action: op.action,
                        path: effective_path(op),
                        success: false,
                        message: e.to_string(),
                    });
                } else {
                    bail!("Operation {} ({}) failed: {}", i + 1, op.action, e);
                }
            }
        }
    }

    Ok(results)
}

fn effective_path(op: &Operation) -> String {
    if !op.path.is_empty() {
        op.path.clone()
    } else if let Some(ref from) = op.from_path {
        from.clone()
    } else {
        "<no path>".to_string()
    }
}

/// Validate a single operation without applying it.
fn validate_operation(
    root: &XmlNode,
    op: &Operation,
    variables: &std::collections::HashMap<String, String>,
) -> Result<()> {
    // Check condition first
    if let Some(ref cond) = op.condition
        && !check_condition(root, cond, variables)?
    {
        return Ok(()); // Condition not met, skip (not an error)
    }

    match op.action {
        Action::Set => {
            let path_str = substitute_vars(&op.path, variables);
            let path = ParsedPath::parse(&path_str)?;
            let resolved = root.resolve(&path);
            if resolved.is_empty() {
                bail!("Path not found: {path_str}");
            }
            // Check expect_current if provided
            if let Some(ref expected) = op.expect_current {
                let expected = substitute_vars(expected, variables);
                if path.targets_text() {
                    let parent_path = path.without_text();
                    let parent_results = root.resolve(&parent_path);
                    for r in &parent_results {
                        if let Some(ref text) = r.node.text
                            && text.trim() != expected.trim()
                        {
                            bail!(
                                "expect_current mismatch: expected '{}', found '{}'",
                                expected,
                                text.trim()
                            );
                        }
                    }
                }
            }
        }
        Action::Add => {
            let path_str = substitute_vars(&op.path, variables);
            let path = ParsedPath::parse(&path_str)?;
            // The parent path should exist
            let resolved = root.resolve(&path);
            if resolved.is_empty() {
                bail!("Parent path not found for ADD: {path_str}");
            }
            if op.content.is_none() {
                bail!("ADD operation requires 'content' field");
            }
        }
        Action::Remove => {
            let path_str = substitute_vars(&op.path, variables);
            let path = ParsedPath::parse(&path_str)?;
            let resolved = root.resolve(&path);
            if resolved.is_empty() {
                bail!("Path not found for REMOVE: {path_str}");
            }
        }
        Action::Replace => {
            let path_str = substitute_vars(&op.path, variables);
            let path = ParsedPath::parse(&path_str)?;
            let resolved = root.resolve(&path);
            if resolved.is_empty() {
                bail!("Path not found for REPLACE: {path_str}");
            }
            if op.old_value.is_none() || op.new_value.is_none() {
                bail!("REPLACE operation requires 'old_value' and 'new_value' fields");
            }
        }
        Action::Rename => {
            let path_str = substitute_vars(&op.path, variables);
            let path = ParsedPath::parse(&path_str)?;
            let resolved = root.resolve(&path);
            if resolved.is_empty() {
                bail!("Path not found for RENAME: {path_str}");
            }
            if op.new_name.is_none() {
                bail!("RENAME operation requires 'new_name' field");
            }
        }
        Action::Move => {
            if op.from_path.is_none() || op.to_path.is_none() {
                bail!("MOVE operation requires 'from_path' and 'to_path' fields");
            }
        }
    }

    Ok(())
}

/// Apply a single operation to the tree.
fn apply_operation(
    root: &mut XmlNode,
    op: &Operation,
    variables: &std::collections::HashMap<String, String>,
) -> Result<String> {
    // Check condition
    if let Some(ref cond) = op.condition
        && !check_condition(root, cond, variables)?
    {
        return Ok("Skipped (condition not met)".to_string());
    }

    match op.action {
        Action::Set => apply_set(root, op, variables),
        Action::Add => apply_add(root, op, variables),
        Action::Remove => apply_remove(root, op, variables),
        Action::Replace => apply_replace(root, op, variables),
        Action::Rename => apply_rename(root, op, variables),
        Action::Move => apply_move(root, op, variables),
    }
}

fn apply_set(
    root: &mut XmlNode,
    op: &Operation,
    variables: &std::collections::HashMap<String, String>,
) -> Result<String> {
    let path_str = substitute_vars(&op.path, variables);
    let value = op
        .value
        .as_ref()
        .map(|v| substitute_vars(v, variables))
        .ok_or_else(|| anyhow::anyhow!("SET operation requires 'value' field"))?;

    let path = ParsedPath::parse(&path_str)?;

    if path.targets_text() {
        let parent_path = path.without_text();
        set_text_at_path(root, &parent_path, &value).with_context(|| format!("SET {path_str}"))?;
        Ok(format!("{path_str} = \"{value}\""))
    } else {
        set_text_at_path(root, &path, &value).with_context(|| format!("SET {path_str}"))?;
        Ok(format!("{path_str} = \"{value}\""))
    }
}

fn apply_add(
    root: &mut XmlNode,
    op: &Operation,
    variables: &std::collections::HashMap<String, String>,
) -> Result<String> {
    let path_str = substitute_vars(&op.path, variables);
    let content = op
        .content
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("ADD operation requires 'content' field"))?;

    let path = ParsedPath::parse(&path_str)?;

    // Determine the parent path and child element name.
    // If the last segment doesn't resolve, treat it as the new element name
    // and use the path up to that point as the parent.
    let resolved = root.resolve(&path);
    let (parent_path, child_name) = if resolved.is_empty() && path.segments.len() >= 2 {
        // Last segment is the element name to create
        let parent = ParsedPath {
            segments: path.segments[..path.segments.len() - 1].to_vec(),
        };
        let name = path.segments.last().unwrap().name.clone();
        (parent, Some(name))
    } else {
        (path.clone(), None)
    };

    let mut new_node = json_to_xml_node(content, variables)?;

    // If we derived a child name from the path, rename the wrapper node
    if let Some(name) = &child_name {
        new_node.name = name.clone();
    }

    let node_name = new_node.name.clone();
    add_child_at_path(root, &parent_path, new_node)?;

    Ok(format!("Added <{node_name}> to {path_str}"))
}

fn apply_remove(
    root: &mut XmlNode,
    op: &Operation,
    variables: &std::collections::HashMap<String, String>,
) -> Result<String> {
    let path_str = substitute_vars(&op.path, variables);
    let path = ParsedPath::parse(&path_str)?;

    remove_at_path(root, &path)?;
    Ok(format!("Removed {path_str}"))
}

fn apply_replace(
    root: &mut XmlNode,
    op: &Operation,
    variables: &std::collections::HashMap<String, String>,
) -> Result<String> {
    let path_str = substitute_vars(&op.path, variables);
    let old_val = substitute_vars(op.old_value.as_deref().unwrap_or(""), variables);
    let new_val = substitute_vars(op.new_value.as_deref().unwrap_or(""), variables);
    let match_type = op.match_type.as_deref().unwrap_or("exact");

    let path = ParsedPath::parse(&path_str)?;
    let parent_path = if path.targets_text() {
        path.without_text()
    } else {
        path.clone()
    };

    replace_text_at_path(root, &parent_path, &old_val, &new_val, match_type)?;
    Ok(format!(
        "Replaced '{old_val}' with '{new_val}' at {path_str}"
    ))
}

fn apply_rename(
    root: &mut XmlNode,
    op: &Operation,
    variables: &std::collections::HashMap<String, String>,
) -> Result<String> {
    let path_str = substitute_vars(&op.path, variables);
    let new_name = substitute_vars(op.new_name.as_deref().unwrap_or(""), variables);

    let path = ParsedPath::parse(&path_str)?;
    rename_at_path(root, &path, &new_name)?;
    Ok(format!("Renamed to <{new_name}> at {path_str}"))
}

fn apply_move(
    root: &mut XmlNode,
    op: &Operation,
    variables: &std::collections::HashMap<String, String>,
) -> Result<String> {
    let from = substitute_vars(op.from_path.as_deref().unwrap_or(""), variables);
    let to = substitute_vars(op.to_path.as_deref().unwrap_or(""), variables);

    let from_path = ParsedPath::parse(&from)?;

    // Extract the node from its current position
    let extracted = extract_at_path(root, &from_path)?;

    // Find insert position
    let to_path = ParsedPath::parse(&to)?;
    add_child_at_path(root, &to_path, extracted)?;

    Ok(format!("Moved from {from} to {to}"))
}

// --- Tree mutation helpers ---

/// Set text content of nodes matching the path.
fn set_text_at_path(root: &mut XmlNode, path: &ParsedPath, value: &str) -> Result<()> {
    let indices = {
        let resolved = root.resolve(path);
        if resolved.is_empty() {
            bail!(
                "Path not found: {}",
                path.segments
                    .iter()
                    .map(|s| s.name.as_str())
                    .collect::<Vec<_>>()
                    .join("/")
            );
        }
        resolved
            .iter()
            .map(|r| r.indices.clone())
            .collect::<Vec<_>>()
    };

    for idx_path in indices {
        let node = navigate_mut(root, &idx_path)?;
        node.text = Some(value.to_string());
    }

    Ok(())
}

/// Add a child node at the resolved path.
fn add_child_at_path(root: &mut XmlNode, path: &ParsedPath, child: XmlNode) -> Result<()> {
    let indices = {
        let resolved = root.resolve(path);
        if resolved.is_empty() {
            bail!("Parent path not found for ADD");
        }
        resolved[0].indices.clone()
    };

    let parent = navigate_mut(root, &indices)?;
    parent.children.push(child);
    Ok(())
}

/// Remove a node at the resolved path.
fn remove_at_path(root: &mut XmlNode, path: &ParsedPath) -> Result<()> {
    if path.segments.len() < 2 {
        bail!("Cannot remove root element");
    }

    let parent_path = ParsedPath {
        segments: path.segments[..path.segments.len() - 1].to_vec(),
    };
    let target_segment = &path.segments[path.segments.len() - 1];

    let parent_indices = {
        let resolved = root.resolve(&parent_path);
        if resolved.is_empty() {
            bail!("Parent path not found for REMOVE");
        }
        resolved[0].indices.clone()
    };

    let parent = navigate_mut(root, &parent_indices)?;

    // Find the child to remove
    let target_name = &target_segment.name;
    let matching: Vec<usize> = parent
        .children
        .iter()
        .enumerate()
        .filter(|(_, c)| c.name == *target_name)
        .map(|(i, _)| i)
        .collect();

    let idx_to_remove = match &target_segment.selector {
        None => {
            if matching.len() == 1 {
                matching[0]
            } else {
                bail!(
                    "Ambiguous REMOVE: {} matches for <{}>. Use a selector.",
                    matching.len(),
                    target_name
                );
            }
        }
        Some(crate::path::parser::Selector::Index(idx)) => *matching
            .get(*idx)
            .ok_or_else(|| anyhow::anyhow!("Index {} out of range for <{}>", idx, target_name))?,
        Some(crate::path::parser::Selector::Predicate { key, value }) => {
            let found = parent.children.iter().enumerate().find(|(_, c)| {
                c.name == *target_name && c.child_text(key).is_some_and(|t| t == value)
            });
            found.map(|(i, _)| i).ok_or_else(|| {
                anyhow::anyhow!("No <{}> found with {}='{}'", target_name, key, value)
            })?
        }
        Some(crate::path::parser::Selector::Wildcard) => {
            bail!("Cannot REMOVE with wildcard selector — be specific");
        }
    };

    parent.children.remove(idx_to_remove);
    Ok(())
}

/// Replace text content at the resolved path.
fn replace_text_at_path(
    root: &mut XmlNode,
    path: &ParsedPath,
    old_value: &str,
    new_value: &str,
    match_type: &str,
) -> Result<()> {
    let indices = {
        let resolved = root.resolve(path);
        if resolved.is_empty() {
            bail!("Path not found for REPLACE");
        }
        resolved
            .iter()
            .map(|r| r.indices.clone())
            .collect::<Vec<_>>()
    };

    for idx_path in indices {
        let node = navigate_mut(root, &idx_path)?;
        if let Some(ref text) = node.text {
            let new_text = match match_type {
                "exact" => {
                    if text.trim() == old_value {
                        new_value.to_string()
                    } else {
                        bail!(
                            "REPLACE exact mismatch: expected '{}', found '{}'",
                            old_value,
                            text.trim()
                        );
                    }
                }
                "contains" => text.replace(old_value, new_value),
                "regex" => {
                    let re = regex::Regex::new(old_value)
                        .with_context(|| format!("Invalid regex: {old_value}"))?;
                    re.replace_all(text, new_value).to_string()
                }
                _ => bail!("Unknown match_type: {match_type}"),
            };
            node.text = Some(new_text);
        } else {
            bail!("Node has no text content to replace");
        }
    }

    Ok(())
}

/// Rename a node at the resolved path.
fn rename_at_path(root: &mut XmlNode, path: &ParsedPath, new_name: &str) -> Result<()> {
    let indices = {
        let resolved = root.resolve(path);
        if resolved.is_empty() {
            bail!("Path not found for RENAME");
        }
        resolved[0].indices.clone()
    };

    let node = navigate_mut(root, &indices)?;
    node.name = new_name.to_string();
    Ok(())
}

/// Extract (remove and return) a node at the resolved path.
fn extract_at_path(root: &mut XmlNode, path: &ParsedPath) -> Result<XmlNode> {
    if path.segments.len() < 2 {
        bail!("Cannot extract root element");
    }

    let parent_path = ParsedPath {
        segments: path.segments[..path.segments.len() - 1].to_vec(),
    };
    let target_segment = &path.segments[path.segments.len() - 1];

    let parent_indices = {
        let resolved = root.resolve(&parent_path);
        if resolved.is_empty() {
            bail!("Parent path not found for MOVE/extract");
        }
        resolved[0].indices.clone()
    };

    let parent = navigate_mut(root, &parent_indices)?;
    let target_name = &target_segment.name;

    let matching: Vec<usize> = parent
        .children
        .iter()
        .enumerate()
        .filter(|(_, c)| c.name == *target_name)
        .map(|(i, _)| i)
        .collect();

    let idx = match &target_segment.selector {
        None if matching.len() == 1 => matching[0],
        Some(crate::path::parser::Selector::Index(i)) => *matching
            .get(*i)
            .ok_or_else(|| anyhow::anyhow!("Index out of range"))?,
        Some(crate::path::parser::Selector::Predicate { key, value }) => parent
            .children
            .iter()
            .enumerate()
            .find(|(_, c)| c.name == *target_name && c.child_text(key).is_some_and(|t| t == value))
            .map(|(i, _)| i)
            .ok_or_else(|| anyhow::anyhow!("Predicate match not found"))?,
        _ => bail!("Ambiguous or unsupported selector for MOVE"),
    };

    Ok(parent.children.remove(idx))
}

/// Navigate to a mutable node reference using an index path.
fn navigate_mut<'a>(root: &'a mut XmlNode, indices: &[usize]) -> Result<&'a mut XmlNode> {
    let mut current = root;
    for &idx in indices {
        current = current
            .children
            .get_mut(idx)
            .ok_or_else(|| anyhow::anyhow!("Index {idx} out of range during navigation"))?;
    }
    Ok(current)
}

/// Check a conditional expression.
fn check_condition(
    root: &XmlNode,
    cond: &crate::instruction::Condition,
    variables: &std::collections::HashMap<String, String>,
) -> Result<bool> {
    let path_str = substitute_vars(&cond.path, variables);
    let path = ParsedPath::parse(&path_str)?;
    let resolved = root.resolve(&path);

    if resolved.is_empty() {
        return Ok(false);
    }

    for r in &resolved {
        if let Some(ref text) = r.node.text {
            if let Some(ref eq) = cond.equals
                && text.trim() != substitute_vars(eq, variables).trim()
            {
                return Ok(false);
            }
            if let Some(ref contains) = cond.contains
                && !text.contains(&substitute_vars(contains, variables))
            {
                return Ok(false);
            }
        }
    }

    Ok(true)
}

/// Substitute ${variable} references in a string.
fn substitute_vars(s: &str, variables: &std::collections::HashMap<String, String>) -> String {
    let mut result = s.to_string();
    for (key, value) in variables {
        let pattern = format!("${{{key}}}");
        result = result.replace(&pattern, value);
    }
    result
}

/// Convert a JSON value to an XmlNode tree.
///
/// The JSON is expected in the format used by instruction `content` fields:
/// ```json
/// { "fullName": "Revenue_Tier__c", "type": "Text", "length": "50" }
/// ```
fn json_to_xml_node(
    value: &serde_json::Value,
    variables: &std::collections::HashMap<String, String>,
) -> Result<XmlNode> {
    match value {
        serde_json::Value::Object(map) => {
            // Determine the wrapper element name
            // If the map has a single key, that's the element name
            // Otherwise, create a generic wrapper with children
            let mut root = XmlNode::new("__temp__");

            for (key, val) in map {
                match val {
                    serde_json::Value::String(s) => {
                        let mut child = XmlNode::new(key.clone());
                        child.text = Some(substitute_vars(s, variables));
                        root.children.push(child);
                    }
                    serde_json::Value::Number(n) => {
                        let mut child = XmlNode::new(key.clone());
                        child.text = Some(n.to_string());
                        root.children.push(child);
                    }
                    serde_json::Value::Bool(b) => {
                        let mut child = XmlNode::new(key.clone());
                        child.text = Some(b.to_string());
                        root.children.push(child);
                    }
                    serde_json::Value::Object(_) => {
                        let mut child = json_to_xml_node(val, variables)?;
                        child.name = key.clone();
                        root.children.push(child);
                    }
                    serde_json::Value::Array(arr) => {
                        for item in arr {
                            match item {
                                serde_json::Value::Object(obj) => {
                                    // Handle array of objects (e.g., picklist values)
                                    let mut child = XmlNode::new(key.clone());
                                    for (k, v) in obj {
                                        if let serde_json::Value::String(s) = v {
                                            let mut sub = XmlNode::new(k.clone());
                                            sub.text = Some(substitute_vars(s, variables));
                                            child.children.push(sub);
                                        }
                                    }
                                    root.children.push(child);
                                }
                                serde_json::Value::String(s) => {
                                    let mut child = XmlNode::new(key.clone());
                                    child.text = Some(substitute_vars(s, variables));
                                    root.children.push(child);
                                }
                                _ => {}
                            }
                        }
                    }
                    serde_json::Value::Null => {} // skip nulls
                }
            }

            // If we ended up with a single child inside the temp wrapper,
            // and that child was from a nested object (has its own children),
            // unwrap it — return the child directly so the element name is correct.
            if root.children.len() == 1 && !root.children[0].children.is_empty() {
                Ok(root.children.remove(0))
            } else {
                Ok(root)
            }
        }
        serde_json::Value::String(s) => {
            let mut node = XmlNode::new("__value__");
            node.text = Some(substitute_vars(s, variables));
            Ok(node)
        }
        _ => bail!("Unsupported content type for ADD: expected object or string"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path::resolver::parse_xml_string;
    use std::collections::HashMap;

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
</CustomObject>"#;

    #[test]
    fn test_set_operation() {
        let mut root = parse_xml_string(SAMPLE_XML).unwrap();
        let vars = HashMap::new();
        let op = Operation {
            action: Action::Set,
            path: "/CustomObject/fields[fullName='AnnualRevenue']/required/#text".to_string(),
            value: Some("true".to_string()),
            content: None,
            position: None,
            old_value: None,
            new_value: None,
            match_type: None,
            new_name: None,
            from_path: None,
            to_path: None,
            expect_current: None,
            confirm: None,
            description: None,
            condition: None,
        };

        let results = execute_operations(&mut root, &[op], &vars, false).unwrap();
        assert!(results[0].success);

        // Verify the value was set
        let path =
            ParsedPath::parse("/CustomObject/fields[fullName='AnnualRevenue']/required/#text")
                .unwrap();
        let resolved = root.resolve(&path);
        assert_eq!(resolved[0].node.text.as_deref(), Some("true"));
    }

    #[test]
    fn test_add_operation() {
        let mut root = parse_xml_string(SAMPLE_XML).unwrap();
        let vars = HashMap::new();
        // Content wraps the child elements under a "fields" key, which becomes the element name
        let content = serde_json::json!({
            "fields": {
                "fullName": "NewField__c",
                "type": "Text",
                "label": "New Field"
            }
        });
        let op = Operation {
            action: Action::Add,
            path: "/CustomObject".to_string(), // Parent path — add a child here
            value: None,
            content: Some(content),
            position: None,
            old_value: None,
            new_value: None,
            match_type: None,
            new_name: None,
            from_path: None,
            to_path: None,
            expect_current: None,
            confirm: None,
            description: None,
            condition: None,
        };

        let results = execute_operations(&mut root, &[op], &vars, false).unwrap();
        assert!(results[0].success);

        // Verify the field was added — now there should be a child whose fullName child text == "NewField__c"
        let path = ParsedPath::parse("/CustomObject/fields[fullName='NewField__c']").unwrap();
        let resolved = root.resolve(&path);
        assert_eq!(resolved.len(), 1);
    }

    #[test]
    fn test_remove_operation() {
        let mut root = parse_xml_string(SAMPLE_XML).unwrap();
        let vars = HashMap::new();
        let op = Operation {
            action: Action::Remove,
            path: "/CustomObject/fields[fullName='Industry']".to_string(),
            value: None,
            content: None,
            position: None,
            old_value: None,
            new_value: None,
            match_type: None,
            new_name: None,
            from_path: None,
            to_path: None,
            expect_current: None,
            confirm: Some(true),
            description: None,
            condition: None,
        };

        let results = execute_operations(&mut root, &[op], &vars, false).unwrap();
        assert!(results[0].success);

        // Verify the field was removed
        let path = ParsedPath::parse("/CustomObject/fields[fullName='Industry']").unwrap();
        let resolved = root.resolve(&path);
        assert!(resolved.is_empty());
    }

    #[test]
    fn test_expect_current_mismatch() {
        let mut root = parse_xml_string(SAMPLE_XML).unwrap();
        let vars = HashMap::new();
        let op = Operation {
            action: Action::Set,
            path: "/CustomObject/fields[fullName='AnnualRevenue']/required/#text".to_string(),
            value: Some("true".to_string()),
            content: None,
            position: None,
            old_value: None,
            new_value: None,
            match_type: None,
            new_name: None,
            from_path: None,
            to_path: None,
            expect_current: Some("true".to_string()), // Wrong — actual is "false"
            confirm: None,
            description: None,
            condition: None,
        };

        let result = execute_operations(&mut root, &[op], &vars, false);
        assert!(result.is_err()); // Should fail validation
    }

    #[test]
    fn test_variable_substitution() {
        let mut root = parse_xml_string(SAMPLE_XML).unwrap();
        let mut vars = HashMap::new();
        vars.insert("field_name".to_string(), "AnnualRevenue".to_string());
        vars.insert("new_value".to_string(), "true".to_string());

        let op = Operation {
            action: Action::Set,
            path: "/CustomObject/fields[fullName='${field_name}']/required/#text".to_string(),
            value: Some("${new_value}".to_string()),
            content: None,
            position: None,
            old_value: None,
            new_value: None,
            match_type: None,
            new_name: None,
            from_path: None,
            to_path: None,
            expect_current: None,
            confirm: None,
            description: None,
            condition: None,
        };

        let results = execute_operations(&mut root, &[op], &vars, false).unwrap();
        assert!(results[0].success);
    }
}
