# `BOOT-8` Part strapped for a configuration that assumes a controller

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** Strap decode per part, which controller configures it.

**What it catches.** A part whose straps select "configured by a host" (SMBus or I2C slave configuration, register load from a controller), so it does nothing useful until that controller runs.

**Why it matters.** In host-configured mode the defaults are often empty. The USB251xB in SMBus mode disables its straps, waits indefinitely for the code load and attaches only after it (USB251xB Table 5-1, §5.3); its registers reset to their defaults, in most cases 00h (§5.5.1). That is fine while the controller always starts first and always works, and wrong for any recovery path (`BOOT-6`).

**Example.** A USB2514B hub is strapped CFG_SEL[1:0] = 01 (SMBus). It powers up with every register at zero, so firmware cannot use the hub's PID to detect the board variant, and the MCU's ROM bootloader behind the hub cannot reach the host.

**How to check.** Decode the strap mode of hubs, PHYs, codecs and PMICs (part data, `NET-7`, rules per part in `CFG-5`); report host-configured modes with the controller that does it.

**Fix.** A standalone default mode with straps or an EEPROM, if the part must work without the controller; otherwise document the dependency.

**References.** USB251xB Table 5-1, §5.3, §5.5.1.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
