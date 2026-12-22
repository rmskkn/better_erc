import pytest

from stm32_pins.convert import convert, ranges, read_chip, share_tables

PORT = [f"PA{i}" for i in range(9)]


def chip(name, positions, signals, family="STM32T0", roles=None, core="cm4"):
    """A chip as the source writes it: GPIOs by position, (pin, peripheral, signal, af) tuples, roles by GPIO"""
    peripherals = {}
    for pin, peripheral, signal, af in signals:
        entry = {"pin": pin, "signal": signal}
        if af is not None:
            entry["af"] = af
        peripherals.setdefault(peripheral, {"name": peripheral, "pins": []})["pins"].append(entry)
    pins = [{"position": str(p), "signals": s} for p, s in positions]
    return read_chip(
        {
            "name": name,
            "family": family,
            "packages": [{"name": f"{name}Tx", "package": "LQFP32", "pins": pins}],
            "cores": [{"name": core, "peripherals": [*peripherals.values(), {"name": "CRC"}]}],
        },
        {f"{name}Tx": roles or {}},
    )


def test_ranges():
    assert ranges([1]) == "1"
    assert ranges([7, 1, 2, 3, 9, 10]) == "1-3,7,9-10"


def test_text():
    positions = [(10, ["PA2"]), (2, ["PA1"]), (3, ["VDD"]), (4, ["PA10", "PA9", "UCPD1_DBCC1"])]
    c = chip("STM32T0AB", positions, [("PA2", "USART1", "TX", 7), ("PA2", "ADC1", "IN2", None)])
    lines = [line for line in convert([c], "abc123", "def456").splitlines() if not line.startswith("#")]
    assert lines == [
        "family STM32T0",
        "package LQFP32 STM32T0ABTx@1 = 2:PA1 4:PA9+PA10 10:PA2",
        "pin PA1 1",
        "pin PA2 1 ADC1.IN2 USART1.TX:7",
        "pin PA9 1",
        "pin PA10 1",
    ]


def test_roles_at_reset():
    positions = [(1, ["PA13"]), (2, ["PF2"]), (3, ["NRST"]), (4, ["PA15"])]
    roles = {"PA13": {"SWDIO"}, "PF2": {"NRST"}, "PA15": {"JTDI"}}

    def lines(core):
        c = chip("STM32T0AB", positions, [("PF2", "RCC", "MCO", 0)], roles=roles, core=core)
        return [line for line in convert([c], "abc123", "def456").splitlines() if not line.startswith("#")]

    assert lines("cm4") == [
        "family STM32T0",
        "package LQFP32 STM32T0ABTx@1 = 1:PA13 2:PF2 3:NRST 4:PA15",
        "pin PA13 1 SWDIO",
        "pin PA15 1 JTDI",
        "pin PF2 1 NRST RCC.MCO:0",
    ]
    # A Cortex-M0+ has no JTAG
    assert "pin PA15 1" in lines("cm0p")


def test_chips_with_equal_pins_share_a_table():
    layout = [(i, [p]) for i, p in enumerate(PORT)]
    uart = ("PA0", "USART1", "TX", 7)
    large = chip("STM32T0AC", [*layout, (20, ["PB0"])], [uart, ("PB0", "USART2", "RX", 1)])
    small = chip("STM32T0AB", layout, [uart])
    other = chip("STM32T0BB", layout, [("PA0", "USART1", "TX", 1)])
    tables = share_tables([other, small, large])
    assert [[c.name for c in t.chips] for t in tables] == [["STM32T0AC", "STM32T0AB"], ["STM32T0BB"]]
    text = convert([other, small, large], "abc123", "def456")
    assert "\npin PA0 1 USART1.TX:7\npin PA0 2 USART1.TX:1\npin PA1 1-2\n" in text


def test_the_order_of_the_source_does_not_matter():
    layout = [(i, [p]) for i, p in enumerate(PORT)]
    chips = [chip(f"STM32T0A{c}", layout, [("PA0", "TIM1", f"CH{n}", 1)]) for n, c in enumerate("BCDE", start=1)]
    assert convert(chips, "abc123", "def456") == convert(chips[::-1], "abc123", "def456")


def test_a_name_the_format_cannot_hold_is_refused():
    with pytest.raises(ValueError, match="does not fit the format"):
        chip("STM32T0AB", [(1, ["PA0"])], [("PA0", "USART1", "TX RX", 7)])
