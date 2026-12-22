# `SER-16` CAN FD data rate above the transceiver's class

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Transceiver MPN decoding, the bus data rate (project).

**What it catches.** A transceiver whose rated data rate is below the CAN FD data phase rate of the project: a classic 1 Mbit/s part on an FD bus, or a 2 Mbit/s FD part on a 5 Mbit/s bus.

**Why it matters.** The data phase of CAN FD needs short, symmetrical loop delays and tight bit symmetry; a transceiver specified only for 1 Mbit/s has neither. Frames with fast data phases fail CRC intermittently, depending on cable length and temperature, and the arbitration phase (still at 500 kbit/s or 1 Mbit/s) keeps working, so the bus looks healthy.

**Example.** The TCAN1042 family: all variants are specified for 2 Mbit/s CAN FD, only the "G" variants (TCAN1042HG, TCAN1042HGV) for 5 Mbit/s; an SN65HVD230 is designed for up to 1 Mbit/s. The MPN suffix decides, so a BOM substitution can silently downgrade the bus. The ADM3050E is rated to 12 Mbit/s.

**How to check.** Decode the transceiver's rate class from its MPN (part data), compare with the project's CAN FD data rate (`CFG-2`).

**Fix.** A transceiver rated for the data phase rate (the "G" variant, or a part specified at 5 or 8 Mbit/s), and lock the suffix in the BOM.

**References.** TCAN1042H features and description (2 Mbit/s, "G" 5 Mbit/s); SN65HVD230 features (up to 1 Mbit/s); ADM3050E features (12 Mbit/s); Wikipedia, CAN FD "CAN Transceiver".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
