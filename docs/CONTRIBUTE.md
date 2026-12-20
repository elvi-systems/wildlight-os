---
title: Publish a module
---
# Submit a module

Fork [wildlight-modules](https://github.com/elvi-systems/wildlight-modules) and add a single JSON manifest. This example proposes a note when a sensor reports a low battery.

## modules/low-cell.json

```json
{
  "abi": 1,
  "id": "low-cell",
  "version": "1.0.0",
  "description": "Flag a low cell reading",
  "grants": ["read=/tmp/cell", "note"],
  "steps": ["sys 1 /tmp/cell", "when LOW", "sys 3"]
}
```

The program fits a single 428-byte slot. Keep at most 16 steps and eight calls. Use the exact grant order defined by the [instructions](AGENTS.md).

## Validate and review

```sh
python3 -B catalog.py
python3 -B -m unittest
```

Open a pull request. Show that LOW 3.2V proposes a note, OK skips, and an omitted note grant fails. Explain each permission. The maintainer reviews the diff and decides whether to merge. Merge adds the skill to the official list. A kernel includes it only after a reviewed snapshot refresh.
