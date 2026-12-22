#!/usr/bin/env python3
"""The runner's interpreter tree: its install from a carried tar file and manifest
(weaver-runner-Spec section 3).

    runner_tree.py install PREFIX TAR TAR_SHA256 MANIFEST MANIFEST_SHA256

lays the tree TAR holds at PREFIX/lib/weaver-runner-python/, its manifest at
PREFIX/lib/weaver-runner-python.manifest and the closure file it computes at
PREFIX/lib/weaver-runner-python.closure, as root, in the stack's install window with
every agent unloaded. TAR_SHA256 is the tar file's sha256 and MANIFEST_SHA256 the
manifest's, the tree's identity, both as the carry hands them over. Nothing is
downloaded or built here: the tree is built once, off the run box, and carried.

**The tar file is judged before a byte of it is extracted, and read once, from one
copy, by one parser.** In the Spec's order:

1. The carried tar file is copied into an empty staging folder beside the tree's
   place, root's and 0700, and the copy's sha256 must be TAR_SHA256. Nothing reads
   the carried file again. The manifest is read once too, and its sha256 must be
   MANIFEST_SHA256.
2. The copy is parsed once into one member list, and each member is checked against
   the manifest: its name is a row's path, its type the row's (a link with the row's
   target), its mode the row's; no hard link, device, FIFO or other type; no link
   standing at a prefix of another member's path. Every row has exactly one member.
3. The same member list is extracted from the same copy into the staging folder's
   `tree`, with no owner kept and Python's `filter='data'` beneath the check. The
   data filter leaves a directory its default mode, so each `dir` row, all `0755` by
   the grammar, and the tree's root are then set `0755`.
4. The staged tree is read again, no link followed, and its rows must equal the
   manifest's exactly, every file's sha256 included, every entry the installing
   uid's and no file a hard link.
5. The closure file is computed from the staged tree, and the new manifest and
   closure are written as temporaries beside their places, whole and synced.
6. The staged tree is put in place: `renameat` where none stands, `renameat2` with
   `RENAME_EXCHANGE` where one does, the old tree then in the staging folder.
7. The temporaries are renamed over the manifest and the closure. Where either
   rename fails, the tree is put back as it stood and so are the manifest and the
   closure, from links to them taken before step 6, so the tree and its files never
   disagree. Only then is the staging folder removed.

A refusal at any step removes the staging folder and the temporaries, and leaves any
standing tree, manifest and closure as they were. Every refusal exits 1 with one
`REFUSED:` line on standard error.

**The closure** (weaver-runner-Spec section 3) names every file outside the tree the
interpreter and the tree's ELF files load: `DT_NEEDED` walked transitively from each,
each name resolved as the loader resolves it (the needing file's own `DT_RUNPATH`,
or its `DT_RPATH` where it has none, with `$ORIGIN`, then the loader's cache
`/etc/ld.so.cache`, then its default folders), one `exec` row for the loader `bin/python3.10` names (`PT_INTERP`) and one
`read` row per library outside the tree, by its canonical path. A name that does not
resolve refuses the install. A library loaded by `dlopen` is in no closure.
"""
import ctypes
import hashlib
import os
import stat
import struct
import sys
import tarfile

TREE = "weaver-runner-python"
MANIFEST = "weaver-runner-python.manifest"
CLOSURE = "weaver-runner-python.closure"
HEAD = ("# weaver runner interpreter 1", "# python 3.10.22")
LOCK = "# lock "
CLOSURE_HEAD = "# weaver runner closure 1"
INTERPRETER = "bin/python3.10"
CACHE = "/etc/ld.so.cache"
# The loader's default folders, after its cache, in its own order: the 64-bit
# folders of a multilib box, then the multiarch ones of a Debian-family box.
DEFAULT_DIRS = {
    62: ("/lib64", "/usr/lib64", "/lib/x86_64-linux-gnu", "/usr/lib/x86_64-linux-gnu", "/lib", "/usr/lib"),
    183: ("/lib64", "/usr/lib64", "/lib/aarch64-linux-gnu", "/usr/lib/aarch64-linux-gnu", "/lib", "/usr/lib"),
}
# The cache's architecture flags (glibc's FLAG_X8664_LIB64 and FLAG_AARCH64_LIB64),
# each beside FLAG_ELF_LIBC6.
CACHE_ARCH = {62: 0x0300, 183: 0x0a00}
RENAME_EXCHANGE = 2
AT_FDCWD = -100


