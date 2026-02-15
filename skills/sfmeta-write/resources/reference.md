# sfmeta-write CLI Reference

## Synopsis

```
sfmeta-write [OPTIONS]
sfmeta-write diff --before <FILE> --after <FILE> [OPTIONS]
sfmeta-write batch --instructions <FILE> [OPTIONS]
```

## Main Options

| Option | Type | Default | Description |
|---|---|---|---|
| `--instructions <FILE>` | Path | *(required)* | YAML/JSON instruction file |
| `--output <FILE>` | Path | in-place | Write output to file instead of overwriting source |
| `--dry-run` | Flag | — | Preview changes without writing |
| `--backup` | Flag | — | Create timestamped backup before modifying |
| `--keep-backups <N>` | Integer | unlimited | Max number of backups to retain |
| `--rollback <BACKUP>` | Path | — | Restore from a backup file |
| `--validate` | Flag | — | Validate XML structure before and after |
| `--partial` | Flag | — | Allow partial success (default: atomic all-or-nothing) |
| `--verbose` | Flag | — | Detailed operation logging |

## Subcommands

### `diff` — Generate Instructions by Comparing Two XML Files

| Option | Type | Default | Description |
|---|---|---|---|
| `--before <FILE>` | Path | *(required)* | Original XML file |
| `--after <FILE>` | Path | *(required)* | Modified XML file |
| `-o, --output <FILE>` | Path | stdout | Output instruction file |
| `--format <FORMAT>` | String | `yaml` | Output format (`yaml` or `json`) |
| `--ignore-whitespace` | Flag | — | Ignore whitespace-only changes |

### `batch` — Apply Instructions to Multiple Files

| Option | Type | Default | Description |
|---|---|---|---|
| `-i, --instructions <FILE>` | Path | *(required)* | Instruction file with multi-file targets |
| `--files <GLOB>` | String | — | Glob pattern for target files |
| `--parallel <N>` | Integer | `1` | Process N files concurrently |
| `--fail-fast` | Flag | — | Stop on first error |
| `--backup-all` | Flag | — | Create backups for all modified files |
| `--dry-run` | Flag | — | Preview changes across all files |
| `--verbose` | Flag | — | Detailed logging |

## Instruction File Schema

### YAML Format

```yaml
version: "1"
target: path/to/metadata.xml
variables:
  var_name: var_value
operations:
  - action: set|add|remove|replace|rename|move
    path: "/Root/element[predicate='value']/child/#text"
    # action-specific fields below
```

### Action Fields

#### `set` — Update Text Content
```yaml
- action: set
  path: "/CustomObject/fields[fullName='Revenue']/required/#text"
  value: "true"
  expect_current: "false"    # optional: fail if current value doesn't match
```

#### `add` — Insert New Element
```yaml
- action: add
  path: /CustomObject
  content:
    fields:
      fullName: NewField__c
      type: Text
      label: New Field
```

#### `remove` — Delete Element
```yaml
- action: remove
  path: "/CustomObject/fields[fullName='OldField__c']"
  confirm: true
```

#### `replace` — Find and Replace Text
```yaml
- action: replace
  path: "/CustomObject/fields[fullName='Revenue']/label/#text"
  old_value: Revenue
  new_value: Total Revenue
  match_type: exact    # exact | contains | regex
```

#### `rename` — Change Element Name
```yaml
- action: rename
  path: "/CustomObject/fields[fullName='Revenue']/customProperty"
  new_name: standardProperty
```

#### `move` — Relocate Element
```yaml
- action: move
  from_path: "/CustomObject/fields[fullName='Revenue']"
  to_path: /CustomObject
```

### Conditional Operations

```yaml
- action: set
  path: "/CustomObject/fields[fullName='Revenue']/required/#text"
  value: "true"
  condition:
    path: "/CustomObject/fields[fullName='Revenue']/type/#text"
    equals: Currency
```

### Variable Substitution

Variables defined in `variables:` can be referenced as `${var_name}` in paths and values.

## Path Addressing

| Syntax | Example | Description |
|---|---|---|
| Predicate | `fields[fullName='Revenue']` | Match child element by value |
| Index | `fields[5]` | Match by 0-based position |
| Wildcard | `fields[*]` | Match all siblings with name |
| Text node | `required/#text` | Target text content |
| Root | `/CustomObject` | Document root element |

## Salesforce Metadata Types Cheat Sheet

| Metadata Type | Common File Suffix | Key Elements |
|---|---|---|
| Custom Object | `.object-meta.xml` | `fields`, `validationRules`, `recordTypes`, `listViews` |
| Profile | `.profile-meta.xml` | `objectPermissions`, `fieldPermissions`, `applicationVisibilities` |
| Permission Set | `.permissionset-meta.xml` | `objectPermissions`, `fieldPermissions`, `userPermissions` |
| Flow | `.flow-meta.xml` | `processType`, `start`, `decisions`, `recordCreates` |
| Apex Class | `.cls-meta.xml` | `apiVersion`, `status` |
| Layout | `.layout-meta.xml` | `layoutSections`, `layoutItems` |
| Validation Rule | (inside object) | `fullName`, `active`, `errorConditionFormula` |

## Exit Codes

| Code | Meaning |
|---|---|
| `0` | Success |
| `1` | Error (invalid input, validation failure, operation error) |
