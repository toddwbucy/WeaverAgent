#!/usr/bin/python3 -I
# Target: the WeaverTools appliance made from Fedora 45, and its making on our build VM,
# and nothing else. /root and /home are real folders, and the config adopt writes is
# ours. A machine that is not that is refused, never handled (deploy/appliance/README.md).
#
"""read-net.py ROUTES < ADDRS: this machine's network cards, as the network step shows them.

ADDRS is what `ip -j addr show` printed, on standard input. ROUTES is what
`ip -j route show default` printed, as the one argument. Writes one line a fact, the
fields split by a tab:

    card     NAME  HARDWARE-ADDRESS  up|down
    addr     CARD  ADDRESS/PREFIX
    default  ADDRESS/PREFIX  GATEWAY  route|first

Cards come in the kernel's order, every card but the loopback. Under each card, each
address of global scope, but those flagged temporary, deprecated, tentative or dadfailed:
they change, or are not yet usable. The default is the address the default route leaves
from (its prefsrc, else the first IPv4 address of its card, else that card's first
address), marked route. With no default route, or one whose card has no address, it is
the first IPv4 address listed, else the first address, marked first. With no address at
all, no default line is written. A value outside its grammar fails the reading (exit 1),
so no stray text reaches the console.

Two more modes serve the check before the pairing's call:

    read-net.py hosts 4|6 < LINES   what `getent ahostsv4|ahostsv6 NAME` printed: each
                                    address once, in its order, one a line
    read-net.py route < JSON        what `ip -j route get ADDRESS from SOURCE` printed:
                                    the card the way leaves by, and local where the
                                    address is this machine's own, else unicast
"""
import ipaddress, json, re, sys

NAME = re.compile(r"^[A-Za-z0-9_.:@-]{1,15}$")
HW = re.compile(r"^[0-9a-f]{2}(:[0-9a-f]{2}){1,31}$")
SKIP = ("temporary", "deprecated", "tentative", "dadfailed")


def fail(why):
    sys.stderr.write("read-net: %s\n" % why)
    sys.exit(1)


def hosts(family):
    seen = []
    for line in sys.stdin.read().splitlines():
        f = line.split()
        if not f:
            continue
        try:
            a = ipaddress.ip_address(f[0])
        except ValueError:
            fail("an address is outside its grammar")
        if a.version != family:
            fail("an address of the other family")
        if a.compressed not in seen:
            seen.append(a.compressed)
    sys.stdout.write("".join(a + "\n" for a in seen))


def route():
    try:
        r = json.loads(sys.stdin.read())
    except ValueError as e:
        fail("not JSON: %s" % e)
    if not isinstance(r, list) or len(r) != 1 or not isinstance(r[0], dict):
        fail("not one route")
    dev = r[0].get("dev")
    if not isinstance(dev, str) or not NAME.match(dev):
        fail("a card's name is outside its grammar")
    sys.stdout.write("%s\t%s\n" % (dev, "local" if r[0].get("type") == "local" else "unicast"))


def main():
    if sys.argv[1:2] == ["hosts"] and len(sys.argv) == 3 and sys.argv[2] in ("4", "6"):
        return hosts(int(sys.argv[2]))
    if sys.argv[1:] == ["route"]:
        return route()
    if len(sys.argv) != 2:
        fail("usage: read-net.py ROUTES < ADDRS")
    try:
        links = json.loads(sys.stdin.read() or "[]")
        routes = json.loads(sys.argv[1] or "[]")
    except ValueError as e:
        fail("not JSON: %s" % e)
    if not isinstance(links, list) or not isinstance(routes, list):
        fail("not a list")
    out, addrs = [], []  # addrs: (card, "address/prefix", family, up)
    for link in links:
        if not isinstance(link, dict) or link.get("link_type") == "loopback":
            continue
        name = link.get("ifname")
        if not isinstance(name, str) or not NAME.match(name):
            fail("a card's name is outside its grammar")
        hw = link.get("address")
        hw = hw.lower() if isinstance(hw, str) and HW.match(hw.lower()) else "-"
        # Up is the survey's up and the console's, UP alone (weaver-survey, address-issue).
        up = link.get("operstate") == "UP"
        out.append("card\t%s\t%s\t%s" % (name, hw, "up" if up else "down"))
        for a in link.get("addr_info") or []:
            if not isinstance(a, dict) or a.get("scope") != "global" or any(a.get(k) for k in SKIP):
                continue
            if a.get("family") not in ("inet", "inet6"):
                continue
            try:
                iface = ipaddress.ip_interface("%s/%s" % (a.get("local"), int(a.get("prefixlen"))))
            except (ValueError, TypeError):
                fail("an address is outside its grammar")
            text = "%s/%d" % (iface.ip.compressed, iface.network.prefixlen)
            addrs.append((name, text, iface.version, up))
            out.append("addr\t%s\t%s" % (name, text))
    default = None
    for r in routes:
        if not isinstance(r, dict) or r.get("dst") != "default":
            continue
        gw, dev, src = r.get("gateway"), r.get("dev"), r.get("prefsrc")
        try:
            gw = ipaddress.ip_address(gw).compressed
        except ValueError:
            continue
        mine = [a for a in addrs if a[0] == dev]
        pick = [a for a in mine if src and a[1].split("/")[0] == src]
        pick = pick or [a for a in mine if a[2] == 4] or mine
        if pick:
            default = (pick[0][1], gw, "route")
        break
    if default is None and addrs:
        pick = [a for a in addrs if a[2] == 4] or addrs
        default = (pick[0][1], "-", "first")
    if default:
        out.append("default\t%s\t%s\t%s" % default)
    sys.stdout.write("".join(line + "\n" for line in out))


main()
