---
title: Serial API
---
# Controller API v1

Connect one trusted controller to the serial console. Keep model output in the event field. Only the trusted controller selects commands, grants and modules. Do not expose the console to untrusted users or a network.

## Request

```text
module install urgent
yes
invoke 7 urgent read=/tmp/inbox task|URGENT check battery
```

Send one printable ASCII line up to 512 bytes terminated by CR. Use a positive 32-bit request ID and the exact grants from module info, in order. The first pipe separates the event. Outer whitespace is trimmed. Use at most 96 event bytes. Reject line breaks before writing to serial. The read grant supplies the event in place of file data. An invocation never falls back to reading stored data.

## Response

```json
{"v":1,"id":7,"status":"ok","action":"task","output":"","text":"URGENT check battery"}
```

Read through the next prompt. Ignore command echo and scheduler lines. Parse the single JSON line and match both id and v. The action is an empty string, task, note or mark. The output field carries sys 2 text. Treat both text fields as data. Invoke cancels prior pending actions and never stages a disk write. Use the [interactive workflow](MODULES.md) for a confirmed local write.

### Status values

| Status | Controller response |
|---|---|
| ok | Validate the proposal against local policy |
| skip | No matching event |
| denied | Check grants and their order |
| unknown or not_installed | Verify catalog and local program |
| busy | Free a worker page before retrying |
| syntax or input | Reject malformed data |
| execution | Inspect interpreter and watchdog state |

Incomplete console lines can also produce plain console errors. Reject a missing, duplicate or malformed JSON frame. IDs are for correlation only. Keep one request in flight.

### Python example

With the OS checkout and both architectures built, start from its root.

```sh
PYTHONPATH=tools python3 -B - <<'PY'
from persistence import boot, base, save
from edge import invoke
with boot(base+'.img','raw',extra=['-snapshot','-nic','none'],ram=2) as (run,_):
    save(run,'module install status')
    frame=invoke(run,42,'status','read=/tmp/status show','battery 78')
    assert frame['output']=='battery 78'
    print(frame)
PY
```

See [the tested bridge](https://github.com/elvi-systems/wildlight-os/blob/main/tools/edge.py). Never concatenate an untrusted response into a second shell command.
