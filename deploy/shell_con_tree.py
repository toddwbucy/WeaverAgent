#!/usr/bin/env python3
"""shell-con's interpreter tree: its install from a carried tar file and manifest
(weaver-shell-con-Spec section 3).

    shell_con_tree.py install PREFIX TAR TAR_SHA256 MANIFEST MANIFEST_SHA256

lays the tree TAR holds at PREFIX/lib/weaver-shell-con-python/, its manifest at
PREFIX/lib/weaver-shell-con-python.manifest and the closure file it computes at
PREFIX/lib/weaver-shell-con-python.closure, as root, in the stack's install window with
every agent unloaded. TAR_SHA256 is the tar file's sha256 and MANIFEST_SHA256 the
manifest's, the tree's identity, both as the carry hands them over. Nothing is
downloaded or built here: the tree is built once, off the run box, and carried.

**The tar file is judged before a byte of it is extracted, and read once, from one
copy, by one parser.** An install first takes the lock on PREFIX/lib/ and holds it to
its end, so no two runs overlap, and refuses, naming them, any staging folder or
temporary an earlier run left, since a staging folder may hold the only copy of the
tree that stood. Then, in the Spec's order:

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
6. The staging folder's filesystem is synced, so the staged tree is on the drive
   before anything standing moves. The staged tree is put in place: `renameat` where
   none stands, `renameat2` with `RENAME_EXCHANGE` where one does, the old tree then
   in the staging folder.
7. The temporaries are renamed over the manifest and the closure, and PREFIX/lib/ is
   synced. Where anything ends the install between the swap and the last rename, a
   failed rename, an output closed early or an interrupt, the tree is put back as it
   stood and so are the manifest and the closure, from links to them taken before
   step 6, so the tree and its files never disagree; an interrupt is raised again
   once that is done. Only then is the staging folder removed. SIGINT, SIGTERM and
   SIGHUP are held from the swap to the end of the install, past the line that says
   its outcome, so a signal lands only once the three agree and the outcome is said;
   a SIGKILL in that window leaves the staging folder, which the next run refuses,
   named. Where putting back
   fails too, the staging folder, which may then hold the only copy of what stood, is
   kept, and the refusal says what stands where.

A refusal at any step removes the staging folder and the temporaries, and leaves any
standing tree, manifest and closure as they were. What the clean-up cannot remove is
said after the outcome. Every refusal exits 1 with one `REFUSED:` line on standard
error.

**The closure** (weaver-shell-con-Spec section 3) names every file outside the tree the
interpreter and the tree's ELF files load: `DT_NEEDED` walked transitively, a library
from the files that need it, each name resolved in the loader's order
(`compute_closure` states both), one `exec` row
for the loader `bin/python3.10` names (`PT_INTERP`) and one `read` row per library
outside the tree, by its canonical path. The names that do not resolve refuse the
install together, in one line, once the walk has ended. A library loaded by `dlopen`
by name, outside every `DT_NEEDED`, is in no closure.
"""
import ctypes
import errno
import fcntl
import hashlib
import os
import re
import signal
import stat
import struct
import sys
import tarfile
import tempfile

TREE = "weaver-shell-con-python"
MANIFEST = "weaver-shell-con-python.manifest"
CLOSURE = "weaver-shell-con-python.closure"
HEAD = ("# weaver shell-con interpreter 1", "# python 3.10.22")
LOCK = "# lock "
CLOSURE_HEAD = "# weaver shell-con closure 1"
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
# `$ORIGIN` as glibc's is_dst takes it: braced, or ended by no letter, digit or
# underscore. Any other `$`, with the word after it, is a token the walk refuses.
ORIGIN = re.compile(r"\$(?:\{ORIGIN\}|ORIGIN(?![A-Za-z0-9_]))")
OTHER_TOKEN = re.compile(r"(?!" + ORIGIN.pattern + r")\$(?:\{[A-Za-z0-9_]*\}?|[A-Za-z0-9_]*)")
# The glibc-hwcaps folders the loader reads on an x86_64 processor, by the level that
# each needs. It reads none for aarch64.
LEVEL = re.compile(r"/glibc-hwcaps/x86-64-v([234])/[^/]*\Z")
LEVELS = {62: (4, 3, 2, 1), 183: (1,)}
# The links one path may pass, the kernel's MAXSYMLINKS.
MAX_LINKS = 40
RENAME_EXCHANGE = 2
# The signals held across the swap window (install, step 6 to the end of step 7).
WINDOW_SIGNALS = {signal.SIGINT, signal.SIGTERM, signal.SIGHUP}
AT_FDCWD = -100