class Refused(Exception):
    """A refusal, named in one line."""


def sha256_of(data):
    return hashlib.sha256(data).hexdigest()


def lower_hex(text, length):
    return len(text) == length and all(c in "0123456789abcdef" for c in text)


def manifest_path(path):
    """A path in the grammar: components joined by `/`, each neither empty nor `.` nor
    `..`, printable ASCII with space allowed and tab not."""
    return bool(path) and all(
        part not in ("", ".", "..") and all(0x20 <= ord(c) < 0x7F for c in part)
        for part in path.split("/"))


def parse_manifest(data):
    """The manifest's rows, `{path: (kind, value, mode)}`, in its own grammar, or a
    refusal naming the line. The same grammar the runner's start parses
    (crates/weaver-runner/src/tree.rs), with every link resolved inside the tree."""
    try:
        text = data.decode("ascii")
    except UnicodeDecodeError:
        raise Refused("the manifest is not ASCII text")
    if not text.endswith("\n"):
        raise Refused("the manifest does not end in a newline")
    lines = text[:-1].split("\n")
    if tuple(lines[:2]) != HEAD:
        raise Refused(f"the manifest does not begin {HEAD[0]!r}, {HEAD[1]!r}")
    if len(lines) < 3 or not lines[2].startswith(LOCK) or not lower_hex(lines[2][len(LOCK):], 64):
        raise Refused("the manifest's third line is not the lock's sha256")
    rows, last = {}, None
    for number, line in enumerate(lines[3:], 1):
        fields = line.split("\t")
        if len(fields) != 4:
            raise Refused(f"manifest row {number} is not four tab-separated fields")
        kind, value, mode, path = fields
        if not manifest_path(path):
            raise Refused(f"manifest row {number}: its path is out of the grammar")
        if kind == "dir" and value == "-" and mode == "0755":
            row = ("dir", None, 0o755)
        elif kind == "file" and mode in ("0755", "0644") and lower_hex(value, 64):
            row = ("file", value, int(mode, 8))
        elif (kind == "link" and mode == "-" and value and not value.startswith("/")
              and all(0x20 <= ord(c) < 0x7F for c in value)):
            row = ("link", value, None)
        else:
            raise Refused(f"manifest row {number} is not a dir, file or link row in its shape")
        if last is not None and last.encode() >= path.encode():
            raise Refused(f"manifest row {number} is not after the row before it in C order")
        last = path
        rows[path] = row
    for path, (kind, _, _) in rows.items():
        parent = path.rpartition("/")[0]
        if parent and rows.get(parent, ("",))[0] != "dir":
            raise Refused(f"the manifest's {path} stands in {parent}, which is no dir row")
        if kind == "link":
            resolve_link(rows, path)
    if rows.get("bin", ("",))[0] != "dir" or rows.get(INTERPRETER, ("",))[0] != "file":
        raise Refused(f"the manifest names no dir bin and file {INTERPRETER}")
    return rows


def resolve_link(rows, path):
    """The entry the link at `path` resolves to, through links of the tree alone, or a
    refusal: a target that leaves the tree, names no row, or loops."""
    parts, hops = path.split("/")[:-1] + rows[path][1].split("/"), 0
    done = []
    while parts:
        part = parts.pop(0)
        if part in ("", "."):
            continue
        if part == "..":
            if not done:
                raise Refused(f"the manifest's link {path} leaves the tree")
            done.pop()
            continue
        at = "/".join(done + [part])
        row = rows.get(at)
        if row is None:
            raise Refused(f"the manifest's link {path} resolves to {at}, which it names no row for")
        if row[0] == "link":
            hops += 1
            if hops > 40:
                raise Refused(f"the manifest's link {path} does not resolve in 40 links")
            parts = row[1].split("/") + parts
            continue
        done.append(part)
    if not done:
        raise Refused(f"the manifest's link {path} resolves to the tree's root, which has no row")
    return "/".join(done)


def judge_root_dir(path, owner):
    """`path` is a directory of `owner`, no link, written by no group and no other."""
    try:
        st = os.lstat(path)
    except OSError as error:
        raise Refused(f"{path} cannot be read: {error.strerror}")
    if not stat.S_ISDIR(st.st_mode) or st.st_uid != owner or st.st_mode & 0o022:
        raise Refused(f"{path} is not a directory of uid {owner} written by no group and no other")


