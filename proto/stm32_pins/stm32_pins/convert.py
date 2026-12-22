"""Turns the chips of stm32-data-generated into the text of stm32_pins.txt."""

import json
import re
from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path

from stm32_pins.roles import Roles, dedicated_role

GPIO = re.compile(r"P[A-Z]\d+(_C)?")
# What separates the words of the format
RESERVED = re.compile(r"[\s:.=@]")
# Two chips share a pin table only when this many of their GPIOs are the same, so that a few pins of a small package
# do not tie unrelated chips together
COMMON_MIN = 8

# Peripheral, signal and alternate function number
type Signal = tuple[str, str, int | None]
# The signals of each GPIO, and what it does at reset (`BOOT0`)
type Pins = dict[str, frozenset[Signal | str]]
# Positions of a package with the GPIOs they carry, or what a dedicated pin does at reset
type Layout = tuple[tuple[str, tuple[str, ...]], ...]


@dataclass
class Package:
    name: str
    case: str
    layout: Layout


@dataclass
class Chip:
    name: str
    family: str
    packages: list[Package]
    pins: Pins


@dataclass
class Table:
    pins: Pins
    chips: list[Chip] = field(default_factory=list)


def natural(text: str) -> list[tuple[int, int, str]]:
    """Sort key: PA2 before PA10"""
    return [(0, int(t), "") if t.isdigit() else (1, 0, t) for t in re.findall(r"\d+|\D+", text)]


def word(text: str) -> str:
    if not text or RESERVED.search(text):
        raise ValueError(f"{text!r} does not fit the format")
    return text


def read_layout(family: str, pins: list[dict]) -> Layout:
    positions: dict[str, set[str]] = defaultdict(set)
    for pin in pins:
        words = {s if GPIO.fullmatch(s) else dedicated_role(family, s) for s in pin["signals"]} - {None}
        if words:
            positions[word(pin["position"])].update(words)
    return tuple((p, tuple(sorted(positions[p], key=natural))) for p in sorted(positions, key=natural))


def read_chip(chip: dict, roles: dict[str, Roles]) -> Chip:
    """A chip of the source; `roles` has what the GPIOs do at reset, by part number"""
    packages: dict[str, Package] = {}
    for p in chip["packages"]:
        package = Package(word(p["name"]), word(p["package"].replace(" ", "_")), read_layout(chip["family"], p["pins"]))
        if packages.setdefault(package.name, package) != package:
            raise ValueError(f"{package.name} is listed with two pinouts")
    signals: dict[str, set[Signal | str]] = defaultdict(set)
    for package in packages.values():
        for gpio in {w for _, words in package.layout for w in words if GPIO.fullmatch(w)}:
            signals[gpio] |= roles.get(package.name, {}).get(gpio, set())
    # The debug port of a Cortex-M0 or M0+ is SWD only (RM0503 rev 4 section 38.3), whatever the pin database lists
    if all(core["name"] in ("cm0", "cm0p") for core in chip["cores"]):
        for functions in signals.values():
            functions -= {"JTDI", "JTDO", "JTRST"}
    for core in chip["cores"]:
        for peripheral in core["peripherals"]:
            for pin in peripheral.get("pins", []):
                signal = (word(peripheral["name"]), word(pin["signal"]), pin.get("af"))
                signals[word(pin["pin"])].add(signal)
    pins = {gpio: frozenset(s) for gpio, s in signals.items()}
    return Chip(chip["name"], word(chip["family"]), list(packages.values()), pins)


def read_chips(source: Path, roles: dict[str, Roles]) -> list[Chip]:
    files = sorted((source / "data" / "chips").glob("*.json"))
    if not files:
        raise FileNotFoundError(f"no data/chips/*.json in {source}")
    return [read_chip(json.loads(f.read_text(encoding="utf-8")), roles) for f in files]


def share_tables(chips: list[Chip]) -> list[Table]:
    """The pin tables of one family, the largest chips first so that the smaller ones join them"""
    tables: list[Table] = []
    for chip in sorted(chips, key=lambda c: (-len(c.pins), c.name)):
        best: tuple[int, Table] | None = None
        for table in tables:
            common = table.pins.keys() & chip.pins.keys()
            fits = len(common) >= COMMON_MIN and all(table.pins[g] == chip.pins[g] for g in common)
            if fits and (best is None or len(common) > best[0]):
                best = (len(common), table)
        table = best[1] if best else Table({})
        if best is None:
            tables.append(table)
        table.pins.update(chip.pins)
        table.chips.append(chip)
    return sorted(tables, key=lambda t: min(c.name for c in t.chips))


def ranges(numbers: list[int]) -> str:
    """1-4,7"""
    runs: list[list[int]] = []
    for n in sorted(numbers):
        if runs and runs[-1][1] == n - 1:
            runs[-1][1] = n
        else:
            runs.append([n, n])
    return ",".join(str(a) if a == b else f"{a}-{b}" for a, b in runs)


def signal_text(signal: Signal | str) -> str:
    if isinstance(signal, str):
        return signal
    peripheral, name, af = signal
    return f"{peripheral}.{name}" + ("" if af is None else f":{af}")


def family_lines(family: str, chips: list[Chip]) -> list[str]:
    lines = [f"family {family}"]
    tables = share_tables(chips)
    pinouts: dict[tuple[str, Layout], set[str]] = defaultdict(set)
    variants: dict[tuple[str, frozenset[Signal | str]], list[int]] = defaultdict(list)
    for number, table in enumerate(tables, start=1):
        for chip in table.chips:
            for p in chip.packages:
                pinouts[p.case, p.layout].add(f"{p.name}@{number}")
        for gpio, signals in table.pins.items():
            variants[gpio, signals].append(number)
    for (case, layout), names in sorted(pinouts.items(), key=lambda i: min(i[1])):
        positions = " ".join(f"{p}:{'+'.join(gpios)}" for p, gpios in layout)
        lines.append(f"package {case} {' '.join(sorted(names))} = {positions}")
    # Each variant of a GPIO is in tables of its own, so the numbers order them
    for (gpio, signals), numbers in sorted(variants.items(), key=lambda v: (natural(v[0][0]), v[1])):
        texts = sorted((signal_text(s) for s in signals), key=natural)
        lines.append(" ".join(["pin", gpio, ranges(numbers), *texts]))
    return lines


def convert(chips: list[Chip], commit: str, database_commit: str) -> str:
    families: dict[str, list[Chip]] = defaultdict(list)
    for chip in chips:
        families[chip.family].append(chip)
    lines = [
        "# What each STM32 pin can do (NET-12). Written by proto/stm32_pins, never by hand; its README has the format.",
        "# Source: https://github.com/embassy-rs/stm32-data-generated",
        f"# Commit: {word(commit)}",
        "# Generated there from https://github.com/embassy-rs/stm32-data, licensed MIT OR Apache-2.0,",
        "# Copyright (c) Embassy project contributors; the pins come from ST's STM32CubeMX database.",
        "# What a GPIO does at reset: https://github.com/STMicroelectronics/STM32_open_pin_data, licensed BSD-3-Clause,",
        "# Copyright (c) 2020 STMicroelectronics",
        f"# Commit: {word(database_commit)}",
    ]
    for family in sorted(families):
        lines += family_lines(family, families[family])
    return "\n".join(lines) + "\n"
