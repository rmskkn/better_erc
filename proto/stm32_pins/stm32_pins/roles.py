"""What STM32 pins do at reset, from the MCU files of ST's STM32_open_pin_data."""

import re
import xml.etree.ElementTree as ET
from collections import defaultdict
from pathlib import Path

NAMESPACE = "{http://dummy.com}"
GPIO = re.compile(r"P[A-Z]\d+(_C)?")
SHARED = re.compile(r"NRST|BOOT0")
CHOICES = re.compile(r"\(([^)]*)\)")

# The roles by the source's names, without the SYS_ or DEBUG_ in front of a signal
NAMES = {
    "NRST": "NRST",
    "NRST (NRST)": "NRST",
    "NRST(PB11)": "NRST",
    "RSTN": "NRST",
    "BOOT0": "BOOT0",
    "SWDIO": "SWDIO",
    "JTMS-SWDIO": "SWDIO",
    "SWCLK": "SWCLK",
    "JTCK-SWCLK": "SWCLK",
    "JTDI": "JTDI",
    "JTDO": "JTDO",
    "JTDO-SWO": "JTDO",
    "JTDO-TRACESWO": "JTDO",
    "JTRST": "JTRST",
    "NJTRST": "JTRST",
}

# Several boot pins choose the boot source together: one of them high is no wrong mode
BOOT_COMBINED = {"STM32MP1", "STM32MP2", "STM32N6"}

# Whether a chip as delivered reads a BOOT0 pin that is a GPIO too, by the production value of its option bytes
BOOT0_READ = {
    "STM32C0": False,  # RM0490 rev 6 section 4.7.6: NBOOT_SEL = 1
    "STM32F0": True,  # RM0091 rev 10 section 4.1.1: BOOT_SEL = 1 of 0x00FF 55AA
    "STM32G0": False,  # RM0444 rev 6 table 17 and section 3.7.8: nBOOT_SEL = 1
    "STM32G4": True,  # RM0440 rev 9, FLASH_OPTR: nSWBOOT0 = 1 of 0xFFEF F8AA
    "STM32L0": True,  # RM0377 rev 10, FLASH_OPTR: nBOOT_SEL = 0 of 0x8070 00AA
    "STM32L4": True,  # RM0394 rev 5, FLASH_OPTR: nSWBOOT0 = 1 of 0xFFEF F8AA
    "STM32L4+": True,  # RM0432 rev 9, FLASH_OPTR: nSWBOOT0 = 1 of 0xFFEF F8AA
    "STM32L5": True,  # RM0438 rev 8, FLASH_OPTR: nSWBOOT0 = 1 of 0x7FEF F8AA
    "STM32U0": False,  # RM0503 rev 4, option bytes: NBOOT_SEL = 1
    "STM32U3": True,  # RM0487 rev 3, FLASH_OPTR: NSWBOOT0 = 1 of 0x1FEF F0AA
    "STM32U5": True,  # RM0456 rev 7, FLASH_OPTR: NSWBOOT0 = 1 of 0x1FEF F8AA
    "STM32WB": True,  # RM0434 rev 16, FLASH_OPTR: nSWBOOT0 = 1 of 0b001x 1101 1xxx...
    "STM32WL": True,  # RM0453 rev 6 section 4.10.8: nSWBOOT0 = 1 of 0x3FFF F0AA
}
# RM0493 rev 7 gives no production value, so the BOOT0 pin of these has no role
BOOT0_UNKNOWN = {"STM32WBA"}

# What the GPIOs of a part number do at reset
type Roles = dict[str, set[str]]


def dedicated_role(family: str, name: str) -> str | None:
    """The role of a pin that is no GPIO, by its name"""
    role = NAMES.get(name)
    return None if role == "BOOT0" and family in BOOT_COMBINED else role


def shared_roles(family: str, name: str) -> set[str]:
    """The roles in the name of a GPIO: `PF2-NRST`, `PA14-BOOT0`"""
    roles = set(SHARED.findall(name))
    if "BOOT0" in roles:
        roles.remove("BOOT0")
        if family in BOOT0_READ:
            roles.add("BOOT0" if BOOT0_READ[family] else "BOOT0-IGNORED")
        elif family not in BOOT_COMBINED | BOOT0_UNKNOWN:
            raise ValueError(f"{family} {name}: add whether the option bytes as delivered read the pin")
    return roles


def part_numbers(name: str) -> list[str]:
    """`STM32G0B1C(B-C-E)Tx` names three part numbers"""
    choices = CHOICES.search(name)
    if choices is None:
        return [name]
    texts = [name[: choices.start()] + c + name[choices.end() :] for c in choices[1].split("-")]
    return [number for text in texts for number in part_numbers(text)]


def read_mcu(root: ET.Element) -> Roles:
    """What the GPIOs of one MCU file do at reset"""
    roles: Roles = defaultdict(set)
    for pin in root.iter(f"{NAMESPACE}Pin"):
        gpio = GPIO.match(pin.get("Name", ""))
        if gpio is None:
            continue
        found = shared_roles(root.get("Family", ""), pin.get("Name", ""))
        for signal in pin.iter(f"{NAMESPACE}Signal"):
            block, _, name = signal.get("Name", "").partition("_")
            if block in ("SYS", "DEBUG") and name in NAMES:
                found.add(NAMES[name])
        if found:
            roles[gpio[0]] |= found
    return dict(roles)


def read_roles(database: Path) -> dict[str, Roles]:
    """What the GPIOs do at reset, by part number"""
    files = sorted((database / "mcu").glob("STM32*.xml"))
    if not files:
        raise FileNotFoundError(f"no mcu/STM32*.xml in {database}")
    out: dict[str, Roles] = {}
    for file in files:
        root = ET.parse(file).getroot()
        roles = read_mcu(root)
        for number in part_numbers(root.get("RefName", "")):
            if out.setdefault(number, roles) != roles:
                raise ValueError(f"{number} is listed with two sets of reset functions")
    return out