def copy_hashed(source, target):
    """Copy `source` to the new file `target`, 0600, and answer the copy's sha256."""
    digest = hashlib.sha256()
    try:
        src = open(source, "rb")
    except OSError as error:
        raise Refused(f"the tar file {source} cannot be read: {error.strerror}")
    with src, open(os.open(target, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600), "wb") as dst:
        while chunk := src.read(1 << 20):
            digest.update(chunk)
            dst.write(chunk)
        dst.flush()
        os.fsync(dst.fileno())
    return digest.hexdigest()


def judge_members(members, rows):
    """Step 2: each member against its row, every row met once, no link at a prefix."""
    seen, links = set(), []
    for member in members:
        name = member.name
        row = rows.get(name)
        if row is None or not manifest_path(name):
            raise Refused(f"the tar file holds {name!r}, which the manifest names no row for")
        if name in seen:
            raise Refused(f"the tar file holds {name} twice")
        seen.add(name)
        kind, value, mode = row
        if member.isdir():
            ok = kind == "dir" and member.mode & 0o7777 == mode
        elif member.type in (tarfile.REGTYPE, tarfile.AREGTYPE):
            ok = kind == "file" and member.mode & 0o7777 == mode
        elif member.issym():
            ok = kind == "link" and member.linkname == value
            links.append(name)
        else:
            raise Refused(f"the tar file's {name} is a hard link, device, FIFO or other type, which no tree holds")
        if not ok:
            raise Refused(f"the tar file's {name} is not its manifest row's type, mode or target")
    missing = sorted(set(rows) - seen)
    if missing:
        raise Refused(f"the tar file holds no {missing[0]}, which the manifest names")
    names = sorted(seen)
    for link in links:
        if any(n.startswith(link + "/") for n in names):
            raise Refused(f"the tar file holds an entry beneath its link {link}")


def read_tree(root, owner):
    """Step 4: the rows the staged tree stands as, read with no link followed."""
    found = {}
    for here, dirs, files in os.walk(root, followlinks=False):
        for name in sorted(dirs + files):
            full = os.path.join(here, name)
            path = os.path.relpath(full, root).replace(os.sep, "/")
            st = os.lstat(full)
            if st.st_uid != owner:
                raise Refused(f"the staged tree's {path} is owned by uid {st.st_uid}, not {owner}")
            if stat.S_ISDIR(st.st_mode):
                found[path] = ("dir", None, st.st_mode & 0o7777)
            elif stat.S_ISREG(st.st_mode):
                if st.st_nlink != 1:
                    raise Refused(f"the staged tree's {path} is a hard link")
                with open(full, "rb") as f:
                    found[path] = ("file", sha256_of(f.read()), st.st_mode & 0o7777)
            elif stat.S_ISLNK(st.st_mode):
                found[path] = ("link", os.readlink(full), None)
            else:
                raise Refused(f"the staged tree's {path} is neither a directory, a file nor a link")
    return found


class Elf:
    """What the closure needs of one ELF file: its machine, `PT_INTERP`, `DT_NEEDED` and
    `DT_RUNPATH`, read from its program headers alone."""

    def __init__(self, path):
        with open(path, "rb") as f:
            data = f.read()
        if data[:4] != b"\x7fELF" or data[4] != 2 or data[5] != 1:
            raise Refused(f"{path} is not a 64-bit little-endian ELF file")
        self.machine = struct.unpack_from("<H", data, 18)[0]
        phoff, = struct.unpack_from("<Q", data, 32)
        phentsize, phnum = struct.unpack_from("<HH", data, 54)
        loads, dynamic, self.interp = [], None, None
        for i in range(phnum):
            p_type, _, p_offset, p_vaddr, _, p_filesz, _, _ = struct.unpack_from("<IIQQQQQQ", data, phoff + i * phentsize)
            if p_type == 1:
                loads.append((p_vaddr, p_offset, p_filesz))
            elif p_type == 2:
                dynamic = (p_offset, p_filesz)
            elif p_type == 3:
                self.interp = data[p_offset:p_offset + p_filesz].split(b"\0")[0].decode()
        self.needed, self.runpath, rpath = [], [], []
        if dynamic is None:
            return
        entries, strtab = [], None
        for at in range(dynamic[0], dynamic[0] + dynamic[1], 16):
            tag, value = struct.unpack_from("<qQ", data, at)
            if tag == 0:
                break
            if tag == 5:
                strtab = value
            entries.append((tag, value))
        if strtab is None:
            raise Refused(f"{path} has a dynamic section and no string table")
        base = next((off + strtab - va for va, off, size in loads if va <= strtab < va + size), None)
        if base is None:
            raise Refused(f"{path}'s string table lies in no loaded segment")

        def text(offset):
            end = data.index(b"\0", base + offset)
            return data[base + offset:end].decode()
        for tag, value in entries:
            if tag == 1:
                self.needed.append(text(value))
            elif tag == 29:
                self.runpath.extend(p for p in text(value).split(":") if p)
            elif tag == 15:
                rpath.extend(p for p in text(value).split(":") if p)
        # The loader reads DT_RPATH only where the file carries no DT_RUNPATH.
        if not self.runpath:
            self.runpath = rpath


