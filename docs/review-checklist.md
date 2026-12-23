# Schematic review checklist

A design review goes faster with a list of what to look at. This checklist condenses the [check catalogue](checks.md) into one pass over a schematic, area by area. Use it when you review a board before layout or before ordering.

## How to use it

1. Run `berc check` on the design first and fix or [waive](waivers.md) what it finds. Every linked item below has a check page; many of the checks already run.
2. Look at the **Not run** list in the report. Those checks need data the design does not hold yet, and you review them by hand.
3. Walk through the areas below. Each item is a question to answer on the schematic; its link opens the check page with the reasoning, an example and the fix.

A mistake that a review misses and assembly finds becomes a new check, so the list grows from real failures.

## Power input

- Does every power input have [reverse polarity](checks/pin/pin-1.md), [overcurrent](checks/pin/pin-4.md) and [overvoltage](checks/pin/pin-5.md) protection, and an [input filter](checks/pin/pin-6.md)?
- Do the fuses fit: a [slow type where inrush is expected](checks/pin/pin-2.md), a [rating](checks/pin/pin-7.md) that holds the load and blows on the fault, a [voltage rating](checks/pin/pin-15.md) above the supply?
- Is each TVS's [standoff above the operating maximum](checks/pin/pin-8.md), and its [clamp below what it protects](checks/pin/pin-9.md)?
- Do [two sources share a net](checks/pin/pin-12.md) only through ORing diodes or a switch?
- Do [power outputs on connectors](checks/pin/pin-3.md) have an eFuse or a switch?

## Rails and regulators

- Does [every rail have a source](checks/rail/rail-5.md), and [every power pin a rail](checks/rail/rail-1.md)?
- Do the [fixed regulator's MPN voltage](checks/rail/rail-4.md), the [divider's output](checks/rail/rail-2.md) and the [net name](checks/rail/rail-3.md) agree?
- Does each LDO have [headroom above its dropout](checks/rail/rail-9.md), the [output capacitor it needs](checks/rail/rail-8.md), and a package that [handles its dissipation](checks/rate/rate-21.md)?
- Does each switcher have its [bootstrap capacitor](checks/rail/rail-10.md), its [SS, COMP and timing parts](checks/rail/rail-16.md), its [mode pins tied](checks/rail/rail-17.md), [feedback from the right node](checks/rail/rail-11.md), and an [inductor](checks/rail/rail-22.md) that [does not saturate](checks/rate/rate-15.md)?
- Does a [boost converter pass Vin when off](checks/rail/rail-13.md)?
- Are [EN levels](checks/rail/rail-15.md) and [PGOOD pull-ups](checks/rail/rail-14.md) right, and the [current-limit resistor](checks/rail/rail-6.md) recomputed?

## Decoupling, sequencing and grounds