class Refused(Exception):
    """A refusal, named in one line."""


def quoted(text):
    """`text` as it stands, or quoted and escaped where it could break the refusal's
    one line or pass for a second pair in it."""
    return text if text and text.isprintable() and " " not in text else ascii(text)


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
    refusal naming the line. The same grammar shell-con's start parses
    (crates/weaver-shell-con/src/tree.rs), with every link resolved inside the tree."""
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
            raise Refused(f"the manifest's {quoted(path)} stands in {quoted(parent)}, which is no dir row")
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
                raise Refused(f"the manifest's link {quoted(path)} leaves the tree")
            done.pop()
            continue
        at = "/".join(done + [part])
        row = rows.get(at)
        if row is None:
            raise Refused(f"the manifest's link {quoted(path)} resolves to {quoted(at)}, which it names no row for")
        if row[0] == "link":
            hops += 1
            if hops > 40:
                raise Refused(f"the manifest's link {quoted(path)} does not resolve in 40 links")
            parts = row[1].split("/") + parts
            continue
        done.append(part)
    if not done:
        raise Refused(f"the manifest's link {quoted(path)} resolves to the tree's root, which has no row")
    return "/".join(done)


def judge_root_dir(path, owner):
    """`path` is a directory of `owner`, no link, written by no group and no other."""
    try:
        st = os.lstat(path)
    except OSError as error:
        raise Refused(f"{quoted(path)} cannot be read: {error.strerror}")
    if not stat.S_ISDIR(st.st_mode) or st.st_uid != owner or st.st_mode & 0o022:
        raise Refused(f"{quoted(path)} is not a directory of uid {owner} written by no group and no other")


def copy_hashed(source, target):
    """Copy `source` to the new file `target`, 0600, and answer the copy's sha256."""
    digest = hashlib.sha256()
    try:
        src = open(source, "rb")
    except OSError as error:
        raise Refused(f"the tar file {quoted(source)} cannot be read: {error.strerror}")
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
            raise Refused(f"the tar file holds {quoted(name)}, which the manifest names no row for")
        if name in seen:
            raise Refused(f"the tar file holds {quoted(name)} twice")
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
            raise Refused(f"the tar file's {quoted(name)} is a hard link, device, FIFO or other type, which no tree holds")
        if not ok:
            raise Refused(f"the tar file's {quoted(name)} is not its manifest row's type, mode or target")
    missing = sorted(set(rows) - seen)
    if missing:
        raise Refused(f"the tar file holds no {quoted(missing[0])}, which the manifest names")
    names = sorted(seen)
    for link in links:
        if any(n.startswith(link + "/") for n in names):
            raise Refused(f"the tar file holds an entry beneath its link {quoted(link)}")


def read_tree(root, owner):
    """Step 4: the rows the staged tree stands as, read with no link followed."""
    found = {}
    for here, dirs, files in os.walk(root, followlinks=False):
        for name in sorted(dirs + files):
            full = os.path.join(here, name)
            path = os.path.relpath(full, root).replace(os.sep, "/")
            st = os.lstat(full)
            if st.st_uid != owner:
                raise Refused(f"the staged tree's {quoted(path)} is owned by uid {st.st_uid}, not {owner}")
            if stat.S_ISDIR(st.st_mode):
                found[path] = ("dir", None, st.st_mode & 0o7777)
            elif stat.S_ISREG(st.st_mode):
                if st.st_nlink != 1:
                    raise Refused(f"the staged tree's {quoted(path)} is a hard link")
                with open(full, "rb") as f:
                    found[path] = ("file", sha256_of(f.read()), st.st_mode & 0o7777)
            elif stat.S_ISLNK(st.st_mode):
                found[path] = ("link", os.readlink(full), None)
            else:
                raise Refused(f"the staged tree's {quoted(path)} is neither a directory, a file nor a link")
    return found


