"""The priority cascade as data, and the relations that tie each satellite part to an anchor pin.

A relation names the rule, the anchor, the pin it serves and the pulls and pushes its placement cost is made of.
Each satellite keeps the strongest relation it has: lowest rank first, then the rule's order, then strength.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field

from .model import Board, Pad, Part, parse_value


@dataclass(frozen=True)
class Rule:
    key: str
    rank: int
    order: int
    max_dist: float
    text: str


RULES = {
    r.key: r
    for r in [
        Rule("anchor", 1, 0, 0.0, "anchor"),
        Rule("sw_inductor", 2, 0, 2.0, "switcher inductor at SW"),
        Rule("sw_input", 2, 1, 2.0, "switcher input cap"),
        Rule("sw_bootstrap", 2, 2, 2.0, "switcher bootstrap cap"),
        Rule("sw_output", 2, 3, 3.0, "switcher output cap at the inductor"),
        Rule("sw_feedback", 2, 4, 3.0, "switcher feedback divider"),
        Rule("decoupling", 3, 0, 2.0, "decoupling"),
        Rule("crystal", 4, 0, 3.0, "crystal at the oscillator pins"),
        Rule("load_cap", 4, 1, 2.0, "crystal load cap"),
        Rule("esd", 5, 0, 3.0, "ESD/TVS at the connector pin"),
        Rule("series", 6, 0, 3.0, "series part at the driving pin"),
        Rule("pull", 6, 1, 4.0, "pull at its pin"),
        Rule("pin_part", 6, 2, 4.0, "part on a pin's own net"),
        Rule("attached", 7, 0, 5.0, "attached to a cluster part"),
        Rule("rest", 7, 1, 10.0, "rest, short wires"),
    ]
}

OWN_CIRCUIT = {"sw_inductor", "sw_input", "sw_bootstrap", "sw_output", "sw_feedback", "crystal", "load_cap"}
"""Rules whose parts belong to a switcher or crystal: such a part takes no other rule, decoupling included."""

PinRef = tuple[str, str]
"""A pad by (part reference, pad number)."""


@dataclass
class Pull:
    """Draws a pad of the placed part towards a target pad, `weight` per millimetre."""

    pad: str
    target: PinRef
    weight: float = 1.0


@dataclass
class Relation:
    ref: str
    rule: Rule
    anchor: str
    target: PinRef
    pulls: list[Pull]
    pushes: list[Pull] = field(default_factory=list)
    mating_side: str | None = None
    strength: float = 0.0

    def key(self) -> tuple:
        return (self.rule.rank, self.rule.order, -self.strength)

    def explain(self) -> str:
        t = f"{self.target[0]}.{self.target[1]}"
        return f"{self.ref} at {t}: {self.rule.text}, rank {self.rule.rank}"


ANCHOR_STRENGTH = {"U": 5, "IC": 5, "M": 5, "J": 4, "P": 4, "CN": 4, "K": 3, "Q": 2, "T": 2}
PASSIVE = {"R", "C", "L", "FB", "D", "Y", "X", "RN", "TP", "LD", "LED", "F", "NT", "TH", "BZ", "SW", "H", "V", "FID"}

GROUND = re.compile(r"^(A|D|P|S)?GND|^VSS|^0V$|GND$", re.IGNORECASE)
CHASSIS = re.compile(r"CHASSIS|^PE$|EARTH|SHIELD", re.IGNORECASE)
POWER = re.compile(
    r"^[+-]|^V(CC|DD|BUS|IN|BAT|SYS|REF|IO|DDA|DDIO|PP|CORE|OUT|BUCK|PHY)|VCC|VDD|^[0-9]+V[0-9]*|_V[0-9]|PWR$",
    re.IGNORECASE,
)
SW_PIN = re.compile(r"^(SW|LX|PH|SW[0-9]|LX[0-9])$", re.IGNORECASE)
BST_PIN = re.compile(r"^(BST|BOOT|CB|BS|CBOOT|BOOTSTRAP)$", re.IGNORECASE)
VIN_PIN = re.compile(r"^(VIN|PVIN|IN|VIN[0-9]|PVIN[0-9]|VCC)$", re.IGNORECASE)
FB_PIN = re.compile(r"^(FB|VFB|FB[0-9]|VOS|VSENSE)$", re.IGNORECASE)
XTAL_PIN = re.compile(r"XTAL|OSC|^X[0-9]$|^XI|^XO|CLKIN", re.IGNORECASE)
ESD_TEXT = re.compile(r"TVS|ESD|USBLC|PESD|TPD[0-9]|SMF|SMAJ|SMBJ|PRTR|SP05|RCLAMP|ESDA|D_TVS", re.IGNORECASE)
DRIVER_TYPES = {"output", "bidirectional", "tri_state", "power_out", "open_collector", "open_emitter"}


def leaf(net: str) -> str:
    return net.rsplit("/", 1)[-1]


def tokens(name: str) -> list[str]:
    return [t for t in re.split(r"[/,]", name.upper()) if t]


def pin_is(pad: Pad, pattern: re.Pattern) -> bool:
    return any(pattern.search(t) for t in tokens(pad.name))


class Netlist:
    """Net lookups and part classes the cascade works from."""

    def __init__(self, board: Board):
        self.board = board
        self.nets = board.nets()
        self.free = {r: p for r, p in board.parts.items() if not p.locked}
        self.anchors = {r for r, p in self.free.items() if anchor_strength(p) > 0}

    def ground(self, net: str | None) -> bool:
        return bool(net) and bool(GROUND.search(leaf(net))) and not CHASSIS.search(leaf(net))

    def chassis(self, net: str | None) -> bool:
        return bool(net) and bool(CHASSIS.search(leaf(net)))

    def power(self, net: str | None) -> bool:
        if not net or self.ground(net) or self.chassis(net):
            return False
        if POWER.search(leaf(net)):
            return True
        return any(
            self.board.parts[r].pad(n).ptype in ("power_in", "power_out")
            for r, n in self.nets[net]
            if r in self.anchors
        )

    def anchor_pins(self, net: str, exclude: str | None = None) -> list[PinRef]:
        return [(r, n) for r, n in self.nets.get(net, []) if r in self.anchors and r != exclude]

    def degree(self, net: str) -> int:
        return len(self.nets.get(net, []))

    def pins_named(self, ref: str, pattern: re.Pattern) -> list[Pad]:
        return [p for p in self.board.parts[ref].pads if p.net and pin_is(p, pattern)]

    def ground_pins(self, ref: str) -> list[Pad]:
        """Ground pads, leaving out inputs strapped to ground when the part has real ground pins."""
        pads = [p for p in self.board.parts[ref].pads if self.ground(p.net)]
        real = [p for p in pads if p.ptype not in ("input", "bidirectional", "output")]
        return real or pads


def anchor_strength(part: Part) -> int:
    if part.locked or not any(p.net for p in part.pads) or is_esd(part):
        return 0
    s = ANCHOR_STRENGTH.get(part.prefix, 0)
    if s == 0 and part.prefix not in PASSIVE and len([p for p in part.pads if p.net]) >= 5:
        s = 3
    return s


def ref_number(ref: str) -> int:
    m = re.search(r"([0-9]+)$", ref)
    return int(m.group(1)) if m else 0


def affinity(nl: Netlist, part: Part, anchor: str) -> float:
    """How strongly a satellite belongs to an anchor beyond the netlist: same sheet, same Block field, near numbers."""
    a = nl.board.parts[anchor]
    s = 0.0
    if a.sheet == part.sheet:
        s += 4.0
    if part.fields.get("Block") and part.fields.get("Block") == a.fields.get("Block"):
        s += 2.0
    s += anchor_strength(a) * 0.2
    s -= min(abs(ref_number(part.ref) - ref_number(anchor)), 100) / 100.0
    return s


def nearest_pin(nl: Netlist, ref: str, pads: list[Pad], to: Pad) -> Pad | None:
    """The pad among `pads` nearest to `to` in the part's own frame."""
    if not pads:
        return None
    return min(pads, key=lambda p: (p.x - to.x) ** 2 + (p.y - to.y) ** 2)