def loader_cache(machine, cache=CACHE):
    """The loader cache's names for `machine`, `{name: path}`, first entry kept, read
    from glibc's format `glibc-ld.so.cache1.1`; nothing where the cache is absent."""
    try:
        with open(cache, "rb") as f:
            data = f.read()
    except FileNotFoundError:
        return {}
    magic = b"glibc-ld.so.cache1.1"
    if not data.startswith(magic):
        raise Refused(f"{cache} is not in glibc's cache format {magic.decode()}")
    count, = struct.unpack_from("<I", data, len(magic))
    names, arch = {}, CACHE_ARCH.get(machine)
    for i in range(count):
        flags, key, value, _, _ = struct.unpack_from("<iIIIQ", data, 48 + i * 24)
        if flags & 0xFF != 0x03 or flags & 0xFF00 != arch:
            continue
        name = data[key:data.index(b"\0", key)].decode()
        names.setdefault(name, data[value:data.index(b"\0", value)].decode())
    return names


def compute_closure(staged, final, cache=CACHE):
    """The closure file's text for the tree staged at `staged` and placed at `final`: a
    path under `final` is read beneath `staged`, and a library resolved inside the tree
    is walked and named in no row."""
    def staged_path(path):
        if path == final or path.startswith(final + "/"):
            return staged + path[len(final):]
        return path

    interpreter = Elf(os.path.join(staged, INTERPRETER))
    if interpreter.interp is None:
        raise Refused(f"{INTERPRETER} names no loader (PT_INTERP)")
    machine = interpreter.machine
    if machine not in DEFAULT_DIRS:
        raise Refused(f"{INTERPRETER} is for ELF machine {machine}, neither x86_64 nor aarch64")
    names = loader_cache(machine, cache)
    loader = os.path.realpath(interpreter.interp)
    if not os.path.isfile(loader):
        raise Refused(f"the loader {interpreter.interp} {INTERPRETER} names does not stand")
    queue = [os.path.join(staged, INTERPRETER)]
    for here, _, files in os.walk(staged):
        for name in sorted(files):
            full = os.path.join(here, name)
            if not os.path.islink(full):
                with open(full, "rb") as f:
                    if f.read(4) == b"\x7fELF":
                        queue.append(full)
    seen, outside = set(), set()
    while queue:
        path = queue.pop(0)
        real = os.path.realpath(path)
        if real in seen:
            continue
        seen.add(real)
        elf = Elf(real)
        if elf.machine != machine:
            raise Refused(f"{path} is for ELF machine {elf.machine}, not the interpreter's {machine}")
        origin = os.path.dirname(path)
        for needed in elf.needed:
            if "/" in needed:
                found = staged_path(needed) if needed.startswith("/") else os.path.join(origin, needed)
                found = found if os.path.isfile(found) else None
            else:
                found = None
                for folder in elf.runpath:
                    folder = folder.replace("${ORIGIN}", final_of(origin, staged, final)).replace("$ORIGIN", final_of(origin, staged, final))
                    candidate = os.path.join(staged_path(folder), needed)
                    if os.path.isfile(candidate):
                        found = candidate
                        break
                if found is None and needed in names and os.path.isfile(names[needed]):
                    found = names[needed]
                if found is None:
                    found = next((os.path.join(d, needed) for d in DEFAULT_DIRS[machine]
                                  if os.path.isfile(os.path.join(d, needed))), None)
            if found is None:
                raise Refused(f"{os.path.relpath(path, staged) if path.startswith(staged) else path} needs {needed}, which does not resolve on this box")
            canonical = os.path.realpath(found)
            if canonical == staged or canonical.startswith(staged + "/"):
                queue.append(canonical)
            else:
                outside.add(canonical)
                queue.append(canonical)
    rows = sorted([("exec", loader)] + [("read", p) for p in outside if p != loader], key=lambda r: r[1].encode())
    for _, path in rows:
        if "\t" in path or "\n" in path or not manifest_path(path[1:]):
            raise Refused(f"the closure's {path} is out of the path grammar")
    return CLOSURE_HEAD + "\n" + "".join(f"{kind}\t{path}\n" for kind, path in rows)


