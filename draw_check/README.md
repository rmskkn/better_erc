# draw_check

Drawing geometry and layout checks, independent of any drawing format: points, boxes, segments and shapes on
integer coordinates; texts boxed through a font's metrics (KiCad's stroke font included); the pair sweep with an
exemption predicate, shared area and room short of a margin; near-miss alignment and line-up clustering; the
cheapest orthogonal wire between two places on a grid, scored by length, bends and crossings, and the same score
for a wire already drawn.

The checks return plain hits by item index. better_erc's `DRAW-*` checks wrap them into findings; other tools
(figure checks of a book) wrap them into their own reports.

No dependencies; `serde` behind the feature of that name. Licensed MIT OR Apache-2.0.