def two_pad(part: Part) -> tuple[Pad, Pad] | None:
    pads = [p for p in part.pads if p.net]
    if len(part.pads) == 2 and len(pads) == 2:
        return pads[0], pads[1]
    return None


def is_cap(part: Part) -> bool:
    return part.prefix == "C"


def is_resistor(part: Part) -> bool:
    return part.prefix in ("R", "RN")


def is_crystal(part: Part) -> bool:
    return part.prefix in ("Y", "X") or bool(re.search(r"Crystal|Oscillator|Resonator", part.footprint))


def is_esd(part: Part) -> bool:
    """A diode, or an IC whose value, footprint or description names a TVS or ESD part.

    `Cascade.esd` also wants a pad on ground or chassis, which keeps plain diodes on signal nets out.
    """
    if part.prefix in ("D", "TVS"):
        return True
    text = " ".join([part.value, part.footprint, part.fields.get("Description", "")])
    return part.prefix == "U" and bool(ESD_TEXT.search(text))


class Cascade:
    """Finds every candidate relation of every satellite and keeps the strongest."""

    def __init__(self, board: Board):
        self.nl = Netlist(board)
        self.cands: dict[str, list[Relation]] = {}
        self.crystal_of: dict[str, str] = {}
        self.switchers = [a for a in sorted(self.nl.anchors) if self.nl.pins_named(a, SW_PIN)]

    def add(self, rel: Relation) -> None:
        self.cands.setdefault(rel.ref, []).append(rel)

    def run(self) -> dict[str, Relation]:
        nl = self.nl
        sats = [r for r in sorted(nl.free) if r not in nl.anchors]
        for ref in sats:
            if is_crystal(nl.board.parts[ref]):
                self.crystal(ref)
        for a in self.switchers:
            self.switcher(a)
        for ref in sats:
            part = nl.board.parts[ref]
            if any(r.rule.key in OWN_CIRCUIT for r in self.cands.get(ref, [])):
                continue
            if is_cap(part):
                self.load_cap(part)
            if is_esd(part):
                self.esd(part)
            self.pin_relations(part)
        self.decoupling([r for r in sats if is_cap(nl.board.parts[r])])
        return {ref: min(rels, key=Relation.key) for ref, rels in self.cands.items()}

    def crystal(self, ref: str) -> None:
        nl = self.nl
        part = nl.board.parts[ref]
        by_anchor: dict[str, list[Pull]] = {}
        for p in part.pads:
            if not p.net or nl.ground(p.net) or nl.power(p.net):
                continue
            for a, n in nl.anchor_pins(p.net):
                by_anchor.setdefault(a, []).append(Pull(p.number, (a, n), 1.0))
        for a, pulls in by_anchor.items():
            xtal = any(pin_is(nl.board.parts[a].pad(pl.target[1]), XTAL_PIN) for pl in pulls)
            s = len(pulls) + (3.0 if xtal else 0.0) + affinity(nl, part, a)
            self.add(Relation(ref, RULES["crystal"], a, pulls[0].target, pulls, strength=s))
            self.crystal_of[ref] = a

    def load_cap(self, part: Part) -> None:
        nl = self.nl
        pads = two_pad(part)
        if not pads:
            return
        for sig, gnd in (pads, pads[::-1]):
            if not nl.ground(gnd.net):
                continue
            for y, n in nl.nets.get(sig.net, []):
                if y in self.crystal_of:
                    ypad = nl.board.parts[y].pad(n)
                    ygnd = nearest_pin(nl, y, nl.ground_pins(y), ypad)
                    pulls = [Pull(sig.number, (y, n), 1.0)]
                    if ygnd:
                        pulls.append(Pull(gnd.number, (y, ygnd.number), 0.3))
                    self.add(Relation(part.ref, RULES["load_cap"], self.crystal_of[y], (y, n), pulls, strength=2.0))

    def switcher(self, a: str) -> None:
        nl = self.nl
        ap = nl.board.parts[a]
        sw_pins = nl.pins_named(a, SW_PIN)
        sw_nets = {p.net for p in sw_pins}
        gnd_pins = nl.ground_pins(a)
        vin_pins = [p for p in nl.pins_named(a, VIN_PIN) if nl.power(p.net) and p.net not in sw_nets]
        bst_pins = nl.pins_named(a, BST_PIN)
        fb_pins = nl.pins_named(a, FB_PIN)
        sw = sw_pins[0]
        vouts: list[tuple[str, str, str]] = []
        for ref, _n in sorted({rn for net in sw_nets for rn in nl.nets[net]}):
            part = nl.board.parts[ref]
            pads = two_pad(part)
            if ref == a or ref not in nl.free or not pads:
                continue
            on_sw = [p for p in pads if p.net in sw_nets]
            other = [p for p in pads if p.net not in sw_nets]
            if part.prefix in ("L", "FB") and on_sw and other:
                self.add(
                    Relation(
                        ref,
                        RULES["sw_inductor"],
                        a,
                        (a, sw.number),
                        [Pull(on_sw[0].number, (a, sw.number), 1.0)],
                        strength=10,
                    )
                )
                vouts.append((ref, other[0].number, other[0].net))
            elif is_cap(part) and on_sw and other and bst_pins and other[0].net == bst_pins[0].net:
                pulls = [Pull(other[0].number, (a, bst_pins[0].number)), Pull(on_sw[0].number, (a, sw.number))]
                self.add(Relation(ref, RULES["sw_bootstrap"], a, (a, bst_pins[0].number), pulls, strength=10))
        for vin in vin_pins:
            g = nearest_pin(nl, a, gnd_pins, vin)
            for ref, n in nl.nets[vin.net]:
                part = nl.board.parts[ref]
                pads = two_pad(part)
                if not is_cap(part) or ref not in nl.free or not pads or part.sheet != ap.sheet:
                    continue
                cg = [p for p in pads if nl.ground(p.net)]
                if not cg:
                    continue
                pulls = [Pull(n, (a, vin.number), 1.0)]
                if g:
                    pulls.append(Pull(cg[0].number, (a, g.number), 1.0))
                self.add(
                    Relation(
                        ref,
                        RULES["sw_input"],
                        a,
                        (a, vin.number),
                        pulls,
                        strength=8 - (parse_value(part.value) or 0) * 1e3,
                    )
                )
        for lref, lpad, vout in vouts:
            for ref, n in nl.nets[vout]:
                part = nl.board.parts[ref]
                pads = two_pad(part)
                if not is_cap(part) or ref not in nl.free or not pads or part.sheet != ap.sheet:
                    continue
                cg = [p for p in pads if nl.ground(p.net)]
                if not cg:
                    continue
                g = nearest_pin(nl, a, gnd_pins, sw)
                pulls = [Pull(n, (lref, lpad), 1.0)]
                if g:
                    pulls.append(Pull(cg[0].number, (a, g.number), 0.5))
                self.add(Relation(ref, RULES["sw_output"], a, (lref, lpad), pulls, strength=6))
        pushes = [Pull("", (a, p.number), 2.0) for p in sw_pins] + [Pull("", (lr, ""), 2.0) for lr, _, _ in vouts]
        for fb in fb_pins:
            for ref, n in nl.nets[fb.net]:
                part = nl.board.parts[ref]
                if ref == a or ref not in nl.free or part.prefix not in ("R", "C"):
                    continue
                self.add(
                    Relation(
                        ref,
                        RULES["sw_feedback"],
                        a,
                        (a, fb.number),
                        [Pull(n, (a, fb.number), 1.0)],
                        pushes=pushes,
                        strength=5,
                    )
                )

    def esd(self, part: Part) -> None:
        nl = self.nl
        if not any(nl.ground(p.net) or nl.chassis(p.net) for p in part.pads):
            return
        by_conn: dict[str, list[Pull]] = {}
        for p in part.pads:
            if not p.net or nl.ground(p.net) or nl.chassis(p.net):
                continue
            for a, n in nl.anchor_pins(p.net):
                if nl.board.parts[a].prefix in ("J", "P", "CN"):
                    by_conn.setdefault(a, []).append(Pull(p.number, (a, n), 1.0))
        for a, pulls in by_conn.items():
            s = len(pulls) + affinity(nl, part, a)
            self.add(Relation(part.ref, RULES["esd"], a, pulls[0].target, pulls, mating_side=a, strength=s))

    def pin_relations(self, part: Part) -> None:
        """Series, pull and pin-net parts: any part with a pad on a net that reaches an anchor pin."""
        nl = self.nl
        pads = [p for p in part.pads if p.net]
        if not pads:
            return
        rails = [p for p in pads if nl.power(p.net) or nl.ground(p.net)]
        signals = [p for p in pads if p not in rails]
        by_anchor: dict[str, list[tuple[Pad, PinRef]]] = {}
        for p in signals:
            for a, n in nl.anchor_pins(p.net):
                by_anchor.setdefault(a, []).append((p, (a, n)))
        for a, hits in by_anchor.items():
            apart = nl.board.parts[a]
            best_pad, target = min(hits, key=lambda h: (nl.degree(h[0].net), h[1]))
            local = nl.degree(best_pad.net) <= 2
            pin = apart.pad(target[1])
            pulls = [Pull(p.number, t, 1.0) for p, t in hits]
            if len(pulls) > 8:
                pulls = pulls[:8]
            s = affinity(nl, part, a) + len(hits) * 0.5
            if is_resistor(part) and rails and signals:
                if pin.ptype in ("input", "open_collector", "open_emitter", "bidirectional"):
                    s += 1.0
                self.add(Relation(part.ref, RULES["pull"], a, target, pulls, strength=s))
            elif is_resistor(part) and local and not rails:
                if pin.ptype in DRIVER_TYPES:
                    s += 2.0
                self.add(Relation(part.ref, RULES["series"], a, target, pulls, strength=s))
            elif nl.degree(best_pad.net) <= 3:
                self.add(Relation(part.ref, RULES["pin_part"], a, target, pulls, strength=s))

    def decoupling(self, caps: list[str]) -> None:
        """Rail caps to the power pins they serve: smallest value first, spread over the pins of the best anchor."""
        nl = self.nl
        load: dict[PinRef, int] = {}
        items = []
        for ref in caps:
            part = nl.board.parts[ref]
            pads = two_pad(part)
            if not pads or any(r.rule.key in OWN_CIRCUIT for r in self.cands.get(ref, [])):
                continue
            for pw, g in (pads, pads[::-1]):
                if nl.power(pw.net) and nl.ground(g.net):
                    items.append((parse_value(part.value) or 1.0, ref, pw, g))
        items.sort(key=lambda t: (t[0], t[1]))
        for _, ref, pw, g in items:
            part = nl.board.parts[ref]
            anchors = {a for a, _ in nl.anchor_pins(pw.net)}
            if not anchors:
                continue

            def score(a: str, part: Part = part, pw: Pad = pw) -> float:
                pins = [(a, n) for r, n in nl.nets[pw.net] if r == a]
                used = sum(load.get(p, 0) for p in pins) / max(len(pins), 1)
                return affinity(nl, part, a) - 0.5 * used

            a = max(sorted(anchors), key=score)
            pins = [p for p in nl.board.parts[a].pads if p.net == pw.net]
            pins.sort(key=lambda p: (p.ptype != "power_in", load.get((a, p.number), 0)))
            pin = min(pins, key=lambda p: (load.get((a, p.number), 0), p.ptype != "power_in"))
            load[(a, pin.number)] = load.get((a, pin.number), 0) + 1
            pulls = [Pull(pw.number, (a, pin.number), 1.0)]
            gp = nearest_pin(nl, a, [p for p in nl.ground_pins(a) if p.net == g.net], pin)
            if gp:
                pulls.append(Pull(g.number, (a, gp.number), 0.5))
            self.add(Relation(ref, RULES["decoupling"], a, (a, pin.number), pulls, strength=score(a) + 1))
