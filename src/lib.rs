mod backup;
mod cli;
mod instruction;
mod operations;
mod path;
mod xml;

use anyhow::{Context, Result};
use clap::Parser;
use std::path::Path;

use cli::Cli;
use instruction::InstructionFile;
use operations::executor::execute_operations;
use path::resolver::parse_xml_file;
use xml::writer::write_xml;

pub fn run() -> Result<()> {
    let cli = Cli::parse();

    // Handle rollback
    if let Some(ref backup_path) = cli.rollback {
        return handle_rollback(backup_path);
    }

    // Handle subcommands
    if let Some(ref cmd) = cli.command {
        return match cmd {
            cli::Commands::Diff { .. } => {
                eprintln!("⚠ Diff mode is not yet implemented.");
                Ok(())
            }
            cli::Commands::Batch { .. } => {
                eprintln!("⚠ Batch mode is not yet implemented.");
                Ok(())
            }
        };
    }

    // Main mode: apply instructions
    let instructions_path = cli
        .instructions
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("No instruction file provided. Use -i <FILE>"))?;

    let instruction_file = load_instructions(instructions_path)?;
    apply_instructions(&cli, &instruction_file)
}

/// Load and parse an instruction file (YAML or JSON).
fn load_instructions(path: &Path) -> Result<InstructionFile> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read instruction file: {}", path.display()))?;

    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");

    let instructions: InstructionFile = match ext {
        "json" => serde_json::from_str(&content)
            .with_context(|| "Failed to parse JSON instruction file")?,
        _ => serde_yaml_ng::from_str(&content)
            .with_context(|| "Failed to parse YAML instruction file")?,
    };

    Ok(instructions)
}

/// Apply instructions to the target XML file.
fn apply_instructions(cli: &Cli, instructions: &InstructionFile) -> Result<()> {
    let target_path = Path::new(&instructions.target);

    if !target_path.exists() {
        anyhow::bail!("Target file does not exist: {}", target_path.display());
    }

    // Parse XML
    let (mut root, _original_content) = parse_xml_file(target_path)
        .with_context(|| format!("Failed to parse target XML: {}", target_path.display()))?;

    if cli.verbose {
        eprintln!("✓ Parsed target: {}", target_path.display());
    }

    // Pre-write validation
    if cli.validate {
        let issues = xml::validator::validate_structure(&root);
        for issue in &issues {
            eprintln!("  {issue}");
        }
    }

    // Execute operations
    let results = execute_operations(
        &mut root,
        &instructions.operations,
        &instructions.variables,
        cli.partial,
    )?;

    // Print results
    let succeeded = results.iter().filter(|r| r.success).count();
    let failed = results.iter().filter(|r| !r.success).count();

    for r in &results {
        if r.success {
            if cli.verbose || cli.dry_run {
                eprintln!("✓ Operation {}: {} {}", r.index, r.action, r.message);
            }
        } else {
            eprintln!("✗ Operation {}: {} — {}", r.index, r.action, r.message);
        }
    }

    if cli.dry_run {
        // Show diff preview
        let new_xml = write_xml(&root, 0);
        eprintln!("\n--- Dry run preview ---");
        eprintln!("Changes would produce {} bytes of XML", new_xml.len());
        eprintln!(
            "Summary: {}/{} operations would succeed",
            succeeded,
            results.len()
        );
        return Ok(());
    }

    // Create backup before writing
    if cli.backup {
        let backup_path = backup::create_backup(target_path)?;
        eprintln!("✓ Backup created: {}", backup_path.display());

        if let Some(keep) = cli.keep_backups {
            let removed = backup::cleanup_backups(target_path, keep)?;
            if removed > 0 && cli.verbose {
                eprintln!("  Cleaned up {removed} old backup(s)");
            }
        }
    }

    // Write output
    let new_xml = write_xml(&root, 0);

    let output_path = cli.output.as_deref().unwrap_or(target_path);
    std::fs::write(output_path, &new_xml)
        .with_context(|| format!("Failed to write output: {}", output_path.display()))?;

    // Post-write validation
    if cli.validate {
        // Re-parse to verify well-formedness
        let reparsed = path::resolver::parse_xml_string(&new_xml);
        match reparsed {
            Ok(reroot) => {
                let issues = xml::validator::validate_structure(&reroot);
                if issues.is_empty() {
                    if cli.verbose {
                        eprintln!("✓ Post-write validation: XML well-formed, structure OK");
                    }
                } else {
                    for issue in &issues {
                        eprintln!("  Post-write: {issue}");
                    }
                }
            }
            Err(e) => {
                eprintln!("✗ Post-write validation FAILED: {e}");
                eprintln!("  The written XML may be malformed. Consider rolling back.");
            }
        }
    }

    eprintln!("✓ Changes written to {}", output_path.display());
    eprintln!(
        "Summary: {succeeded}/{} operations succeeded",
        results.len()
    );

    if failed > 0 {
        eprintln!("  {failed} operation(s) failed");
    }

    Ok(())
}

fn handle_rollback(backup_path: &Path) -> Result<()> {
    // Derive target path from backup path by stripping the .bak.TIMESTAMP suffix
    let path_str = backup_path.to_string_lossy();
    let target_str = if let Some(pos) = path_str.find(".bak.") {
        &path_str[..pos]
    } else {
        anyhow::bail!(
            "Cannot determine target from backup path: {}. Expected format: file.xml.bak.TIMESTAMP",
            backup_path.display()
        );
    };

    let target_path = Path::new(target_str);
    backup::rollback(backup_path, target_path)?;
    eprintln!(
        "✓ Rolled back {} from {}",
        target_path.display(),
        backup_path.display()
    );
    Ok(())
}