def final_of(origin, staged, final):
    """`$ORIGIN` as the placed tree will read it: a folder beneath `staged` named
    beneath `final`."""
    if origin == staged or origin.startswith(staged + "/"):
        return final + origin[len(staged):]
    return origin


def write_synced(path, data, mode):
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, mode)
    with open(fd, "wb") as f:
        f.write(data)
        f.flush()
        os.fchmod(f.fileno(), mode)
        os.fsync(f.fileno())


def renameat2_exchange(a, b):
    libc = ctypes.CDLL(None, use_errno=True)
    if libc.renameat2(AT_FDCWD, os.fsencode(a), AT_FDCWD, os.fsencode(b), RENAME_EXCHANGE) != 0:
        errno = ctypes.get_errno()
        raise OSError(errno, os.strerror(errno), a)


def install(prefix, tar, tar_sha256, manifest_file, manifest_sha256, owner, cache=CACHE, rename=os.rename,
            say=print):
    """Lay the carried tree under `prefix`, every entry `owner`'s (root in production),
    or raise Refused, leaving what stood as it was."""
    if not os.path.isabs(prefix):
        raise Refused(f"the prefix is an absolute path: {prefix!r}")
    if not (lower_hex(tar_sha256, 64) and lower_hex(manifest_sha256, 64)):
        raise Refused("TAR_SHA256 and MANIFEST_SHA256 are each 64 lowercase hex")
    if not hasattr(tarfile, "data_filter"):
        raise Refused("this Python's tarfile has no data filter (Python 3.12 or later, or a release carrying it)")
    lib = os.path.join(os.path.realpath(prefix), "lib")
    judge_root_dir(lib, owner)
    tree, manifest_at, closure_at = (os.path.join(lib, n) for n in (TREE, MANIFEST, CLOSURE))
    try:
        with open(manifest_file, "rb") as f:
            manifest = f.read()
    except OSError as error:
        raise Refused(f"the manifest {manifest_file} cannot be read: {error.strerror}")
    if sha256_of(manifest) != manifest_sha256:
        raise Refused(f"the manifest's sha256 is {sha256_of(manifest)}, not {manifest_sha256}")
    rows = parse_manifest(manifest)
    for at in (tree, manifest_at, closure_at):
        if os.path.lexists(at):
            st = os.lstat(at)
            wanted = stat.S_ISDIR if at == tree else stat.S_ISREG
            if not wanted(st.st_mode) or st.st_uid != owner:
                raise Refused(f"{at} stands and is not the {'directory' if at == tree else 'file'} of uid {owner} an install lays")
    old_umask = os.umask(0o077)
    staging = None
    temporaries = []
    try:
        staging = os.path.join(lib, f".{TREE}.staging-{os.getpid()}")
        os.mkdir(staging, 0o700)
        copy = os.path.join(staging, "carried.tar")
        got = copy_hashed(tar, copy)
        if got != tar_sha256:
            raise Refused(f"the tar file's sha256 is {got}, not {tar_sha256}")
        say(f"   step 1: the tar file copied, sha256 {got}; the manifest {manifest_sha256}, {len(rows)} rows")
        staged = os.path.join(staging, "tree")
        try:
            archive = tarfile.open(copy, "r:")
        except (tarfile.TarError, OSError) as error:
            raise Refused(f"the tar file does not parse: {error}")
        with archive:
            try:
                members = archive.getmembers()
            except tarfile.TarError as error:
                raise Refused(f"the tar file does not parse: {error}")
            judge_members(members, rows)
            say(f"   step 2: {len(members)} members, each its manifest row")
            os.mkdir(staged, 0o700)
            try:
                archive.extractall(staged, members=members, filter="data")
            except (tarfile.TarError, OSError) as error:
                raise Refused(f"the tar file did not extract: {error}")
        for path, (kind, _, _) in rows.items():
            if kind == "dir":
                os.chmod(os.path.join(staged, path), 0o755, follow_symlinks=False)
        os.chmod(staged, 0o755)
        say("   step 3: extracted under the data filter, no owner kept")
        found = read_tree(staged, owner)
        if found != rows:
            differ = sorted(set(found) ^ set(rows)) or sorted(p for p in rows if found[p] != rows[p])
            raise Refused(f"the staged tree is not its manifest: first at {differ[0]}")
        say(f"   step 4: the staged tree read again: its {len(found)} entries are the manifest's")
        closure = compute_closure(staged, tree, cache).encode()
        new_manifest, new_closure = manifest_at + f".new-{os.getpid()}", closure_at + f".new-{os.getpid()}"
        temporaries = [new_manifest, new_closure]
        write_synced(new_manifest, manifest, 0o644)
        write_synced(new_closure, closure, 0o644)
        closure_rows = closure.count(b"\n") - 1
        say(f"   step 5: the manifest and the closure ({closure_rows} rows) written beside their places")
        kept = {}
        for at, name in ((manifest_at, "old.manifest"), (closure_at, "old.closure")):
            if os.path.lexists(at):
                os.link(at, os.path.join(staging, name), follow_symlinks=False)
                kept[at] = os.path.join(staging, name)
        stood = os.path.lexists(tree)
        if stood:
            renameat2_exchange(staged, tree)
        else:
            rename(staged, tree)
        say(f"   step 6: the tree placed at {tree}" + (", the old one swapped into the staging folder" if stood else ""))
        placed = []
        try:
            for new, at in ((new_manifest, manifest_at), (new_closure, closure_at)):
                rename(new, at)
                placed.append(at)
        except OSError as error:
            # Only what was replaced is put back: the old tree swapped in again,
            # or the new one moved out, then each file this step replaced
            # restored from its link, or removed where none stood.
            if stood:
                renameat2_exchange(staged, tree)
            else:
                os.rename(tree, staged)
            for at in placed:
                if at in kept:
                    os.rename(kept[at], at)
                else:
                    os.unlink(at)
            raise Refused(f"the manifest or the closure could not be put in place ({error.strerror}), so the tree, the manifest and the closure are put back as they stood")
        temporaries = []
        say(f"   step 7: {manifest_at} and {closure_at} in place")
    finally:
        os.umask(old_umask)
        for t in temporaries:
            if os.path.lexists(t):
                os.unlink(t)
        if staging is not None and os.path.lexists(staging):
            remove_tree(staging)
    return manifest_sha256


