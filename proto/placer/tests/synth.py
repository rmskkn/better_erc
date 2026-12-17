"""Synthetic boards built in code: a buck, an MCU with decoupling, a crystal, a connector with ESD."""

from __future__ import annotations

from placer.model import Board, Pad, Part

OUTLINE = (0.0, 0.0, 50.0, 40.0)


def two_pin(ref: str, value: str, a: str | None, b: str | None, size: str = "0402") -> Part:
    """A chip resistor, capacitor or inductor with pads 1 and 2 on the x axis."""
    pitch, pw, court = {
        "0402": (1.0, 0.6, (-0.95, -0.5, 0.95, 0.5)),
        "0805": (1.9, 1.1, (-1.7, -0.95, 1.7, 0.95)),
        "1210": (3.0, 1.4, (-2.4, -1.6, 2.4, 1.6)),
        "4040": (3.4, 1.6, (-2.3, -2.3, 2.3, 2.3)),
    }[size]
    pads = [Pad("1", "", "passive", a, -pitch / 2, 0, pw, pw), Pad("2", "", "passive", b, pitch / 2, 0, pw, pw)]
    return Part(ref, value, f"Passive:{size}", "/", pads, court)


def sot23_6(ref: str, value: str, pins: list[tuple[str, str, str | None]]) -> Part:
    """SOT-23-6: pins 1-3 on the left from the top, 4-6 on the right from the bottom; (name, type, net) each."""
    xy = [(-1.1, -0.95), (-1.1, 0.0), (-1.1, 0.95), (1.1, 0.95), (1.1, 0.0), (1.1, -0.95)]
    pads = [
        Pad(str(i + 1), n, t, net, x, y, 1.0, 0.6) for i, ((n, t, net), (x, y)) in enumerate(zip(pins, xy, strict=True))
    ]
    return Part(ref, value, "Package_TO_SOT_SMD:SOT-23-6", "/", pads, (-2.0, -1.8, 2.0, 1.8))


def qfn(
    ref: str,
    value: str,
    pins: dict[int, tuple[str, str, str | None]],
    n: int = 32,
    pitch: float = 0.5,
    ep: str | None = "GND",
) -> Part:
    """QFN with `n` pins, `n/4` a side, counter-clockwise from the top of the left side; unlisted pins unconnected."""
    side = n // 4
    half = (side - 1) * pitch / 2
    body = half + 1.0
    pads = []
    for i in range(n):
        s, k = divmod(i, side)
        off = -half + k * pitch
        x, y, w, h = [
            (-body, off, 0.8, 0.25),
            (off, body, 0.25, 0.8),
            (body, -off, 0.8, 0.25),
            (-off, -body, 0.25, 0.8),
        ][s]
        name, t, net = pins.get(i + 1, (f"P{i + 1}", "bidirectional", None))
        pads.append(Pad(str(i + 1), name, t, net, x, y, w, h))
    if ep:
        pads.append(Pad(str(n + 1), "EP", "power_in", ep, 0, 0, 2 * half, 2 * half))
    c = body + 0.75
    return Part(ref, value, f"Package_DFN_QFN:QFN-{n}", "/", pads, (-c, -c, c, c))


def board(*parts: Part) -> Board:
    return Board(parts={p.ref: p for p in parts}, outline=OUTLINE)


def buck() -> Board:
    """A buck regulator in SOT-23-6 with its inductor, input and output caps, bootstrap cap and feedback divider."""
    u = sot23_6(
        "U1",
        "TPS563201",
        [
            ("GND", "power_in", "GND"),
            ("SW", "power_out", "/SW"),
            ("VIN", "power_in", "+12V"),
            ("FB", "input", "/FB"),
            ("EN", "input", "+12V"),
            ("BST", "passive", "/BST"),
        ],
    )
    return board(
        u,
        two_pin("L1", "4u7", "/SW", "+5V", "4040"),
        two_pin("C1", "10uF", "+12V", "GND", "0805"),
        two_pin("C2", "22uF", "+5V", "GND", "0805"),
        two_pin("C3", "100nF", "/BST", "/SW"),
        two_pin("R1", "100k", "+5V", "/FB"),
        two_pin("R2", "22k", "/FB", "GND"),
    )


