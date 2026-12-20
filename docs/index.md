---
title: Overview
---
# Run a skill in 2 MiB

Wildlight is a small Rust kernel for running bounded agent tools in a virtual machine. A trusted controller supplies an event. The kernel checks permissions, runs a user-mode program and returns a proposal.

## Start here

1. [Boot a disposable guest](BOOT.md) with one CPU.
2. [Install a module](MODULES.md) and inspect its grants.
3. [Send an event](API.md) from a trusted serial bridge.

```text
invoke 7 urgent read=/tmp/inbox task|URGENT check battery
```

The response carries request ID 7 and a proposed task. The bridge decides whether to act. The kernel never executes event text as a command.

## Choose a guide

| Goal | Guide |
|---|---|
| Connect a model running elsewhere | [Request contract](API.md) |
| Build a small skill | [Manifest and review](CONTRIBUTE.md) |
| Run several workers | [IPC](IPC.md) and [preemption](PREEMPT.md) |
| Keep data after shutdown | [Storage layout](FS.md) |
| Reproduce the measurements | [Hardware budget](LIMITS.md) and [tests](TEST.md) |

Read the [Turkish guide](TR.md) for an end-to-end walkthrough. Use test data only. This experimental kernel has a trusted console and unencrypted storage.

![Wildlight guest console running the user-mode and watchdog checks](boot.png)
