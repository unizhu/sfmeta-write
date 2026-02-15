# sfmeta-write

[![CI](https://github.com/unizhu/sfmeta-write/actions/workflows/ci.yml/badge.svg)](https://github.com/unizhu/sfmeta-write/actions/workflows/ci.yml)
[![Release](https://github.com/unizhu/sfmeta-write/actions/workflows/release.yml/badge.svg)](https://github.com/unizhu/sfmeta-write/actions/workflows/release.yml)

**sfmeta-write** is a cross-platform CLI that declaratively updates Salesforce Metadata API XML files using simple YAML or JSON instruction files. It enables LLM agents and scripts to safely modify complex metadata (like `CustomObject`, `Profile`, `Flow`, etc.) without worrying about XML formatting, indentation, or structural integrity.

## Why this exists

Modifying Salesforce XML programmatically is error-prone. Regex replacements are brittle, and full DOM manipulation is verbose. **sfmeta-write** bridges this gap by letting you describe *what* you want to change (e.g., "set the label of the Revenue field") rather than *how* to change it. It safeguards operations with pre-flight validation, atomic execution, and automatic backups.

## Features

- **Declarative Instructions**: Define changes in YAML/JSON (Set, Add, Remove, Replace, Rename, Move).
- **Robust Path Addressing**: Target elements by value (`fields[fullName='Revenue']`), position (`fields[5]`), or wildcard (`fields[*]`).
- **Safety First**:
  - **Atomic**: All operations succeed, or none do (unless `--partial` is used).
  - **Validation**: checks XML structure and Salesforce-specific constraints.
  - **Backups**: Automatic timestamped backups and built-in rollback.
- **Dry Run**: Preview changes and see a summary of what will happen.
- **Cross-Platform**: Pre-built binaries for macOS, Linux, and Windows (x64/ARM64).
- **Agent Skill**: Ships as a self-contained skill for Claude Code, Cursor, and other AI agents.

## Install

### One-liner install (recommended)

Downloads the correct binary for your platform and installs the full Agent Skill package.

**macOS / Linux:**
```bash
curl -fsSL https://raw.githubusercontent.com/unizhu/sfmeta-write/main/install.sh | bash
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/unizhu/sfmeta-write/main/install.ps1 | iex
```

**Custom install directory** — use `--dir` to choose where the skill is installed:
```bash
# macOS / Linux
curl -fsSL https://raw.githubusercontent.com/unizhu/sfmeta-write/main/install.sh | bash -s -- --dir ~/.ugent/skills

# Windows (PowerShell)
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/unizhu/sfmeta-write/main/install.ps1))) -Dir "$env:USERPROFILE\.ugent\skills"
```

Default install directory: `~/.claude/skills/sfmeta-write/`

### Pre-built binaries

Download a binary for your platform from the [GitHub Releases](https://github.com/unizhu/sfmeta-write/releases) page:

| Platform | Binary |
|---|---|
| macOS Intel | `sfmeta-write-darwin-x86_64` |
| macOS ARM (Apple Silicon) | `sfmeta-write-darwin-aarch64` |
| Linux AMD64 | `sfmeta-write-linux-x86_64` |
| Linux aarch64 | `sfmeta-write-linux-aarch64` |
| Windows AMD64 | `sfmeta-write-windows-x86_64.exe` |
| Windows aarch64 | `sfmeta-write-windows-aarch64.exe` |

### From source

```bash
git clone https://github.com/unizhu/sfmeta-write.git
cd sfmeta-write
cargo build --release
```

Binary location: `./target/release/sfmeta-write`

## Quick Start

### 1. Create an instruction file (`update.yaml`)

```yaml
version: "1"
target: force-app/main/default/objects/Account/Account.object-meta.xml
operations:
  - action: set
    path: "/CustomObject/fields[fullName='AnnualRevenue']/required/#text"
    value: "true"

  - action: add
    path: /CustomObject
    content:
      fields:
        fullName: NewField__c
        type: Text
        label: New Field
        length: "100"
```

### 2. Preview changes (Dry Run)

```bash
sfmeta-write --instructions update.yaml --dry-run
```

### 3. Apply changes with backup

```bash
sfmeta-write --instructions update.yaml --backup
```

## Instruction File Format

### Supported Actions

| Action | Required Fields | Description |
|---|---|---|
| `set` | `path`, `value` | Update text content of an element. |
| `add` | `path`, `content` | Add new child element(s). `content` is a JSON/YAML object. |
| `remove` | `path`, `confirm: true` | Remove an element. |
| `replace` | `path`, `old_value`, `new_value` | Replace substring in text (supports regex). |
| `rename` | `path`, `new_name` | Rename an XML tag. |
| `move` | `from_path`, `to_path` | Move an element to a new parent or position. |

### Path Syntax

Target specific elements using XPath-like syntax:

- **Predicate**: `fields[fullName='Revenue']` — Match `<fields>` where `<fullName>` is 'Revenue'.
- **Index**: `fields[0]` — Match the first `<fields>` element.
- **Wildcard**: `fields[*]` — Match all `<fields>` elements.
- **Text**: `label/#text` — Target the text content of the label element.

## CLI Options

```
sfmeta-write [OPTIONS] --instructions <FILE>
```

- `--instructions <FILE>`: Path to YAML/JSON instruction file.
- `--output <FILE>`: Write result to a different file (default: overwrite in-place).
- `--dry-run`: Show what would happen without writing.
- `--backup`: Create a timestamped backup (`.bak.TIMESTAMP`) before writing.
- `--rollback <BACKUP_FILE>`: Restore a file from a specific backup.
- `--validate`: Run structural validation checks before and after writing.
- `--verbose`: Print detailed logs of every operation.

## Agent Skill

sfmeta-write includes an **Agent Skill** definition for convenient use by AI assistants.

Location: `skills/sfmeta-write/`
- `SKILL.md`: Instructions for the AI.
- `scripts/`: Cross-platform wrapper scripts.

To use custom skills in your AI environment (e.g., Claude Desktop, Cursor), point them to this directory.

## License

MIT
