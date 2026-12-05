# Golden files

The original `dxf-profile-auditor` is C++. No C++ compiler exists on the build machine, so the original could
not run there. The expected outputs come from the sample output that is committed in the README of the
original (the GitHub Actions run of the original) and from the expected lines in the original tests.
No expected value was invented.

## Inputs

- `demo-out/*.dxf`: the 9 demo samples of the original (`dxfaudit demo DIR`).
- `extended/*.dxf`: the 3 extra samples (`dxfaudit demo DIR --extended`).

The original writes these files from code (its sample writer); they are not committed in the original
repository. They were written here by a line-by-line Python transcription of that sample writer
(`%.12g` numbers, handles `1A`, `1B`, ...). The test `generate_matches_golden_inputs` checks that the
Rust `generate` command writes the same bytes (after CRLF to LF).

## Expected outputs

| File | Source in the original | Command |
|---|---|---|
| `expected/demo.txt` | README, "Sample output" | `dxfaudit demo demo-out` (the same text as `check demo-out`) |
| `expected/open_gap.json` | README, JSON sample | `check --format json demo-out/open_gap.dxf` |
| `expected/extended_prefixes.txt` | tests `demo_extended` and `layer_no_flag_unchanged` | `check --measure-curves --expand-blocks --ignore-layers DIM,NOTES extended` |

Each line of `extended_prefixes.txt` must be the start of one output line. The original tests check these
lines as prefixes or substrings, so the rest of each line is not known.

## Cases

| Case | Kind | Input |
|---|---|---|
| clean_plate | clean | `demo-out/clean_plate.dxf` |
| open_gap, near_miss, duplicates, zero_length, branch, extras | planted defects | `demo-out/<name>.dxf` |
| mirrored_arc | edge (OCS mirror, extrusion 0,0,-1) | `demo-out/mirrored_arc.dxf` |
| not_dxf | edge (not a DXF file, exit 2) | `demo-out/not_dxf.dxf` |
| demo folder | all 9 files in one folder scan | `demo-out/` |
| open_gap JSON | JSON report | `demo-out/open_gap.dxf` |
| extended | curves, blocks, layers with the flags on | `extended/` |

The tests print the paths as `golden/demo-out/...`; they change that prefix to `demo-out/` before the compare.
All data is synthetic.
