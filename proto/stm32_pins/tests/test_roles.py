import xml.etree.ElementTree as ET

import pytest

from stm32_pins.roles import dedicated_role, part_numbers, read_mcu, shared_roles


def test_part_numbers():
    assert part_numbers("STM32H743VITx") == ["STM32H743VITx"]
    assert part_numbers("STM32G0B1C(B-C)Tx") == ["STM32G0B1CBTx", "STM32G0B1CCTx"]


def test_roles_of_an_mcu():
    root = ET.fromstring(
        """<Mcu xmlns="http://dummy.com" Family="STM32G0" RefName="STM32G0B1CETx">
        <Pin Name="PF2-NRST" Position="10"><Signal Name="RCC_MCO"/></Pin>
        <Pin Name="PA14-BOOT0" Position="36"><Signal Name="SYS_SWCLK"/></Pin>
        <Pin Name="PA9" Position="29"><Signal Name="USART1_TX"/></Pin>
        <Pin Name="VDD" Position="6"/>
        </Mcu>"""
    )
    assert read_mcu(root) == {"PF2": {"NRST"}, "PA14": {"BOOT0-IGNORED", "SWCLK"}}


def test_boot_pins_by_family():
    assert shared_roles("STM32G4", "PB8-BOOT0") == {"BOOT0"}
    assert shared_roles("STM32WBA", "PH3-BOOT0") == set()
    assert dedicated_role("STM32H7", "BOOT0") == "BOOT0"
    assert dedicated_role("STM32N6", "BOOT0") is None
    with pytest.raises(ValueError, match="option bytes"):
        shared_roles("STM32T0", "PA14-BOOT0")
