# `CONN-5` High speed on a connector: a ground for each pair

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-2, VIEW-10 |

<!-- berc:facts-end -->

**Looks at.** High-speed nets, connector pin geometry.

**What it catches.** A high-speed differential pair or fast single-ended line on a connector or ribbon cable without a ground pin next to it: no ground between neighbouring pairs, or between a fast clock and a sensitive line.

**Why it matters.** In a connector the return current of a signal flows on the nearest ground pin. With grounds far away, the loop is large: it has inductance (ringing, ground bounce for all signals sharing that ground), it couples into the neighbours (crosstalk scales with the shared loop area), and it radiates. Interleaving signals and grounds is the cheapest fix there is and only possible while the pinout is still open.

**Example.** A 2×15 IDC header puts a ground next to each of four IO lines in the ribbon (pins 3/4, 5/6, 7/8, 9/10), but SCK on pin 16 runs between TX (15) and MOSI (17) with grounds two conductors away on 14 and 18. At 20-30 MHz SPI over a 30 cm ribbon that is where crosstalk shows up first.

**How to check.** Nets marked as high speed (net classes, `_P`/`_N` pairs, interface classes, `CFG-2`) on a connector; neighbours from the pin geometry (rows, pitch, ribbon order) of the connector type: is a ground pin adjacent to each pair or fast line?

**Fix.** Signal-ground-signal or pair-ground-pair pinouts (G-S-S-G for differential); for ribbon cables every other conductor ground for fast lines; a connector made for the data rate when the pin count runs out.

**References.** Johnson & Graham §9.1 (mutual inductance and crosstalk in connectors), §9.8 (differential signalling through a connector), chapter 10 (§10.2 ribbon cable crosstalk); Ott §2.16 (ribbon cables).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
