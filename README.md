# dxf-profile-auditor-rs

[![ci](https://github.com/andrew-myers-collab/dxf-profile-auditor-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/andrew-myers-collab/dxf-profile-auditor-rs/actions/workflows/ci.yml)

A Rust port of `dxf-profile-auditor` (C++). Same rules, same rule IDs, same numbers, same exit codes, on the
same synthetic data, so that a reader can compare the two implementations.

## Problem

Flat-pattern DXF files for laser, waterjet, and punch work often fail at the machine because of open
contours, duplicate lines, and zero-length entities that are hard to see in a viewer. `dxfaudit` reads an
ASCII DXF file, chains the 2D profile entities into contours, reports each defect with a rule ID, and
prints the bounding box, cut length, and pierce count. This port uses the Rust standard library only (no crates).

## Quick start

```
cargo run --quiet -- demo                                  # writes the 9 samples to demo-out/ and checks them
cargo run --quiet -- check demo-out/open_gap.dxf
cargo run --quiet -- check --format json demo-out/open_gap.dxf
cargo run --quiet -- stats demo-out/clean_plate.dxf
cargo test
```

Commands (the binary is `dxfaudit`):

```
dxfaudit check PATH... [--tol T] [--format text|json] [--disable ID,ID]
dxfaudit stats FILE [--tol T] [--format text|json]
dxfaudit generate NAME OUT.dxf
dxfaudit demo [DIR]                   # DIR defaults to demo-out
dxfaudit demo [DIR] --extended        # also writes and checks the extra samples (curves, blocks, layers)
```

Options for `check`, `stats`, and `demo` (all off by default):

```
--measure-curves        measure ELLIPSE and SPLINE (else GEO006)
--expand-blocks         expand INSERT from the BLOCKS section (else GEO007)
--layers L,L            only these layers form contours
--ignore-layers L,L     leave these layers out (wins over --layers)
```

PATH is a file or a folder (all `*.dxf`, not recursive, sorted by name). The default tolerance is 0.001
drawing units. Exit codes: 0 = no error findings (warnings allowed), 1 = one or more error findings,
2 = usage error, unreadable file, or a file that is not ASCII DXF. The demo exits 0 by design.

## Sample output

The output of `dxfaudit demo demo-out`. This text is the committed output of the original (its GitHub
Actions run). The golden tests of this port (`tests/golden.rs`) assert that the port prints the same text,
byte for byte after line-end normalization.

```
demo-out/branch.dxf: GEO005 error: branch: 3 entity ends meet at (50.0000, 0.0000) (entity #1, handle 1A, layer CUT)
demo-out/branch.dxf: GEO005 error: branch: 3 entity ends meet at (50.0000, 60.0000) (entity #4, handle 1D, layer CUT)
demo-out/branch.dxf: bbox 100.0000 x 60.0000 mm  cut 405.1327 mm  pierces 2
demo-out/clean_plate.dxf: OK  bbox 100.0000 x 60.0000 mm  cut 361.6814 mm  pierces 3
demo-out/duplicates.dxf: GEO002 error: duplicate of entity #1 (entity #5, handle 1E, layer CUT)
demo-out/duplicates.dxf: GEO002 error: duplicate of entity #3 (entity #6, handle 1F, layer CUT)
demo-out/duplicates.dxf: bbox 100.0000 x 60.0000 mm  cut 520.0000 mm  pierces 1
demo-out/extras.dxf: GEO006 warning: SPLINE is not measured; cut length is too low (entity #2, handle 1B, layer CUT)
demo-out/extras.dxf: GEO007 warning: TEXT is not part of the cut profile (entity #3, handle 1C, layer CUT)
demo-out/extras.dxf: GEO009 error: extrusion (1.0000, 0.0000, 0.0000) is not (0,0,1) or (0,0,-1); entity skipped (entity #4, handle 1D, layer CUT)
demo-out/extras.dxf: UNIT001 warning: $INSUNITS is missing; units are unknown
demo-out/extras.dxf: bbox 100.0000 x 60.0000 unitless  cut 320.0000 unitless  pierces 1
demo-out/mirrored_arc.dxf: OK  bbox 10.0000 x 10.0000 mm  cut 35.7080 mm  pierces 1
demo-out/near_miss.dxf: GEO001 error: open contour end at (99.9950, 0.0000) (entity #2, handle 1B, layer CUT)
demo-out/near_miss.dxf: GEO001 error: open contour end at (100.0000, 0.0000) (entity #3, handle 1C, layer CUT)
demo-out/near_miss.dxf: GEO004 warning: near miss: open ends (99.9950, 0.0000) and (100.0000, 0.0000) are 0.0050 apart (entity #3) (entity #2, handle 1B, layer CUT)
demo-out/near_miss.dxf: GEO008 error: no closed contour in file
demo-out/near_miss.dxf: bbox 100.0000 x 60.0000 mm  cut 319.9950 mm  pierces 1
demo-out/not_dxf.dxf: DXF001 error: not an ASCII DXF file
demo-out/open_gap.dxf: GEO001 error: open contour end at (99.5000, 0.0000) (entity #2, handle 1B, layer CUT)
demo-out/open_gap.dxf: GEO001 error: open contour end at (100.0000, 0.0000) (entity #3, handle 1C, layer CUT)
demo-out/open_gap.dxf: GEO008 error: no closed contour in file
demo-out/open_gap.dxf: bbox 100.0000 x 60.0000 mm  cut 319.5000 mm  pierces 1
demo-out/zero_length.dxf: GEO003 error: zero-length line (length 0.0000) (entity #5, handle 1E, layer CUT)
demo-out/zero_length.dxf: GEO003 error: ARC radius 0.0000 is below tolerance (entity #6, handle 1F, layer CUT)
demo-out/zero_length.dxf: bbox 100.0000 x 60.0000 mm  cut 320.0000 mm  pierces 1
9 file(s), 14 error(s), 4 warning(s)
```

JSON (`check --format json demo-out/open_gap.dxf`), also a golden file:

```json
{"files":[{"file":"demo-out/open_gap.dxf","units":"mm","bbox":[0.0000,0.0000,100.0000,60.0000],"cut_length":319.5000,"contours":1,"closed":0,"open":1,"outer_area":0.0000,"findings":[{"rule":"GEO001","severity":"error","entity":2,"handle":"1B","message":"open contour end at (99.5000, 0.0000)","x":99.5000,"y":0.0000},{"rule":"GEO001","severity":"error","entity":3,"handle":"1C","message":"open contour end at (100.0000, 0.0000)","x":100.0000,"y":0.0000},{"rule":"GEO008","severity":"error","entity":0,"handle":"","message":"no closed contour in file","x":0.0000,"y":0.0000}]}],"summary":{"files":1,"errors":3,"warnings":0}}
```

## Rules

| ID | Severity | Fires when |
|---|---|---|
| GEO001 | error | A contour has a node of degree 1 (open contour). One finding per open end, with x, y. |
| GEO002 | error | Two entities have the same geometry within tol (a reversed LINE counts; arcs: same center, radius, end points, and midpoint). |
| GEO003 | error | Zero length: line or polyline segment shorter than tol, arc or circle radius below tol, or arc length below tol. |
| GEO004 | warning | Two open ends are closer than `10 * tol` but farther than tol (near miss). The message gives the gap. |
| GEO005 | error | A node has degree 3 or more (branch). |
| GEO006 | warning | SPLINE or ELLIPSE found; it is not measured, so the cut length is too low. With `--measure-curves`: only for a fit-point spline or bad spline or ellipse data. |
| GEO007 | warning | TEXT, MTEXT, DIMENSION, INSERT, HATCH, or POINT in ENTITIES (not part of the cut profile). With `--expand-blocks`, INSERT is expanded instead. |
| GEO008 | error | No closed contour in the file. |
| GEO009 | error | Extrusion is not (0,0,1) or (0,0,-1) (3D entity). The entity is skipped. |
| UNIT001 | warning | `$INSUNITS` is missing or 0. |
| BLK001 | error | `--expand-blocks`: INSERT nesting deeper than 8 levels, or more than 100000 block entities in one file. |
| BLK002 | error | `--expand-blocks`: non-uniform INSERT scale on an ARC, CIRCLE, or polyline bulge arc. That arc or circle is skipped. |
| BLK003 | error | `--expand-blocks`: INSERT names a block that is not in the BLOCKS section. |
| LAY001 | warning | `--layers` / `--ignore-layers`: one finding per left-out layer, with the entity count. |
| DXF001 | error | The file is not ASCII DXF (non-integer group code or odd line count), or cannot be read. |

`--disable GEO004,UNIT001` turns rules off. An unknown rule ID is a usage error (exit 2).

## Design notes

- **Modules.** `parse` (DXF text to segments and circles), `geom` (arcs, bulges, curves, bounding box,
  endpoint graph, area), `audit` (rules and metrics), `report` (text, stats, JSON), `samples` (DXF writer
  and the synthetic samples), `cli`. `cli::run` writes to two `String`s, so the tests call it directly.
- **Idiom.** The entity reader is a struct with owned output vectors; the read-only inputs (options and
  blocks) go in as a separate `&Ctx`, so recursion into blocks needs no clones and no lifetimes. Optional
  values are `Option` (end node of an unused segment, spline result). Findings sort with the stable
  `sort_by`, like the stable sort of the original.
- **Tolerance.** One value, `--tol`, in drawing units: snap distance, zero-length limit, duplicate match
  distance, and near-miss band (tol to 10 tol). Floats are never compared with `==` in the rules.
- **Snapping.** End points go into a grid hash with cell size tol; the 3 x 3 neighbor cells are searched.
  A contour is a connected component of segments (union-find); it is closed when every node has degree 2.
- **OCS.** With extrusion (0,0,-1), ARC, CIRCLE, and polylines mirror X; LINE points are world points.
- **Numbers.** Reports print with 4 decimals (`{:.4}`; values below 0.00005 print as 0.0000). The sample
  writer prints `%.12g`, written by hand (`samples::fmt_g12`), so `generate` writes the same bytes as the
  original. Group-code values are read like C `strtod` (longest numeric prefix).
- **Formulas.** Arc sweep normalized to (0, 360] degrees; bulge `theta = 4 atan(b)`; cut length = lines +
  `|sweep| r` + `2 pi r`; pierces = closed + open contours; `outer_area` = largest closed contour by the
  shoelace formula plus `0.5 r^2 (theta - sin theta)` per arc. Ellipse length by Simpson's rule (1024
  intervals); spline by de Boor's algorithm at `16 * control points` steps.

## Differences from the original

- **SVG output left out.** The `svg FILE -o OUT.svg` command and its SVG file are not ported (out of scope
  for ports). `svg` gives "unknown sub-command" (exit 2). The `-o` option is still accepted and ignored,
  as in the original for the other commands.
- **`demo` DIR is optional.** The original needs `demo DIR`; the port uses `demo-out` when DIR is not given,
  so that `cargo run --quiet -- demo` works. The usage text shows `demo [DIR]` and has no `svg` line.
- **Line ends on Windows.** The port writes `\n` on each OS; the original (C++ text streams) writes `\r\n`
  on Windows.
- **Number parse edge cases.** Hexadecimal floats (`0x1p3`) in group values read as 0, and a 20-digit group
  code is a parse error (DXF001); C `strtod`/`strtol` read them. `--tol` does not accept leading spaces.
- **Invalid UTF-8.** Input bytes that are not UTF-8 are replaced before the parse. This changes only text
  values (handles, layer names), not numbers.
- All rule IDs, messages, rounding, and exit codes are ported. No rule was left out.

## Limits

- ASCII DXF only. Binary DXF and DWG give DXF001; they are not read.
- Curves are measured only with `--measure-curves`. A fit-point spline is not measured.
- Blocks are expanded only with `--expand-blocks`. MINSERT rows and columns and ATTRIB are not read.
- No self-intersection check, no repair, no nesting, no kerf compensation.
- The tool reports what it checked. A file with no findings is not proof that it is ready for a machine.
- No Rust compiler was on the build machine; the code is compiled and tested only in GitHub Actions.

## Data

All data is synthetic. The samples come from `dxfaudit generate` / `dxfaudit demo` (layer `CUT`, handles
`1A`, `1B`, ...), plus one hand-written file, `samples/open_line.dxf`. No real parts or drawings.
The golden files and their source are described in `golden/README.md`.

Reference: Autodesk DXF Reference (group codes for HEADER and ENTITIES, LWPOLYLINE bulge, OCS arbitrary axis),
as cited by the original.

## License

MIT, see [LICENSE](LICENSE).
