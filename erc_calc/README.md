# erc_calc

Calculations on the circuits of a board: voltage dividers now, and one module for each further kind of circuit.

A calculation finds its circuits on a board by itself. For each one it returns an entry with figures, tables, curves and notes. A figure has a nominal value, the lowest and highest value that the tolerances allow, and the source of every input. A figure that cannot be computed says why.

- `entry`: the result, which `berc calc` and the app draw without knowing the calculation.
- `reading`: a value with its inputs, and the arithmetic on such values.
- `circuit`: what a calculation reads: the board and the analyses of `erc_analysis`.
- `input`: the inputs that a person gives, each with a default.
- `registry`: the list of the calculations.
- `test_support` (feature `test-support`): a board built in Rust code, for tests.

A new calculation is one file with a `Calculation` and one line in `registry`. `divider` is the one to copy.