def remove_tree(path):
    """Remove `path` and everything in it, no link followed, writable first."""
    for here, dirs, files in os.walk(path, topdown=False):
        for name in files:
            os.unlink(os.path.join(here, name))
        for name in dirs:
            full = os.path.join(here, name)
            if os.path.islink(full):
                os.unlink(full)
            else:
                os.chmod(full, 0o700)
                os.rmdir(full)
    os.chmod(path, 0o700)
    os.rmdir(path)


def main(argv):
    if len(argv) != 6 or argv[0] != "install":
        print(__doc__.split("\n\n")[1], file=sys.stderr)
        return 2
    if os.geteuid() != 0:
        print("REFUSED: the install runs as root, since the tree, its manifest and its closure are root's", file=sys.stderr)
        return 1
    _, prefix, tar, tar_sha256, manifest_file, manifest_sha256 = argv
    try:
        sha = install(prefix, tar, tar_sha256, manifest_file, manifest_sha256, owner=0)
    except Refused as refusal:
        print(f"REFUSED: {refusal}", file=sys.stderr)
        return 1
    except OSError as error:
        # A step the box refuses (a full drive, a read error) refuses the
        # install the same way, after the same clean-up.
        print(f"REFUSED: {error.filename}: {error.strerror}", file=sys.stderr)
        return 1
    print(f"installed the runner's interpreter tree {sha} under {prefix}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