- Does [every power net have decoupling](checks/dec/dec-1.md), with [one capacitor per power pin](checks/dec/dec-7.md), on the [pin side of any ferrite](checks/dec/dec-8.md)?
- Are the [datasheet's filter capacitors](checks/dec/dec-5.md) (PLL, CRFILT, VCAP) there, at [the values it gives](checks/dec/dec-2.md)?
- Is any [enable bootstrapped by its own output](checks/seq/seq-2.md)? Is the [supply order of a multi-rail part](checks/seq/seq-7.md) enforced, and its [reset gated by its rails](checks/seq/seq-8.md)? Does [power-on and power-off](checks/seq/seq-1.md) leave anything half started?
- Is there [soft start into capacitive or hot-plug loads](checks/seq/seq-6.md), and on an [SD card slot](checks/seq/seq-3.md)?
- Do [high voltage nets discharge themselves](checks/seq/seq-5.md)?
- Does any [net or label](checks/gnd/gnd-4.md) or [part](checks/gnd/gnd-5.md) cross an isolation barrier? Are [split grounds](checks/gnd/gnd-1.md) backed by an isolated circuit?

## Switches and drivers

- Is each MOSFET's [threshold below its drive](checks/drv/drv-1.md), its [Vgs(max) safe](checks/drv/drv-10.md), its [body diode off when off](checks/drv/drv-11.md), and its [Rds(on) taken at the real gate voltage](checks/drv/drv-20.md)?
- Does an [MCU pin drive a power transistor directly](checks/drv/drv-3.md)? Does each BJT have a [base resistor](checks/drv/drv-12.md)?
- Does each LED have a [resistor](checks/drv/drv-17.md), and a [forward voltage below its rail](checks/drv/drv-18.md)?
- Do [relays](checks/drv/drv-9.md) and [inductive loads](checks/drv/drv-14.md) have a freewheel path?
- Does a half bridge have [dead time](checks/drv/drv-15.md), a [bootstrap](checks/drv/drv-16.md) and [snubbers](checks/drv/drv-7.md)?
- Is a [lithium cell protected](checks/bat/bat-1.md), the [charger's TS pin](checks/bat/bat-2.md) and [power path](checks/bat/bat-3.md) right, and [no charge path into a primary cell](checks/bat/bat-4.md)?

## Backfeed and shorts

- Can an [IO pin power an off domain](checks/bkf/bkf-1.md), across [two power domains](checks/bkf/bkf-2.md), through a [translator's body diode](checks/bkf/bkf-3.md), a [DC-DC converter's MOSFETs](checks/bkf/bkf-4.md) or an [LDO](checks/bkf/bkf-5.md)?
- Can an [external device power the unpowered board](checks/bkf/bkf-9.md), or [shifter pull-ups feed an unpowered target](checks/bkf/bkf-10.md)?
- Are pull-ups and dividers [on the right voltage](checks/lvl/lvl-1.md), and on [a rail that is on with the bus](checks/bkf/bkf-12.md)?
- Do [1.8 V and 3.3 V thresholds](checks/lvl/lvl-2.md) meet, and does a [higher-voltage output exceed an input's maximum](checks/lvl/lvl-10.md)?
- Is a net [shunted by a part](checks/short/short-1.md) or [joined by a name collision](checks/short/short-2.md)? Are power and ground joined through a [low resistance](checks/short/short-4.md) or a [forward-biased diode](checks/short/short-9.md)? Is a [TVS standoff below the net voltage](checks/short/short-10.md)? Do [two outputs share a net](checks/short/short-11.md)?
- Are [IO pins tied straight to a rail](checks/short/short-6.md)?

## Wiring hygiene

- Are there [one-pin nets](checks/wire/wire-1.md), [names that differ only in case or separator](checks/wire/wire-2.md), [dangling labels](checks/wire/wire-3.md), [sheet pins without a partner](checks/wire/wire-4.md), or a [power symbol named like a signal](checks/wire/wire-5.md)?
- Are [no-connect flags](checks/wire/wire-8.md) only where the datasheet allows, [none on wired pins](checks/wire/wire-7.md), and [none on a pin that must be tied](checks/wire/wire-9.md)?
- Are the [unnamed nets with many pins](checks/wire/wire-11.md) looked at?

## Drawing

The [drawing guide](drawing-guide.md) explains each rule; the `DRAW` checks measure most of them. In short:

- Ground points down and supplies up; everything is on the grid, with straight wires, no T without a junction and no 4-way junction.
- Signals run left to right, connectors sit at the edge with their protection, and decoupling sits at its pin.
- Fields are horizontal and clear, labels lie on their wire, and text is at least 1.27 mm.
- Each sheet has one function, one paper size, a name and a title block with one revision.
- Sections have a heading and their key numbers; notes sit in boxes by kind, as lists, with a leader to their part.
- Power nets are named like `+3V3_LDO`, with one power symbol per pin group.
- Every block has a note, no template blanks are left, and [note references resolve](checks/draw/draw-50.md).

## IO and default states

- Is any input [floating](checks/io/io-1.md), [without a pull](checks/io/io-2.md), or [floating when a connector is empty](checks/io/io-10.md)?
- Do enables and gates driven by MCU pins have a [pull for the reset and unpowered state](checks/io/io-3.md)? Do [MOSFET gates](checks/io/io-11.md) and the [output enables of registers and drivers](checks/io/io-12.md) pull to off? Walk the board with [every IO pin high, low and high-impedance](checks/io/io-4.md) in turn.
- Are peripheral resets [held while the controller resets](checks/io/io-13.md), reset lines [open-drain](checks/clk/clk-14.md), and each active-low reset given a [pull-up](checks/clk/clk-5.md) and a [capacitor](checks/clk/clk-7.md)?
- Are the [straps and mode pins of every other part](checks/io/io-14.md) tied, and [open-drain interrupts](checks/io/io-15.md) pulled up?
- Do [buttons pull the right way](checks/io/io-7.md), with [debounce](checks/io/io-18.md) where firmware expects it?
- Does an [active-low output drive an active-high input](checks/logic/logic-8.md)?
- Is the [total](checks/logic/logic-4.md) and [per-pin](checks/logic/logic-6.md) IO current within limits?
- Are pins that a [ROM bootloader drives](checks/io/io-9.md) safe where they land? Is there a [dependency loop](checks/logic/logic-5.md) on a boot, update or recovery path?

## Pin functions and boot

- Is a GPIO on an [NRST or BOOT pin](checks/mux/mux-4.md)? Are the [debug pins kept](checks/mux/mux-5.md), [analog signals on analog pins](checks/mux/mux-6.md), and [one peripheral per pin set](checks/mux/mux-7.md)? Does each [alternate function support the mode used](checks/mux/mux-2.md)?
- Does [SCL go to SCL and MISO to MISO](checks/mux/mux-1.md)?
- Is every strapping pin [defined at reset](checks/boot/boot-1.md), [not driven by another device](checks/boot/boot-2.md), [pulled to the wanted mode](checks/boot/boot-3.md), and [enabled by the option bytes](checks/boot/boot-4.md)?
- Is there a [way to force the ROM bootloader](checks/boot/boot-5.md), [reachable with dead firmware](checks/boot/boot-6.md)?

## Clocks

- Does an MCU with USB or CAN [have a crystal](checks/clk/clk-1.md), with a [frequency](checks/clk/clk-10.md) and [tolerance](checks/clk/clk-19.md) that fit the interface?
- Do the [load capacitors match CL](checks/clk/clk-8.md), with [drive level and ESR margin](checks/clk/clk-9.md) checked, and are a fast crystal's capacitors [rated for high frequency](checks/clk/clk-2.md)?
- Are [oscillator enable pins tied](checks/clk/clk-13.md), and an RTC given [VBAT and 32 kHz](checks/clk/clk-16.md)?

## Interfaces

- Does each I2C bus have pull-ups [present](checks/i2c/i2c-1.md), [once](checks/i2c/i2c-2.md), [in range](checks/i2c/i2c-9.md), [equal](checks/i2c/i2c-10.md), [on every segment](checks/i2c/i2c-18.md) and [to the right voltage](checks/lvl/lvl-4.md)?
- Are there [address collisions](checks/i2c/i2c-5.md), [reserved addresses](checks/i2c/i2c-16.md) or [untied address straps](checks/i2c/i2c-17.md)?
- Is an I2C device on [a rail that can be off](checks/i2c/i2c-11.md), an [SMBus part on a slow bus](checks/i2c/i2c-12.md), or a [push-pull auto-direction shifter](checks/i2c/i2c-14.md) or [stacked static-offset buffers](checks/i2c/i2c-13.md) in the path?
- Are [UART TX and RX crossed](checks/ser/ser-1.md), [CTS and RTS paired](checks/ser/ser-8.md), and [CAN TX and RX not crossed](checks/ser/ser-7.md)?
- Does an RS-485 bus have [termination at both ends](checks/ser/ser-9.md), on a bus that leaves the board [behind a switch, a mechanical relay or a solder jumper](checks/ser/ser-3.md), [fail-safe bias](checks/ser/ser-10.md) and [DE pulled to receive](checks/ser/ser-11.md)? Does a CAN node have [termination for its place](checks/ser/ser-13.md), on a bus that leaves the board [behind a switch, a mechanical relay or a solder jumper](checks/ser/ser-3.md), and its [STB pin tied](checks/ser/ser-15.md)? Is a termination [there while the board has no power](checks/ser/ser-25.md)? Is a transceiver's [logic side on the MCU's rail](checks/ser/ser-17.md)?
- Is an [SPI chip select grounded](checks/ser/ser-2.md) or [shared](checks/ser/ser-18.md), or [without a pull-up](checks/ser/ser-19.md)? Are a flash's [WP# and HOLD#](checks/mem/mem-4.md) pulled?
- Is [the whole bus present](checks/ser/ser-5.md), and [all of it connected to each device](checks/ser/ser-6.md)?
- Does a [push-pull signal pass a TXS-class shifter](checks/lvl/lvl-11.md)? Are the shifter's [DIR](checks/lvl/lvl-12.md) and [OE](checks/lvl/lvl-13.md) pins defined?

## Ethernet and memory

- Do the [magnetics' centre taps](checks/eth/eth-1.md) fit the PHY type? Is the [RGMII delay added once](checks/eth/eth-2.md)? Does [MDIO have its pull-up](checks/eth/eth-3.md)? Are the [PHY address straps](checks/eth/eth-4.md), the [LED pins that double as straps](checks/eth/eth-7.md) and the [RMII REF_CLK direction](checks/eth/eth-6.md) right?
- Do SD and eMMC lines have their [pull-ups](checks/mem/mem-1.md), [none on CLK but pulls on card detect](checks/mem/mem-3.md), [card detect on the right pins](checks/mem/mem-5.md), and an eMMC's [VCCQ on the host's IO voltage](checks/mem/mem-6.md)?
- Does DDR have its [ZQ resistor](checks/mem/mem-8.md), [VREF](checks/mem/mem-9.md) and [RESET_n and CKE pulls](checks/mem/mem-10.md)?

## High speed

- Are there [AC coupling capacitors](checks/hs/hs-1.md), [TX and RX crossed between host and device](checks/hs/hs-12.md), [P and N not swapped](checks/hs/hs-10.md), and [lane swaps the parts support](checks/hs/hs-2.md)?
- Does the [protection capacitance fit the data rate](checks/hs/hs-8.md)?
- Are [PCIe sideband signals](checks/hs/hs-11.md), [HDMI](checks/hs/hs-13.md) and [DisplayPort](checks/hs/hs-14.md) side signals, and the [reference clock coupling](checks/hs/hs-16.md) right?
- Are USB [D+ and D- not swapped](checks/hs/hs-7.md), with the [series resistors](checks/hs/hs-5.md) and [D+ pull-up](checks/hs/hs-6.md) the part asks for?

## USB and Type-C

- Does each CC pin have its [5.1 kΩ](checks/usb/usb-1.md), from [one source only](checks/usb/usb-7.md), matching [the port role](checks/usb/usb-8.md)? Are [CC1 and CC2 separate](checks/usb/usb-9.md)?
- Are [both USB 2.0 orientations wired](checks/usb/usb-11.md), and SuperSpeed [through a mux](checks/usb/usb-15.md)?
- Do CC and SBU have [protection](checks/usb/usb-2.md), and SBU a [safe-state resistance](checks/usb/usb-3.md)?
- Is the [shield](checks/usb/usb-4.md) connected, the VBUS capacitance right [as a device](checks/usb/usb-5.md) and [as a host](checks/usb/usb-6.md), the [VBUS detection](checks/usb/usb-12.md) and its [sense pin rating](checks/usb/usb-13.md) right, and every part on a PD VBUS [rated for 20 V](checks/rate/rate-19.md)?
- Are a hub's [straps and upstream VBUS detect](checks/usb/usb-14.md) right?

## Connectors

- Do lines to connectors have [ESD](checks/conn/conn-1.md) and [series](checks/conn/conn-2.md) protection, with [bipolar protectors on bipolar signals](checks/conn/conn-3.md) and [unipolar ones on unipolar signals](checks/conn/conn-9.md)?
- Are there [ground pins](checks/conn/conn-4.md), [enough of them](checks/conn/conn-10.md), and [one per high-speed pair](checks/conn/conn-5.md)?
- Are [mating pairs mirrored](checks/conn/conn-13.md), the [FPC contact side](checks/conn/conn-14.md) right, and the [debug header standard](checks/conn/conn-15.md)?
- Do pins have the [current](checks/conn/conn-11.md) and [voltage](checks/conn/conn-12.md) rating they need? Do [look-alike connectors have different pinouts](checks/conn/conn-17.md)?
- Does a [reversed or flipped plug](checks/conn/conn-7.md) short a power pin?

## Analog

- Does op-amp [feedback go to the right input](checks/ana/ana-10.md)? Are the [input common-mode](checks/ana/ana-6.md) and [output swing](checks/ana/ana-7.md) in range, [capacitive loads isolated](checks/ana/ana-9.md), and [unused channels tied](checks/ana/ana-11.md)?
- Is each ADC input [buffered](checks/ana/ana-1.md), [scaled into range](checks/ana/ana-13.md), and its [reference decoupled](checks/rail/rail-20.md)?
- Are REF inputs fed from a divider [checked against the bias current](checks/ana/ana-5.md)? Does a sense amplifier's [common-mode](checks/ana/ana-14.md) and [gain](checks/ana/ana-15.md) fit the bus?

## Ratings

- Does each capacitor keep its [voltage margin](checks/rate/rate-1.md) after [DC-bias derating](checks/rate/rate-16.md)? Do resistors keep their [power](checks/rate/rate-2.md) and [voltage](checks/rate/rate-9.md) ratings, and shunts their [power](checks/rate/rate-3.md)?
- Do MOSFETs keep their [Vds](checks/rate/rate-4.md) and [dissipation](checks/rate/rate-5.md), and diodes their [current and reverse voltage](checks/rate/rate-13.md)?
- Is [every supply pin in its part's range](checks/rate/rate-11.md), and every regulator [below its Vin max](checks/rate/rate-12.md)?
- Are [LED current](checks/rate/rate-10.md) and [brightness](checks/rate/rate-7.md) right? Do [termination resistors survive a bus fault](checks/rate/rate-20.md)? Do the [temperature ranges make sense](checks/rate/rate-8.md)?
- Has someone read the [errata of every MPN](checks/err/err-1.md)?
- Are [capacitor ripple current](checks/rate/rate-25.md), [electrolytic lifetime](checks/rate/rate-26.md), [resistor pulse energy](checks/rate/rate-27.md), [inductor RMS current](checks/rate/rate-28.md), [jumper current](checks/rate/rate-29.md) and the [balancing of series capacitors](checks/rate/rate-31.md) checked?

## Passive selection

- Does [each passive's technology fit its role](checks/pas/pas-1.md), as the datasheet asks for on that pin?
- Is there a [leaky capacitor](checks/pas/pas-2.md) (polymer, electrolytic, tantalum) on a [SET, REF](checks/pas/pas-3.md) or [soft-start](checks/pas/pas-4.md) pin?
- Is a capacitor that sets a [frequency or a time](checks/pas/pas-6.md), or sits in an [audio or precision signal path](checks/pas/pas-7.md), C0G or film? Does one that must forget its past voltage avoid [dielectric absorption](checks/pas/pas-10.md)? Is there a [class 3 ceramic where capacitance matters](checks/pas/pas-11.md)?
- Are [piezo effects](checks/pas/pas-8.md) and [singing ceramics](checks/pas/pas-9.md) considered?
- Does the [output capacitor technology fit the compensation](checks/pas/pas-13.md)? Are [electrolytics cold](checks/pas/pas-14.md), or a [hot-plug input ceramic only](checks/pas/pas-16.md)?
- Are [flex cracking](checks/pas/pas-17.md), [sulfur](checks/pas/pas-18.md), [pulse load](checks/pas/pas-19.md), [AEC-Q200](checks/pas/pas-20.md) and [X/Y safety class](checks/pas/pas-21.md) considered?
- Are [precision resistor drift](checks/pas/pas-22.md), a [high-voltage divider's voltage coefficient](checks/pas/pas-23.md), [shunt technology](checks/pas/pas-25.md) and [resistor current noise](checks/pas/pas-24.md) checked?
- Is there [one grade per precision circuit](checks/pas/pas-40.md), [no precision where nothing needs it](checks/pas/pas-41.md), and [no odd one out in a block](checks/bom/bom-19.md)? Is there a [weak link](checks/ana/ana-24.md) or an [unused premium part](checks/ana/ana-25.md) along a chain?
- Does each inductor have the right [saturation type](checks/pas/pas-30.md), [core loss](checks/pas/pas-31.md), [shielding](checks/pas/pas-32.md) and [SRF](checks/pas/pas-33.md)? Are beads [not used as inductors](checks/pas/pas-34.md) and [damped](checks/pas/pas-35.md), and [chokes chosen per interface](checks/pas/pas-36.md)?

## Debug and test

- Is [SWD or JTAG connected](checks/dbg/dbg-1.md), with [series resistors](checks/dbg/dbg-2.md) and [NRST on the header](checks/dbg/dbg-17.md)?
- Is there [at least one LED](checks/dbg/dbg-3.md), [one driven by firmware](checks/dbg/dbg-16.md), and [LEDs on power rails](checks/dbg/dbg-4.md)?
- Are the [console](checks/dbg/dbg-14.md) and [buses](checks/dbg/dbg-18.md) reachable for an analyser? Can firmware [read the board revision](checks/dbg/dbg-15.md)? Is there a [power-fail warning](checks/dbg/dbg-13.md) where storage is written?
- Do [rails](checks/test/test-4.md), [bring-up lines](checks/test/test-5.md), clocks and resets have [test points](checks/test/test-6.md)? [Probe access](probe-access.md) shows what a hand probe reaches.
- Are there unfitted pulls on [EN](checks/dbg/dbg-7.md) and [open-drain](checks/dbg/dbg-8.md) pins, [0 Ω bypasses on power switches](checks/dbg/dbg-9.md), and [0 Ω on UART and SPI lines](checks/dbg/dbg-11.md) that often end up swapped?

## BOM and library

- Do [values match the MPN's parameters](checks/bom/bom-12.md) and [footprints its package](checks/lib/lib-6.md)? Does [every mounted part have an MPN](checks/bom/bom-14.md), and [no MPN carry two values](checks/bom/bom-17.md)?
- Are [TODO or "calculate later" values](checks/bom/bom-5.md) left? Do [variant fields agree with DNP flags](checks/bom/bom-13.md)?
- Do symbol pin names [carry shared functions](checks/lib/lib-7.md) (`PF2-NRST`), [pin types](checks/lib/lib-4.md) fit, and [exposed pads connect](checks/lib/lib-10.md)?
- Do [footprints](checks/lib/lib-9.md) and the [silk](checks/lay/lay-6.md) have pin-1 and polarity marks?
- Are [values a step apart](checks/bom/bom-1.md) and [one value in two packages](checks/bom/bom-11.md) consolidated? Does the [capacitor report](checks/bom/bom-2.md) show odd ones out?
- Are names consistent for [inverted signals](checks/name/name-1.md), [differential pairs](checks/name/name-2.md), [active-low pins](checks/name/name-10.md) and [fixed voltages](checks/name/name-3.md)?
- Do [schematic and layout match](checks/lay/lay-1.md)? Have the footprints had a [footprint review](footprint-review.md)?
