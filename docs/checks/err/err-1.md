# `ERR-1` Part with a known hardware erratum that touches this circuit

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** MPNs, an errata database with circuit conditions.

**What it catches.** A part whose manufacturer documents a hardware erratum, used in a way the erratum affects: the errata condition matches the circuit around it. Not every erratum of the part, only those whose trigger is visible in the schematic.

**Why it matters.** Errata sheets are read once, when the part is chosen, if at all. The bugs they describe look like design faults on the bench and cost days: the circuit is right by the datasheet and still fails. The fix is usually a resistor, a pin choice or a firmware rule, cheap if known at schematic time and a rework if not.

**Example.** A user button connects a GPIO of an RP2350 to 3.3 V and relies on the internal pull-down. RP2350 erratum E9: a Bank 0 pad with its input enabled leaks up to about 120 µA once its voltage is between VIL and VIH, and holds itself near 2.2 V; the internal pull-down is far too weak to overcome that, so after a release the button may keep reading "pressed". An external pull-down cures it. Other entries such a database should hold: the STM32F1 I2C peripheral whose analog filter can lock the BUSY flag after a power-on reset or an ESD event (only a sequence that toggles SCL and SDA as open-drain GPIOs clears it, so the firmware must own those pins as GPIOs at start-up), the BCM2835 I2C master that mishandles clock stretching (`I2C-20`), and the STM32F103 whose USB and CAN share one packet SRAM, so they cannot run at the same time.

**How to check.** Match MPNs (or part families) against an errata database; each entry carries a rule over the netlist (here: a pin of this part on a net with a switch to a rail and no external pull-down) and only matching ones are reported, with the erratum ID and the documented workaround.

**Fix.** The workaround the erratum gives (for E9: an external pull-down of 8.2 kΩ or less, or firmware that clears the pad's input enable between reads, which removes the leakage; fixed in silicon A3), a different pin or part, or a firmware rule recorded in the pin map.

**References.** RP2350 §D.5.1 "RP2350-E9" (increased leakage on Bank 0 GPIO with the input enabled; 8.2 kΩ external pull-down; fixed in A3); ES0340 §2.9.7 "I2C analog filter may provide wrong value, locking BUSY flag and preventing master mode entry"; RM0008 §23.2 "USB main features" (USB and CAN share a dedicated 512-byte SRAM and cannot be used concurrently); Advamation; catalogue `I2C-20`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