def mcu_pins() -> dict[int, tuple[str, str, str | None]]:
    pins: dict[int, tuple[str, str, str | None]] = {}
    for k in (1, 9, 17, 25):
        pins[k] = ("VDD", "power_in", "+3V3")
    pins[24] = ("VDDA", "power_in", "+3V3")
    pins[16] = ("VSS", "power_in", "GND")
    for k in range(2, 8):
        pins[k] = (f"PA{k}", "bidirectional", f"/IO{k}")
    return pins


def mcu() -> Board:
    """A QFN-32 MCU with four VDD pins, one VDDA pin and five 100 nF caps plus one 4.7 uF bulk cap on the rail."""
    caps = [two_pin(f"C{i}", "100nF", "+3V3", "GND") for i in range(1, 6)]
    return board(qfn("U1", "STM32G0", mcu_pins()), *caps, two_pin("C6", "4.7uF", "+3V3", "GND", "0805"))


def crystal() -> Board:
    """The MCU with a two-pin crystal on OSC_IN/OSC_OUT and its two load caps."""
    pins = mcu_pins()
    pins[10] = ("OSC_IN", "input", "/XI")
    pins[11] = ("OSC_OUT", "output", "/XO")
    return board(
        qfn("U1", "STM32G0", pins),
        two_pin("C1", "100nF", "+3V3", "GND"),
        two_pin("Y1", "8MHz", "/XI", "/XO", "1210"),
        two_pin("C7", "12pF", "/XI", "GND"),
        two_pin("C8", "12pF", "/XO", "GND"),
    )


def connector_esd() -> Board:
    """A USB connector, a TVS array on its data lines and VBUS, series resistors to the MCU's USB pins."""
    j = Part(
        "J1",
        "USB_B_Micro",
        "Connector_USB:USB_Micro-B",
        "/",
        [
            Pad("1", "VBUS", "power_out", "/VBUS", -1.3, -1.5, 0.4, 1.4),
            Pad("2", "D-", "bidirectional", "/USB_N", -0.65, -1.5, 0.4, 1.4),
            Pad("3", "D+", "bidirectional", "/USB_P", 0.0, -1.5, 0.4, 1.4),
            Pad("4", "ID", "passive", None, 0.65, -1.5, 0.4, 1.4),
            Pad("5", "GND", "power_out", "GND", 1.3, -1.5, 0.4, 1.4),
        ],
        (-4.0, -2.6, 4.0, 2.6),
    )
    pins = mcu_pins()
    pins[20] = ("USB_DM", "bidirectional", "/MCU_N")
    pins[21] = ("USB_DP", "bidirectional", "/MCU_P")
    d = sot23_6(
        "D1",
        "USBLC6-2SC6",
        [
            ("IO1", "passive", "/USB_N"),
            ("GND", "passive", "GND"),
            ("IO2", "passive", "/USB_P"),
            ("IO2", "passive", "/USB_P"),
            ("VBUS", "passive", "/VBUS"),
            ("IO1", "passive", "/USB_N"),
        ],
    )
    u = qfn("U1", "STM32G0", pins)
    u.x, u.y = 30.0, 20.0
    return board(
        j,
        d,
        u,
        two_pin("R1", "22R", "/USB_N", "/MCU_N"),
        two_pin("R2", "22R", "/USB_P", "/MCU_P"),
        two_pin("C1", "100nF", "+3V3", "GND"),
    )


def pulls() -> Board:
    """The MCU with a 0402 pull-up on each of its six IO pins on one side and a 0603 cap on its VDDA pin."""
    pulls = [two_pin(f"R{k}", "10k", f"/IO{k}", "+3V3") for k in range(2, 8)]
    return board(qfn("U1", "STM32G0", mcu_pins()), *pulls, two_pin("C1", "1uF", "+3V3", "GND", "0805"))