class Elf:
    """What the closure needs of one ELF file: its machine, `PT_INTERP`, `DT_NEEDED`,
    `DT_SONAME`, `DT_RUNPATH` and `DT_RPATH`, read from its program headers alone.
    `runpath` is None where the file carries no `DT_RUNPATH`. A file the reader cannot
    read whole as one refuses, naming the file."""

    def __init__(self, path):
        with open(path, "rb") as f:
            data = f.read()
        if data[:4] != b"\x7fELF" or data[4:6] != b"\x02\x01":
            raise Refused(f"{quoted(path)} is not a 64-bit little-endian ELF file")
        try:
            self._read(data)
        except (struct.error, IndexError, ValueError, OverflowError, UnicodeDecodeError):
            raise Refused(f"{quoted(path)} is an ELF file the closure cannot read: its headers or strings run past the file")

    def _read(self, data):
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
                if p_offset + p_filesz > len(data):
                    raise IndexError(p_offset)
                self.interp = data[p_offset:p_offset + p_filesz].split(b"\0")[0].decode("ascii")
        self.needed, self.runpath, self.rpath, self.soname = [], None, [], None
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
            raise ValueError("no string table")
        base = next((off + strtab - va for va, off, size in loads if va <= strtab < va + size), None)
        if base is None:
            raise ValueError("the string table lies in no loaded segment")

        def text(offset):
            end = data.index(b"\0", base + offset)
            return data[base + offset:end].decode("ascii")
        for tag, value in entries:
            if tag == 1:
                self.needed.append(text(value))
            elif tag == 14:
                self.soname = text(value)
            elif tag == 29:
                self.runpath = text(value).split(":")
            elif tag == 15:
                self.rpath = text(value).split(":")


def elf_fits(path, machine):
    """Is `path` a regular file the loader would take for `machine`: a 64-bit
    little-endian ELF file of that machine? The loader passes over one that is not and
    goes on searching."""
    try:
        with open(path, "rb") as f:
            head = f.read(20)
    except OSError:
        return False
    return (os.path.isfile(path) and len(head) == 20 and head[:6] == b"\x7fELF\x02\x01"
            and struct.unpack_from("<H", head, 18)[0] == machine)


def loader_cache(machine, cache=CACHE):
    """The loader cache's names for `machine`, `{name: [path, ...]}`, read from glibc's
    format `glibc-ld.so.cache1.1`; nothing where the cache is absent. A name keeps every
    entry the cache holds for it, each glibc-hwcaps variant among them, since the
    loader picks among those by the CPU it runs on."""
    try:
        with open(cache, "rb") as f:
            data = f.read()
    except FileNotFoundError:
        return {}
    magic = b"glibc-ld.so.cache1.1"
    if not data.startswith(magic):
        raise Refused(f"{quoted(cache)} is not in glibc's cache format {magic.decode()}")
    names, arch = {}, CACHE_ARCH.get(machine)
    try:
        count, = struct.unpack_from("<I", data, len(magic))
        for i in range(count):
            flags, key, value, _, _ = struct.unpack_from("<iIIIQ", data, 48 + i * 24)
            if flags & 0xFF != 0x03 or flags & 0xFF00 != arch:
                continue
            name = data[key:data.index(b"\0", key)].decode("ascii")
            path = data[value:data.index(b"\0", value)].decode("ascii")
            names.setdefault(name, [])
            if path not in names[name]:
                names[name].append(path)
    except (struct.error, ValueError, OverflowError, UnicodeDecodeError):
        raise Refused(f"{quoted(cache)} runs past its own end or holds a name that is not ASCII")
    return names


