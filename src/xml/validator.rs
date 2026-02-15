//! XML validation — structural checks for Salesforce metadata XML.

use crate::path::resolver::XmlNode;

/// Validate that the XML document is structurally sound for Salesforce metadata.
pub fn validate_structure(root: &XmlNode) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    // Check 1: Root element should have xmlns attribute
    check_namespace(root, &mut issues);

    // Check 2: Common Salesforce metadata types should have fullName
    check_full_name(root, &mut issues);

    issues
}

/// Check that the Salesforce metadata namespace is present.
fn check_namespace(root: &XmlNode, issues: &mut Vec<ValidationIssue>) {
    let has_xmlns = root
        .attributes
        .iter()
        .any(|(k, v)| k == "xmlns" && v == "http://soap.sforce.com/2006/04/metadata");

    if !has_xmlns {
        issues.push(ValidationIssue {
            severity: Severity::Warning,
            message: format!(
                "Missing Salesforce metadata namespace on <{}>. Expected xmlns=\"http://soap.sforce.com/2006/04/metadata\"",
                root.name
            ),
        });
    }
}

/// Check that types which typically require fullName have it.
fn check_full_name(root: &XmlNode, issues: &mut Vec<ValidationIssue>) {
    let types_requiring_fullname = [
        "CustomObject",
        "CustomField",
        "Profile",
        "PermissionSet",
        "Layout",
        "Flow",
        "ApexClass",
        "ApexTrigger",
        "LightningComponentBundle",
    ];

    if types_requiring_fullname.contains(&root.name.as_str()) {
        let has_full_name = root.children.iter().any(|c| c.name == "fullName");
        if !has_full_name {
            issues.push(ValidationIssue {
                severity: Severity::Info,
                message: format!("<{}> does not have a <fullName> child element", root.name),
            });
        }
    }
}

#[derive(Debug, Clone)]
pub struct ValidationIssue {
    pub severity: Severity,
    pub message: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Severity::Error => write!(f, "ERROR"),
            Severity::Warning => write!(f, "WARNING"),
            Severity::Info => write!(f, "INFO"),
        }
    }
}

impl std::fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.severity, self.message)
    }
}
