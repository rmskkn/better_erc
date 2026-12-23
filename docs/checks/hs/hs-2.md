# `HS-2` Lane or bit swap: check that both ends support it

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-10 |

**Missing:** data bits of parallel memories; lane-order support in the part data.

**Data it needs:** graph, part classes, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The lane numbers and the P and N in the pin names of ICs and connectors at both ends of a link, followed through series resistors, capacitors, chokes and switches, and the polarity setting (`polarity_swap`) in the part database.

**What it catches.** A link whose lanes arrive in a different order than they left (lane 0 on lane 1), or a pair whose two lines are exchanged where one of the parts may be able to undo it.

**Why it matters.** Swaps are a routing convenience that some parts support and others do not, and support is often a strap or a register the firmware must set. PCIe link training handles lane reversal and polarity inversion: TI's guide treats lane assignment and polarity as free for its PCIe ports (SPRACP4 §3.3.1.1-3.3.1.2), but check the other end's datasheet; USB 3 allows polarity inversion on SSTX and SSRX, USB 2.0 and HDMI allow none, DisplayPort has no built-in support (SLLA414 §2.1-2.4). Redrivers and hubs add their own: a TMDS181 swaps its receive lanes with SWAP/POL low and inverts their polarity with it high (retimer mode only); a TDP158 has a SWAP strap; a USB251xB hub swaps D+/D- per port. The netlist cannot tell whether the strap or register is set, so the check warns instead of failing.

**Example.** A USB hub board has the D+ and D- of one downstream port crossed: the connector's D+ reaches `USBDM_DN2`. The USB2514B can undo this in its Port Swap register (FAh, bit 2 for port 2, bit 4 for port 4), but only once the MCU has written it over SMBus. Before that a full-speed device on port 2 shows up as a low-speed device and fails to enumerate: its full-speed pull-up on D+ looks like a low-speed pull-up on D-.

**How to check.** Lane order: the check compares the lane numbers of PCIe, MIPI, HDMI and DisplayPort pins at the two ends. Lanes 2 and 3 of a wide port on lanes 0 and 1 of a part are in order. Any other difference is reported, a full reversal included.

Polarity: P reaches N and N reaches P.

- USB 2.0, HDMI and DisplayPort: reported here when the part database gives one end a polarity setting. The message names the part. Without a setting the pair is an error of `HS-10` or `HS-7`.
- MIPI, SATA, SGMII and LVDS: always reported, because some receivers invert and others do not.
- PCIe and USB 3: not reported, because their receivers invert by themselves.

The netlist does not show whether a strap or register is set, so a swap with a known setting is reported too.

Not judged: exchanged data bits of parallel memories, lanes without a number in the pin names at both ends, and lanes that a switch takes to more than one lane of the same part.

**Fix.** Route straight where the parts cannot swap; where they can, write down the strap level or the register value in the schematic and in the firmware's board support, and add a test that the link trains at full speed.

**References.** SPRACP4 §3.3.1.1-3.3.1.2; SLLA414 §2.1-2.4; USB251xB §5.1.29 (Port Swap); TI *TMDS181 datasheet*, SLASE75D, §5 pin functions (SWAP/POL), [ti.com/lit/ds/symlink/tmds181](https://www.ti.com/lit/ds/symlink/tmds181.pdf); TI *TDP158 Schematic Checklist*, SLLA452 (2019), [ti.com/lit/pdf/slla452](https://www.ti.com/lit/pdf/slla452).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."HS-2"]`, or for one run with `--set HS-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `HS-2.max_hops` | 4 parts | how many parts in series (resistors, chokes, switches, capacitors) a line may pass between its two ends |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only HS-2` reports on it.

### `hs-2_exchanged_lanes`

<div class="berc-sheet" markdown>
![The test schematic hs-2_exchanged_lanes](../../assets/schematics/hs-2_exchanged_lanes.svg#only-light){ width="2491" }
![The test schematic hs-2_exchanged_lanes](../../assets/schematics/hs-2_exchanged_lanes-dark.svg#only-dark){ width="2491" }
</div>

```text
  warning    HS-2 #tnr      PCIe lanes of U1 arrive at U2 in another order: lane 0 on lane 1 and lane 1 on lane 0; the link works only if one of the two can reorder them
                            net /PCIE_0_N, net /PCIE_0_P, net /PCIE_1_N, net /PCIE_1_P, part U1, part U2
                            related: pin U1.1, pin U1.2, pin U1.3, pin U1.4, pin U2.1, pin U2.2, pin U2.3, pin U2.4
                            fix: route the lanes in order, or check in both datasheets that this order is supported and note the strap or register that sets it
  warning    HS-2 #tyy      MIPI pair crossed between U4 and U5: U4.1 DSI_D0_P reaches U5.2 DSI_D0_N and U4.2 DSI_D0_N reaches U5.1 DSI_D0_P; the link works only if U4 or U5 can invert the pair
                            part U4, part U5, pin U4.1, pin U4.2, pin U5.1, pin U5.2
                            fix: exchange the two lines at one end, or check in both datasheets that one part can invert the pair and note the setting
  warning    HS-2 #hnx      USB 2.0 pair crossed between U8 and U9: U8.2 USBDP_DN1 reaches U9.1 USBDM and U8.1 USBDM_DN1 reaches U9.2 USBDP; a setting of U8 can undo it, and until it is made the link does not work
                            part U8, part U9, pin U8.1, pin U8.2, pin U9.1, pin U9.2
                            fix: exchange the two lines at one end, or note the setting on the sheet and make it before the link starts
```

<!-- berc:generated-end -->
