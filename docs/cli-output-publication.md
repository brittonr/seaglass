# CLI output publication

Seaglass uses product-owned classes for selected CLI file outputs. The pure planner selects the payload limit, replacement policy, final mode, and required durability. The CLI shell performs the file-system work.

## Active classes

| Class | Current callers | Replacement | Final mode | Payload bound | Required completion |
| --- | --- | --- | --- | --- | --- |
| Private receipt | CLI and headless audit receipts | Replace | `0600` | 64 MiB | File and parent directory synchronized |
| User export | `generate-data` CSV and optional JSON summary | Replace | `0644` | 1 GiB | File and parent directory synchronized |

The shell stages complete bytes in the destination directory. It applies the class mode, synchronizes the stage, renames it, and synchronizes the parent directory. A required synchronization failure is an error. The error states whether this attempt committed the destination and whether durability is unknown.

The Linux and Android policy uses the pinned `durable-file-publication` revision. Other platforms fail before mutation because they do not have a reviewed CLI output policy.

## Deferred output paths

The following output paths keep their existing behavior until a separate migration proves byte and error compatibility:

- `convert` file output and `.sg` save output use command-specific errors.
- `new` templates need race-free no-replace behavior, not replace behavior.
- mapping templates and converted mappings share mapping-specific output contracts.
- headless status reports need a separate visibility and permission decision.
- executor and `DataWriter` outputs can stream large data and are not one-buffer CLI publications.

Private application state continues to use `seaglass-platform` private-state publication. It is not a user-export policy.

## Claims

One successful publication proves complete final bytes and successful file and parent synchronization for that destination attempt. It does not prove multi-file atomicity, unrelated-process exclusion, portable behavior on unsupported platforms, or universal power-loss safety.
