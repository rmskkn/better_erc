# `USB-12` Self-powered USB device without VBUS detection

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-12 |

**Missing:** a connector whose VBUS is left open, pull-ups on D-.

**Data it needs:** graph, part classes, values, rails, pin roles, part data, signal following, power states.

<!-- berc:facts-end -->

**Looks at.** The power states of the board, the supply of the USB controller's D+ pin, and what VBUS and the CC lines of the port reach.

**What it catches.** A device that can be powered while VBUS is absent (battery, its own supply, another port) and whose D+ (or D−) pull-up does not depend on VBUS: no VBUS sense input to the USB controller, or one tied high.

**Why it matters.** The spec forbids a device to power its pull-up unless VBUS is there, and requires it removed within 10 s when VBUS goes. A self-powered device that keeps its pull-up on drives current into an unpowered host's D+ (back-powering its PHY), confuses hubs about attach and detach, and never sees a disconnect, so it does not re-enumerate when plugged back in.

**Example.** A board with a USB hub ties the hub's VBUS_DET high, so the hub always takes the upstream port as attached. The board can also be powered from its downstream side, through a diode-OR of the two VBUS nets: a device that feeds its own VBUS powers the board, and once configured the hub can pull D+ up on the upstream port with no host VBUS present.

**How to check.** Take each device port and the controller on its D+ line. When some power state has the controller's supply on and VBUS off, a pin of the controller or of an MCU has to see VBUS: directly or through a divider (`USB-13`), behind a transistor that VBUS drives, or from the output of a charger or another IC on VBUS. A CC line on such a pin tells the same, and so does an external D+ pull-up that hangs on VBUS or is switched. The strap of a hub is `USB-14`, and a VBUS joined to a rail is `BKF-11`. Whether firmware uses the pin is not in the schematic.

**Fix.** Wire VBUS through a divider to the VBUS-sense pin (STM32: PA9 or a GPIO, AN4879's 33 kΩ/82 kΩ for 5 V) and let firmware or the PHY connect the pull-up only with VBUS present; for hubs, VBUS_DET from upstream VBUS through a 2:1 divider.

**References.** USB 2.0 §7.2.1 (no pull-up power unless VBUS is present, remove within 10 s), §7.1.5.1 (pull-up voltage derived from or controlled by VBUS); AN4879 §2.6 (VBUS sensing mandatory for self-powered devices), §3.1.1; USB251xB §3.3 (pin descriptions: VBUS_DET).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-12` reports on it.

### `usb-12_battery_devices`

<div class="berc-sheet" markdown>
![The test schematic usb-12_battery_devices](../../assets/schematics/usb-12_battery_devices.svg#only-light){ width="3387" }
![The test schematic usb-12_battery_devices](../../assets/schematics/usb-12_battery_devices-dark.svg#only-dark){ width="3387" }
</div>

```text
  warning    USB-12 #r7k    U1 is the USB device at J1 and can have power without the host: /VBUS_1 is off while +3V3 is on when J1 is absent. Nothing tells U1 that VBUS is gone, so U1.34 (PA12[PA10]) keeps its pull-up on and feeds the unpowered host
                            part J1, pin U1.34
                            related: net +3V3, net /VBUS_1, part U1
                            power state = J1 absent (derived power state `J1 absent`)
                            fix: VBUS through a divider (USB-13) to the controller's VBUS-sense pin or a GPIO, and the pull-up on only while VBUS is there
```

<!-- berc:generated-end -->
