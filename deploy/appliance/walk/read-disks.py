"""read-disks.py: lsblk's JSON on standard input, one line per disk on standard output.

Each line holds tab-separated fields:
    name, path, size in bytes, model, serial, filesystem, label, UUID, status, detail

- status is "system" (a part of it holds /), "inuse" (a part of it, at any depth,
  is mounted elsewhere or is active swap) or "free".
- detail is, for an in-use disk, the words that say how it is in use; for a free one,
  the partitions' filesystems.

Only devices of type "disk" are listed. Python, because the walk reads JSON here.
"""
import json
import sys


def mounts(dev):
    """Every mount point of a device and of everything under it."""
    out = [m for m in (dev.get("mountpoints") or []) if m]
    if dev.get("mountpoint"):
        out.append(dev["mountpoint"])
    for child in dev.get("children") or []:
        out.extend(mounts(child))
    return out


def clean(value):
    """One field: no tab or newline, and "-" for an empty value."""
    text = "" if value is None else str(value).strip()
    return " ".join(text.split()) or "-"


def main():
    data = json.load(sys.stdin)
    for dev in data.get("blockdevices") or []:
        if dev.get("type") != "disk":
            continue
        where = mounts(dev)
        if "/" in where:
            status, detail = "system", "-"
        elif where:
            status = "inuse"
            swap = [m for m in where if m == "[SWAP]"]
            mounted = [m for m in where if m != "[SWAP]"]
            if swap and mounted:
                detail = "in use as swap, and mounted at " + ", ".join(mounted)
            elif swap:
                detail = "in use as swap"
            else:
                detail = "in use, mounted at " + ", ".join(mounted)
        else:
            status = "free"
            parts = [c.get("fstype") or "unknown" for c in dev.get("children") or []]
            detail = ",".join(parts) if parts else "-"
        fields = [dev.get("name"), dev.get("path"), dev.get("size"), dev.get("model"),
                  dev.get("serial"), dev.get("fstype"), dev.get("label"), dev.get("uuid"),
                  status, detail]
        print("\t".join(clean(f) for f in fields))


if __name__ == "__main__":
    main()
