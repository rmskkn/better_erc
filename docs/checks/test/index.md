# TEST checks

The `TEST` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **PCBCart TP** · PCBCart, *Test Point Design Guidelines for ICT & Flying Probe Testing* (pad diameter, spacing, clearance to tall parts). [pcbcart.com/article/content/test-point-design-ict-fp](https://www.pcbcart.com/article/content/test-point-design-ict-fp)
- **XJTAG DFT** · XJTAG, *Design for Test (DFT) Guidelines for improving JTAG testability* (testing through connectors, loopbacks). [xjtag.com/about-jtag/design-for-test-guidelines](https://www.xjtag.com/about-jtag/design-for-test-guidelines/)
- **Altium testpoint rules** · Altium, *Testpoint Rule Types* (fabrication and assembly test point style and usage rules, an example of what a layout tool can enforce). [altium.com/documentation/altium-designer/pcb/design-rule-types/testpoint](https://www.altium.com/documentation/altium-designer/pcb/design-rule-types/testpoint)
- **Wikipedia, Test point** and **Wikipedia, In-circuit testing** · readable overviews of test points, bed-of-nails and flying-probe testers. [en.wikipedia.org/wiki/Test_point](https://en.wikipedia.org/wiki/Test_point), [en.wikipedia.org/wiki/In-circuit_test](https://en.wikipedia.org/wiki/In-circuit_test)

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`TEST-1` Unconnected pins without test points (optional report table)](test-1.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`TEST-2` Several test points on one net (incl. through 0R), unless top and bottom](test-2.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`TEST-3` All harness connector pins self-testable](test-3.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`TEST-4` Power rail or ground without a test point](test-4.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`TEST-5` Bring-up bus (UART, I2C, SPI, SWD) without test points](test-5.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`TEST-6` Clock, reset or enable net without a test point](test-6.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`TEST-7` Test points too small or too close for the probe or fixture they are meant for (layout)](test-7.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`TEST-8` Fixture needle lands on no pad of the board it presses on (position link)](test-8.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`TEST-9` Fixture needle within its tolerance of the pad's edge or of another pad](test-9.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`TEST-10` Two fixture needles on one pad](test-10.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`TEST-11` Fixture needle on a pad or hole without a net](test-11.md) | warning | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