def compute_closure(staged, home, cache=CACHE, defaults=None):
    """The closure file's text for the tree staged at `staged`, to be placed at `home`,
    each its canonical path: a path that leads beneath `home` is read beneath `staged`,
    and a library resolved inside the tree is walked and named in no row.

    Each `DT_NEEDED` name resolves in the loader's own order: an object already loaded
    under that name or soname; where the needing file has no `DT_RUNPATH`, its
    `DT_RPATH`, then each loading object's `DT_RPATH` up to the interpreter, an object
    that carries a `DT_RUNPATH`, an empty one too, lending none; its `DT_RUNPATH`; the
    loader's cache; the default folders. A name with a slash is a path, opened with no
    search, its `$ORIGIN` the needing file's folder.

    **The walks are made once for each level of processor** (`LEVELS`), and the rows of
    all are joined. A search folder offers a name in its `glibc-hwcaps` folders too, and
    the processor takes the highest that it can run, so what that file needs is found by
    that file's own way. A name that only a newer processor finds is no refusal: the
    older one is given the lowest variant there is.

    Every path is followed as the kernel would follow it once the tree is placed
    (`led`), and a relative one leads nowhere, since the loader reads it in the folder
    the process works in. A `$` that begins no `$ORIGIN` refuses, wherever it stands in
    a name or a search folder.

    The interpreter's own load set is walked first. Then every ELF file no other file
    of the tree needs is walked as a `dlopen` from the interpreter, over that set, and
    so reaches the libraries it needs by its own chain. Then every ELF file none of
    those walks reached is walked as a `dlopen` too, so no file goes unwalked. A file is
    needed where a `DT_NEEDED` name's last component is its file name or its soname:
    the match only orders the walks and resolves nothing.

    A name that does not resolve ends no walk: every (file, name) pair met is named in
    one refusal after the last walk, before any row is made.
    `defaults` stands in for the loader's default folders, `DEFAULT_DIRS`."""
    def begin(path):
        """Where the walk of the absolute `path` starts, and the parts it has to go."""
        if path == home or path.startswith(home + "/"):
            return home, path[len(home):].split("/")
        return "", path.split("/")

    def on_disk(at):
        return staged + at[len(home):] if at == home or at.startswith(home + "/") else at or "/"

    def led(path):
        """The file or folder on this disk the placed tree's `path` leads to, or None
        where it leads nowhere: part by part as the kernel goes, each link followed
        where it stands, a `..` the parent of the folder reached and not of the one
        spelled, and nothing past what is no folder. A part inside the tree is read in
        the staged one, by whichever way the path came there."""
        if not path.startswith("/"):
            return None
        at, parts = begin(path)
        links = 0
        while parts:
            part = parts.pop(0)
            if not os.path.isdir(on_disk(at)):
                return None
            if part in ("", "."):
                continue
            if part == "..":
                at = at.rpartition("/")[0]
                continue
            try:
                target = os.readlink(on_disk(f"{at}/{part}"))
            except OSError as error:
                if error.errno != errno.EINVAL:
                    return None
                # No link: the entry itself.
                at = f"{at}/{part}"
                continue
            links += 1
            if links > MAX_LINKS:
                return None
            if target.startswith("/"):
                at, rest = begin(target)
                parts = rest + parts
            else:
                parts = target.split("/") + parts
        return on_disk(at)

    def inside(path):
        return path == staged or path.startswith(staged + "/")

    def shown(path):
        return os.path.relpath(path, staged) if inside(path) else path

    parsed = {}
    # Every (file as shown, name as its DT_NEEDED spells it) that did not resolve.
    missed = set()

    def elf(path):
        if path not in parsed:
            parsed[path] = Elf(path)
            if parsed[path].machine != machine:
                raise Refused(f"{quoted(shown(path))} is for ELF machine {parsed[path].machine}, not the interpreter's {machine}")
            for tag, texts in (("DT_NEEDED", parsed[path].needed), ("DT_RPATH", parsed[path].rpath),
                               ("DT_RUNPATH", parsed[path].runpath or ())):
                for text in texts:
                    if token := OTHER_TOKEN.search(text):
                        raise Refused(f"{quoted(shown(path))} holds the token {quoted(token[0])} in its {tag} "
                                      f"{quoted(text)}, and the walk expands $ORIGIN alone")
        return parsed[path]

    def offered(folder, name, processor):
        """The files `folder` offers a `processor` for `name`: a glibc-hwcaps variant's,
        else its own."""
        variants = [(level, f"{folder}/glibc-hwcaps/x86-64-v{level}/{name}") for level in LEVELS[machine] if level > 1]
        return fit(variants + [(1, f"{folder}/{name}")], processor)

    def level_of(path):
        found = LEVEL.search(path)
        return int(found[1]) if found else 1

    def fit(paths, processor):
        """The files `paths`, each with its level, lead to that the loader would take on
        a `processor` of that level: those of the highest level it can run. A folder that
        is searched by its own name is level 1, whatever the name."""
        found = [(level, at) for level, path in paths if level <= processor
                 and (at := led(path)) and elf_fits(at, machine)]
        return [at for level, at in found if level == max(found)[0]]

    def expand(text, path):
        """`text` with each `$ORIGIN` the folder of the file `path`, as the placed tree
        will hold it."""
        origin = os.path.dirname(path)
        if inside(origin):
            origin = home + origin[len(staged):]
        return ORIGIN.sub(lambda _: origin, text)

    def resolve(name, path, chain, loaded, processor):
        if name in loaded:
            return loaded[name]
        if "/" in name:
            return fit([(1, name)], LEVELS[machine][0])
        needing = elf(path)
        folders = []
        if needing.runpath is None:
            for loader_path in [path] + chain:
                if elf(loader_path).runpath is None:
                    folders += [expand(f, loader_path) for f in elf(loader_path).rpath]
        else:
            folders += [expand(f, path) for f in needing.runpath]
        # An empty folder and a relative one offer nothing: the loader reads each in
        # the folder the process works in.
        for folder in folders:
            if folder.startswith("/") and (found := offered(folder, name, processor)):
                return found
        if found := fit([(level_of(path), path) for path in names.get(name, ())], processor):
            return found
        for folder in DEFAULT_DIRS[machine] if defaults is None else defaults:
            if found := offered(folder, name, processor):
                return found
        return []

    def walk(root, chain, loaded, processor):
        """Every file the load of `root`, by `chain` (its loaders, nearest first),
        reaches, with `loaded` grown by each name and soname it loads."""
        queue, reached = [(root, chain)], []
        if elf(root).soname:
            loaded.setdefault(elf(root).soname, [root])
        while queue:
            path, loaders = queue.pop(0)
            for needed in elf(path).needed:
                # Expanded before the loaded names are read, as the loader expands it:
                # one `$ORIGIN` spelling in two folders is two files.
                name = expand(needed, path)
                found = next(filter(None, (resolve(name, path, loaders, loaded, level)
                                           for level in sorted(LEVELS[machine]) if level >= processor)), [])
                if not found:
                    missed.add((shown(path), needed))
                    continue
                if name in loaded:
                    continue
                loaded[name] = found
                for at in found:
                    reached.append(at)
                    soname = elf(at).soname
                    if soname:
                        loaded.setdefault(soname, found)
                    queue.append((at, [path] + loaders))
        return reached

    interpreter_path = os.path.join(staged, INTERPRETER)
    interpreter = Elf(interpreter_path)
    if interpreter.interp is None:
        raise Refused(f"{INTERPRETER} names no loader (PT_INTERP)")
    machine = interpreter.machine
    if machine not in DEFAULT_DIRS:
        raise Refused(f"{INTERPRETER} is for ELF machine {machine}, neither x86_64 nor aarch64")
    names = loader_cache(machine, cache)
    loader = led(interpreter.interp)
    if loader is None or inside(loader) or not elf_fits(loader, machine):
        raise Refused(f"the loader {quoted(interpreter.interp)} {INTERPRETER} names does not stand outside the tree "
                      "as an ELF file of its machine")
    others = []
    for here, _, files in os.walk(staged):
        for name in files:
            full = os.path.join(here, name)
            if full == interpreter_path or os.path.islink(full):
                continue
            with open(full, "rb") as f:
                if f.read(4) == b"\x7fELF":
                    others.append(full)
    # Sorted, so neither the rows nor the first refusal hangs on the folder's order.
    others.sort()
    needers = {}
    for path in [interpreter_path] + others:
        for name in elf(path).needed:
            needers.setdefault(os.path.basename(name), set()).add(path)

    def is_needed(path):
        return any(needers.get(name, set()) - {path} for name in (os.path.basename(path), elf(path).soname))

    roots = [p for p in others if not is_needed(p)]
    every = set()
    for processor in LEVELS[machine]:
        base = {}
        reached = set(walk(interpreter_path, [], base, processor))
        for path in roots:
            reached.update(walk(path, [interpreter_path], dict(base), processor))
        # Two files that need only each other, or a file whose needers all found its name
        # elsewhere. The list is whole before the first of them is walked, so one walk
        # cannot excuse another.
        for path in sorted(set(others) - set(roots) - reached):
            reached.update(walk(path, [interpreter_path], dict(base), processor))
        every |= reached
    if missed:
        # A name is the ELF file's own text, and a file outside the tree is named by a
        # path of this box: each is quoted where it could break the line.
        pairs = "; ".join(f"{quoted(path)} needs {quoted(name)}" for path, name in sorted(missed))
        raise Refused(f"{pairs}, which {'does' if len(missed) == 1 else 'do'} not resolve on this box")
    outside = {p for p in every if not inside(p) and p != loader}
    rows = sorted([("exec", loader)] + [("read", p) for p in outside], key=lambda r: r[1].encode())
    for _, path in rows:
        if not manifest_path(path[1:]):
            raise Refused(f"the closure's {quoted(path)} is out of the path grammar")
    return CLOSURE_HEAD + "\n" + "".join(f"{kind}\t{path}\n" for kind, path in rows)


