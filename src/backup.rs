/// Backup manager — timestamped backup creation and rollback.
use anyhow::{Context, Result};
use chrono::Local;
use std::path::{Path, PathBuf};

/// Create a timestamped backup of the given file.
///
/// Returns the backup file path.
pub fn create_backup(file_path: &Path) -> Result<PathBuf> {
    if !file_path.exists() {
        anyhow::bail!("Cannot backup non-existent file: {}", file_path.display());
    }

    let timestamp = Local::now().format("%Y%m%d_%H%M%S");
    let backup_name = format!("{}.bak.{timestamp}", file_path.display());
    let backup_path = PathBuf::from(&backup_name);

    std::fs::copy(file_path, &backup_path).with_context(|| {
        format!(
            "Failed to create backup: {} → {}",
            file_path.display(),
            backup_path.display()
        )
    })?;

    Ok(backup_path)
}

/// Restore a file from a backup.
pub fn rollback(backup_path: &Path, target_path: &Path) -> Result<()> {
    if !backup_path.exists() {
        anyhow::bail!("Backup file does not exist: {}", backup_path.display());
    }

    std::fs::copy(backup_path, target_path).with_context(|| {
        format!(
            "Failed to rollback: {} → {}",
            backup_path.display(),
            target_path.display()
        )
    })?;

    Ok(())
}

/// Clean up old backups, keeping only the N most recent.
pub fn cleanup_backups(file_path: &Path, keep: usize) -> Result<usize> {
    let parent = file_path.parent().unwrap_or(Path::new("."));
    let file_name = file_path
        .file_name()
        .ok_or_else(|| anyhow::anyhow!("Invalid file path"))?
        .to_string_lossy();

    let prefix = format!("{file_name}.bak.");

    let mut backups: Vec<PathBuf> = std::fs::read_dir(parent)?
        .filter_map(|entry| entry.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(&prefix))
        })
        .collect();

    // Sort by name descending (newest first, since timestamps sort lexicographically)
    backups.sort();
    backups.reverse();

    let mut removed = 0;
    if backups.len() > keep {
        for old in &backups[keep..] {
            std::fs::remove_file(old)
                .with_context(|| format!("Failed to remove old backup: {}", old.display()))?;
            removed += 1;
        }
    }

    Ok(removed)
}
