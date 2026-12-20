---
title: Instructions and grants
---
# Agent ABI v1

The trusted console launches a text program from exactly one file under
/agents. The same syntax works with the RAM filesystem. Inspect it with
**cat** before granting capabilities. The program starts with an empty text
register. It has no address space, native instructions, shell or direct disk
handle. Implementation is in [agent.rs](https://github.com/elvi-systems/wildlight-os/blob/main/src/agent.rs) and
[syscalls.rs](https://github.com/elvi-systems/wildlight-os/blob/main/src/syscalls.rs).

## Calls and instructions

| Instruction | Required grant | Result |
|---|---|---|
| set TEXT | none | Replace the register with a literal |
| when TEXT | none | Stop and discard all effects unless the register contains this case-sensitive substring |
| sys 1 PATH | read=PATH | Load one explicitly named file |
| sys 2 | show | Stage one console line |
| sys 3 | note | Propose a note from the register |
| sys 4 | task | Propose a task from the register |
| sys 5 | mark | Propose an ordered marker |

Run with **run /agents/NAME** followed by space-separated grants.
An omitted grant is denied. Unknown or duplicate grants fail. Only one
read path is permitted under /user, /tasks, /tmp or the five /memory
subdirectories. No wildcards, traversal or access to /system or /agents
through sys 1. Grants are created by the console for one run. The file
/system/permissions.json is descriptive and cannot extend authority.

Each script is at most 428 ASCII bytes, 16 executed lines and eight calls.
There are no jumps, loops or recursion. Output and note/task text must be
one printable line of 1–96 bytes. One console message and one proposal are
allowed per run. Effects are discarded on rejection or a failed condition.
A new run cancels any older pending action. The kernel labels output, stages
a typed proposal and requires a separate **yes** or **cancel**. Script text,
output and file values are never submitted to the shell as commands.

## Install the examples

Fresh images include both examples. Existing volumes keep their files.
Only use the following if these paths are unused, since write replaces a file.

```text
write /agents/demo set measure idle current
yes
append /agents/demo sys 4
yes
write /agents/focus sys 1 /user/preferences.md
yes
append /agents/focus when focus
yes
append /agents/focus set silent mode
yes
append /agents/focus sys 2
yes
```

Try **run /agents/demo task** and **run /agents/focus read=/user/preferences.md show**.
The latter prints a suggestion only if the file contains focus.

## Boundaries

The [user-mode interpreter](ELF.md) handles the five script calls.
The kernel copies an explicitly granted read into a private page and
checks the returned effects. There is no signed agent identity or login.
Anyone with console access can edit files and issue grants. The framebuffer,
serial console and disk are trusted. Do not grant a read if its content or
the outcome of a condition must stay secret from the operator. Output can
be misleading. This experimental interpreter has not been independently
audited. Use disposable VMs without sensitive data.
