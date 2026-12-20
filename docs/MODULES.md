---
title: Module manager
---
# Agent modules

Use a disposable guest. A fresh image includes an offline catalog.
The module manager copies a reviewed program into the local agent directory.
It does not grant permissions. Every management command cancels an older
pending action, so confirm or cancel before issuing another request.

## Route an urgent event

```text
module list
module info urgent
module install urgent
yes
write /tmp/inbox URGENT low voltage
yes
module run urgent read=/tmp/inbox task
yes
ls
```

Expect a task proposal with the original text. A lowercase message without
URGENT skips the action. A missing or extra grant returns Denied. The scratch
input disappears on reboot. With a writable disk the task and skill persist.

## Remove or update

Use `module remove urgent` then `yes`. A changed local copy is a conflict.
Inspect `cat /agents/mod-urgent` and back it up before explicitly removing
a custom copy. A new kernel snapshot never overwrites it. A byte-identical
script matches the bundled version. General console commands remain trusted.

## Official catalog

[Submit one JSON manifest](https://github.com/elvi-systems/wildlight-modules)
via PR. The maintainer reviews the steps, use case and minimal ordered grants
before manual merge. GitHub main is the official list. Each kernel embeds a
[reviewed snapshot](https://github.com/elvi-systems/wildlight-modules/tree/fc790fbf50cdbd9cb83f45a6ef371717cf82b514).
No online installer or background sync runs on the device.

To reproduce from a checkout of the listed revision alongside the OS tree:

```sh
python3 -B ../wildlight-modules/catalog.py | cmp - src/catalog.in
python3 -B tools/modules.py
```

The second command needs both architectures built. A module uses one FS
slot and the same bounded ELF interpreter as other agent scripts.
