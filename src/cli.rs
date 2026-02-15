use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "sfmeta-write")]
#[command(
    about = "LLM-friendly Salesforce metadata XML writer — declarative instruction-based updates"
)]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// YAML/JSON instruction file
    #[arg(short, long, value_name = "FILE")]
    pub instructions: Option<PathBuf>,

    /// Output file (default: overwrite source in-place)
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// Validate XML before and after writing
    #[arg(long)]
    pub validate: bool,

    /// Create timestamped backup before modifying
    #[arg(long)]
    pub backup: bool,

    /// Number of backups to keep (default: unlimited)
    #[arg(long)]
    pub keep_backups: Option<usize>,

    /// Show changes without writing (dry-run)
    #[arg(long)]
    pub dry_run: bool,

    /// Detailed operation logging
    #[arg(long)]
    pub verbose: bool,

    /// Restore from backup file
    #[arg(long, value_name = "BACKUP")]
    pub rollback: Option<PathBuf>,

    /// Allow partial success (default: atomic all-or-nothing)
    #[arg(long)]
    pub partial: bool,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Generate instructions by diffing two XML files
    Diff {
        /// Original XML file
        #[arg(long)]
        before: PathBuf,

        /// Modified XML file
        #[arg(long)]
        after: PathBuf,

        /// Output instruction file
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Output format
        #[arg(long, default_value = "yaml")]
        format: String,

        /// Ignore whitespace-only changes
        #[arg(long)]
        ignore_whitespace: bool,
    },

    /// Apply instructions to multiple files
    Batch {
        /// Instruction file with multi-file targets
        #[arg(short, long)]
        instructions: PathBuf,

        /// Glob pattern for target files
        #[arg(long)]
        files: Option<String>,

        /// Process N files concurrently
        #[arg(long, default_value_t = 1)]
        parallel: usize,

        /// Stop on first error
        #[arg(long)]
        fail_fast: bool,

        /// Create backups for all modified files
        #[arg(long)]
        backup_all: bool,

        /// Preview changes across all files
        #[arg(long)]
        dry_run: bool,

        /// Detailed logging
        #[arg(long)]
        verbose: bool,
    },
}
