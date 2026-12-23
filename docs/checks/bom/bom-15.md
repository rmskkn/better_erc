# `BOM-15` MPN not recommended for new designs, obsolete or single-source

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on a part lifecycle source (no FEATURES id yet |

**Missing:** single-source parts.

**Data it needs:** graph, parts snapshot.

<!-- berc:facts-end -->

**Looks at.** The MPN fields of the fitted parts, and the lifecycle status of each MPN in the parts snapshot (`parts.lock.toml`, key `lifecycle`).

**What it catches.** An MPN that the part source lists as not recommended for new designs, as a last time buy, or as obsolete or discontinued.

**Why it matters.** A part that goes out of production forces a redesign at the worst time. Knowing it at review leaves time for another part, a second footprint, or a stock buy.

**Example.** A capacitor carries two MPNs, and the first is listed as `Not For New Designs`. The board can still be built with the second, so the finding says that the part also names an MPN in production.

**How to check.** `berc parts refresh` records the status that the part source gives for each MPN, with its source and date. better_erc (`erc_checks/src/bom/bom_15.rs`) reports one finding per MPN on the parts that carry it, and names those that have no other MPN known to be in production. A status such as `Discontinued at DigiKey` is not reported: one distributor stopped selling the part, which says nothing about its maker. An MPN without a status is not reported either, so no finding is not proof of production. A snapshot written before the key existed gives a note to refresh it.

A part that only one maker offers is not detected, because the snapshot does not hold pin-compatible parts of other makers. Test case `bom-15_lifecycle`.

**Fix.** Pick a part in production, or plan the risk with a second footprint or a stock buy.

**References.** JESD48 (product discontinuance notices); [parts snapshot](../../parts.md).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-15` reports on it.

### `bom-15_lifecycle`

<div class="berc-sheet" markdown>
![The test schematic bom-15_lifecycle](../../assets/schematics/bom-15_lifecycle.svg#only-light){ width="1356" }
![The test schematic bom-15_lifecycle](../../assets/schematics/bom-15_lifecycle-dark.svg#only-dark){ width="1356" }
</div>

```text
  suggestion BOM-15 #j8c    MPN CAP-NRND on C1 and C2 is not recommended for new designs: C2 names no other MPN known to be in production
                            part C1, part C2, item CAP-NRND
                            CAP-NRND status = Not For New Designs, 2026-12-23 (partdb parts.lock.toml CAP-NRND lifecycle (manual))
                            fix: choose a part in production, or add one as another MPN of the part
                            input in1:6e0bc4e5f750ed84
  suggestion BOM-15 #tsh    MPN IC-LTB on U1 is on its last orders: U1 names no other MPN known to be in production
                            part U1, item IC-LTB
                            IC-LTB status = Last Time Buy, 2026-12-23 (partdb parts.lock.toml IC-LTB lifecycle (manual))
                            fix: choose a part in production, or add one as another MPN of the part
                            input in1:6ac83dd23ba3cd48
  suggestion BOM-15 #03c    MPN RES-LIFEBUY on R6 is on its last orders: R6 names no other MPN known to be in production
                            part R6, item RES-LIFEBUY
                            RES-LIFEBUY status = LIFEBUY, 2026-12-23 (partdb parts.lock.toml RES-LIFEBUY lifecycle (manual))
                            fix: choose a part in production, or add one as another MPN of the part
                            input in1:dc1aeb276d8251f1
  suggestion BOM-15 #jrk    MPN RES-NRND on R7 is not recommended for new designs: R7 names no other MPN known to be in production
                            part R7, item RES-NRND
                            RES-NRND status = Not Recommended for New Design, 2026-12-23 (partdb parts.lock.toml RES-NRND lifecycle (manual))
                            fix: choose a part in production, or add one as another MPN of the part
                            input in1:06a7b3cfc77534be
  suggestion BOM-15 #mgk    MPN RES-OBS on R1 is obsolete: R1 names no other MPN known to be in production
                            part R1, item RES-OBS
                            RES-OBS status = Obsolete, 2026-12-23 (partdb parts.lock.toml RES-OBS lifecycle (manual))
                            fix: choose a part in production, or add one as another MPN of the part
                            input in1:b1c140dffea51cfd
```

<!-- berc:generated-end -->
