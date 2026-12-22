# `HS-8` Protection capacitance too high for the data rate

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Protection part on high-speed nets, its line capacitance (library), the interface's rate.

**What it catches.** An ESD or TVS part on a high-speed line whose capacitance is above what the data rate tolerates: over about 1 pF on USB 2.0 high speed, over about 0.3-0.5 pF on USB 3, PCIe, HDMI and DP lanes.

**Why it matters.** The diode capacitance is a shunt load at the worst place, right at the connector: it slows edges, reflects and adds insertion loss. A general-purpose TVS of 10-50 pF that is fine on a button or a UART closes the eye at 480 Mbit/s and kills a 5 Gbit/s lane outright.

**Example.** TI's own ratings show the scale: the TPD1E10B06 (12 pF) is rated for data rates up to 400 Mbit/s, below USB high speed; the TPD2E2U06 (1.5 pF typical) names USB 2.0 as its application; the TPD2EUSB30 (0.7 pF) supports more than 5 Gbit/s and the TPDxE05U06 (0.42-0.5 pF) up to 6 Gbit/s. A TPD1E10B06 pair on a high-speed USB port is the finding. An RCLAMP0502BA on a full-speed RP2350 port is not: 12 Mbit/s tolerates far more.

**How to check.** For each protection part on a classified high-speed net, read its line capacitance or rated data rate from part data and compare with the interface's rate (from the PHY's pin role, or a project setting when the speed is not obvious, `CFG-2`).

**Fix.** Pick a part rated for the interface (the datasheet's data-rate line is the better guide than the thresholds above), with flow-through pinout, placed right at the connector (SPRAAR7 §3.13-3.14).

**References.** TI datasheets: *TPD1E10B06*, SLLSEB1G, [ti.com](https://www.ti.com/lit/ds/symlink/tpd1e10b06.pdf); *TPD2E2U06*, SLLSEG9C, [ti.com](https://www.ti.com/lit/ds/symlink/tpd2e2u06.pdf); *TPDxEUSB30*, SLVSAC2G, §8.2.2.2, [ti.com](https://www.ti.com/lit/ds/symlink/tpd4eusb30.pdf); *TPDxE05U06*, SLVSBO7O, [ti.com](https://www.ti.com/lit/ds/symlink/tpd4e05u06.pdf); SPRAAR7 §3.13-3.14.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