def write_synced(path, data, mode, made):
    """The file at `path`, whole and synced. **Its name joins `made` as soon as it
    stands**, so a write that fails part way leaves a file the caller removes."""
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, mode)
    made.append(path)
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


def sync_filesystem(path):
    """`syncfs(2)` on the filesystem holding the folder `path`: every file written
    there, the staged tree's among them, is on the drive before anything standing
    moves, so a power cut never leaves a placed tree of empty files."""
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        libc = ctypes.CDLL(None, use_errno=True)
        if libc.syncfs(fd) != 0:
            errno = ctypes.get_errno()
            raise OSError(errno, os.strerror(errno), path)
    finally:
        os.close(fd)


def sync_folder(path):
    """`fsync(2)` on the folder `path`, so the renames made in it are on the drive."""
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def os_error_text(error):
    """One line for an OSError: the file and the reason where it names a file, the
    reason alone, or the error's kind where it carries neither."""
    reason = error.strerror or type(error).__name__
    return f"{quoted(str(error.filename))}: {reason}" if error.filename else reason


def same_entry(a, b):
    return (a.st_dev, a.st_ino) == (b.st_dev, b.st_ino)


def install(prefix, tar, tar_sha256, manifest_file, manifest_sha256, owner, cache=CACHE, rename=os.rename,
            say=print, release=True):
    """Lay the carried tree under `prefix`, every entry `owner`'s (root in production),
    or raise Refused, leaving what stood as it was. The signals held from the swap are
    let go at the end of the clean-up, or, with `release` false, left held for the
    caller to let go once it has said the outcome."""
    if not os.path.isabs(prefix):
        raise Refused(f"the prefix is an absolute path: {quoted(prefix)}")
    if not (lower_hex(tar_sha256, 64) and lower_hex(manifest_sha256, 64)):
        raise Refused("TAR_SHA256 and MANIFEST_SHA256 are each 64 lowercase hex")
    if not hasattr(tarfile, "data_filter"):
        raise Refused("this Python's tarfile has no data filter (Python 3.12 or later, or a release carrying it)")
    lib = os.path.join(os.path.realpath(prefix), "lib")
    judge_root_dir(lib, owner)
    tree, manifest_at, closure_at = (os.path.join(lib, n) for n in (TREE, MANIFEST, CLOSURE))
    # **One install at a time**: the lock is lib/'s own, held to the end, so no
    # second run judges or moves what this one is moving.
    lock = os.open(lib, os.O_RDONLY | os.O_DIRECTORY)
    old_umask = os.umask(0o077)
    staging = None
    keep_staging = False
    temporaries = []
    problems = []
    failure = None
    held = None
    try:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise Refused(f"another install holds the lock on {quoted(lib)}")
        # **What a killed run left refuses, named**: a staging folder may hold the
        # only copy of the tree that stood, so the operator reads it, not the install.
        left = sorted(n for n in os.listdir(lib)
                      if n.startswith(f".{TREE}.staging-") or n.startswith(f"{MANIFEST}.new-")
                      or n.startswith(f"{CLOSURE}.new-"))
        if left:
            raise Refused(f"{quoted(lib)} holds what an earlier run left: {', '.join(map(quoted, left))}; a staging folder may hold the only copy of the tree that stood, so the install refuses until the operator has read and removed them")
        try:
            with open(manifest_file, "rb") as f:
                manifest = f.read()
        except OSError as error:
            raise Refused(f"the manifest {quoted(manifest_file)} cannot be read: {error.strerror}")
        if sha256_of(manifest) != manifest_sha256:
            raise Refused(f"the manifest's sha256 is {sha256_of(manifest)}, not {manifest_sha256}")
        rows = parse_manifest(manifest)
        for at in (tree, manifest_at, closure_at):
            if os.path.lexists(at):
                st = os.lstat(at)
                wanted = stat.S_ISDIR if at == tree else stat.S_ISREG
                if not wanted(st.st_mode) or st.st_uid != owner:
                    raise Refused(f"{quoted(at)} stands and is not the {'directory' if at == tree else 'file'} of uid {owner} an install lays")
        # A name of its own, made new: nothing another run made is taken for it.
        staging = tempfile.mkdtemp(prefix=f".{TREE}.staging-", dir=lib)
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
            raise Refused(f"the staged tree is not its manifest: first at {quoted(differ[0])}")
        say(f"   step 4: the staged tree read again: its {len(found)} entries are the manifest's")
        closure = compute_closure(staged, tree, cache).encode()
        suffix = os.path.basename(staging).rpartition("-")[2]
        pairs = ((manifest_at + f".new-{suffix}", manifest_at), (closure_at + f".new-{suffix}", closure_at))
        for (at, _), data in zip(pairs, (manifest, closure)):
            write_synced(at, data, 0o644, temporaries)
        closure_rows = closure.count(b"\n") - 1
        say(f"   step 5: the manifest and the closure ({closure_rows} rows) written beside their places")
        kept = {}
        for at, name in ((manifest_at, "old.manifest"), (closure_at, "old.closure")):
            if os.path.lexists(at):
                os.link(at, os.path.join(staging, name), follow_symlinks=False)
                kept[at] = os.path.join(staging, name)
        # The staged tree, the temporaries and the links reach the drive before
        # anything standing moves.
        sync_filesystem(staging)
        new_tree = os.lstat(staged)
        stood = os.path.lexists(tree)
        # **The window is closed to signals**: SIGINT, SIGTERM and SIGHUP are held
        # from the swap to the end of the install's clean-up, and, run as a command,
        # past its last line, so a signal lands only once the tree, the manifest and
        # the closure agree and the outcome is said.
        held = signal.pthread_sigmask(signal.SIG_BLOCK, WINDOW_SIGNALS)
        try:
            # From the swap on, the staging folder may hold the only copy of what
            # stood: it is kept until step 7 or a put-back has finished.
            keep_staging = True
            if stood:
                renameat2_exchange(staged, tree)
            else:
                rename(staged, tree)
            say(f"   step 6: the tree placed at {quoted(tree)}" + (", the old one swapped into the staging folder" if stood else ""))
            for new, at in pairs:
                rename(new, at)
        except BaseException as error:
            # Whether the swap happened is read off the folders, not a flag, so an
            # interrupt between two lines cannot mislead the put-back.
            if not (os.path.lexists(tree) and same_entry(os.lstat(tree), new_tree)):
                keep_staging = False
                raise
            why = error.strerror if isinstance(error, OSError) else type(error).__name__
            # Only what was replaced is put back: the old tree swapped in again,
            # or the new one moved out, then each file a rename replaced restored
            # from its link, or removed where none stood.
            tree_back, restored = False, []
            try:
                if stood:
                    renameat2_exchange(staged, tree)
                else:
                    rename(tree, staged)
                tree_back = True
                for new, at in pairs:
                    if not os.path.lexists(new):
                        if at in kept:
                            rename(kept[at], at)
                        else:
                            os.unlink(at)
                        restored.append(at)
            except BaseException as second:
                if tree_back:
                    where = f"the tree that stood is back at {quoted(tree)}" if stood else f"the new tree is moved back to {quoted(staged)}"
                else:
                    where = f"the new tree stands at {quoted(tree)}" + (f" and the tree that stood is in {quoted(staged)}" if stood else "")
                for new, at in pairs:
                    if not os.path.lexists(new) and at not in restored:
                        where += f"; {quoted(at)} is the new one" + (f", the one that stood kept as {quoted(kept[at])}" if at in kept else "")
                second_why = second.strerror if isinstance(second, OSError) else type(second).__name__
                raise Refused(f"the tree, the manifest or the closure could not be put in place ({why}), and putting back what stood failed too ({second_why}): {where}; {quoted(staging)} is kept, and nothing there is removed") from second
            keep_staging = False
            if isinstance(error, Exception):
                raise Refused(f"the tree, the manifest or the closure could not be put in place ({why}), so the tree, the manifest and the closure are put back as they stood") from error
            raise
        temporaries = []
        keep_staging = False
        try:
            sync_folder(lib)
        except OSError as error:
            problems.append(f"{quoted(lib)} could not be synced after the renames ({error.strerror})")
        try:
            say(f"   step 7: {quoted(manifest_at)} and {quoted(closure_at)} in place")
        except OSError:
            # The tree, the manifest and the closure stand together: an output that
            # closed early changes nothing laid.
            pass
    except Refused as refusal:
        failure = refusal
        raise
    except OSError as error:
        failure = Refused(os_error_text(error))
        raise failure from error
    except BaseException as error:
        failure = error
        raise
    finally:
        try:
            os.umask(old_umask)
            for t in temporaries:
                try:
                    if os.path.lexists(t):
                        os.unlink(t)
                except OSError as error:
                    problems.append(f"the temporary {quoted(t)} could not be removed ({error.strerror})")
            if staging is not None and not keep_staging and os.path.lexists(staging):
                try:
                    remove_tree(staging)
                except OSError as error:
                    problems.append(f"the staging folder {quoted(staging)} could not be removed ({error.strerror}), so the next install refuses until it is")
            os.close(lock)
            # What the clean-up could not do is said after the outcome, never in its place.
            if problems:
                if failure is None:
                    for problem in problems:
                        try:
                            say(f"   afterwards: {problem}")
                        except OSError:
                            # The install stands whole; an output closed early does not
                            # make it a refusal.
                            pass
                elif isinstance(failure, Refused):
                    failure.args = (f"{failure.args[0]}; afterwards " + "; ".join(problems),)
                else:
                    failure.add_note("afterwards " + "; ".join(problems))
        finally:
            # Let go whatever the clean-up meets, so no caller returns with the
            # window's signals still held unasked.
            if held is not None and release:
                signal.pthread_sigmask(signal.SIG_SETMASK, held)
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
    # The signals the install holds from its swap are let go here, once the outcome
    # is said: a held SIGTERM ends the process after the line, not in its place.
    before = signal.pthread_sigmask(signal.SIG_BLOCK, set())
    try:
        try:
            sha = install(prefix, tar, tar_sha256, manifest_file, manifest_sha256, owner=0, release=False)
        except Refused as refusal:
            print(f"REFUSED: {refusal}", file=sys.stderr)
            return 1
        except OSError as error:
            # A step the box refuses (a full drive, a read error) refuses the
            # install the same way, after the same clean-up.
            print(f"REFUSED: {os_error_text(error)}", file=sys.stderr)
            return 1
        print(f"installed shell-con's interpreter tree {sha} under {quoted(prefix)}")
        return 0
    finally:
        signal.pthread_sigmask(signal.SIG_SETMASK, before)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
