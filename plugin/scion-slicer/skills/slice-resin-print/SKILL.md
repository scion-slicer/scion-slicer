---
name: slice-resin-print
description: Slice an STL into a file a resin printer can print (.goo for ELEGOO printers), using the Scion Slicer list_printers, list_resins, slice and slice_ctb tools. Use when someone wants to slice a model, make a print file, prepare a part for their resin (MSLA) printer, pick a resin profile or exposure settings, compensate for elephant's foot on the bottom layers, write a .ctb file with their own exposure, waits and lift settings, or slice by height ranges with different layer heights.
---

# Slice a resin print

The `slice` tool turns a binary STL into a print file: every layer drawn at the printer's own resolution with DragonFruit's engine, written in the printer's format. For ELEGOO printers it writes `.goo` files the way ELEGOO SatelLite writes them, so they open in SatelLite and print with SatelLite's timing.

## 1. Check the part first

Run `check_print` on the STL (see the check-resin-print skill) unless the user has just done so. A resin trap or a suction cup is cheaper to fix before slicing than after a failed print. If it finds warnings, tell the user and ask whether to slice anyway.

## 2. Pick the printer and resin

- Call `list_printers`. When ELEGOO SatelLite is installed, the printers and resin profiles are SatelLite's own, so they match what the user sees there. Otherwise built-in profiles are used; say so.
- Call `list_resins` for that printer. The profile marked `active` is the one SatelLite last used. If the user names a resin, find it in the list; if it isn't there, show the closest names and ask. Don't guess exposures.
- Tell the user which profile you'll use, with its layer height and exposures, before slicing.

## 3. Slice

Call `slice` with `stl_path` and, if needed:

- `resin` and `printer`: a name or a part of one that matches only one entry.
- `output_path`: by default the file goes next to the STL with a `.goo` extension. The tool refuses to replace an existing file; only pass `overwrite: true` when the user says to replace it.
- `rotate_deg`: turns the part about the vertical axis. Orientation (which side is down) comes from the STL itself; this tool doesn't tip parts over or add supports.
- `position_mm`: where the corner of the part goes, from the corner of the screen. Leave it out to centre the part.
- `outline_compensation_mm` and `hole_compensation_mm`: elephant's-foot compensation on the bottom layers. Negative values shrink outlines and open holes. They fade out over the transition layers unless `fade_compensation` is false. Only use them when the user asks or has measured their printer; typical values are a few tenths of a millimetre.

## 3b. Slice to .ctb with explicit settings

Use `slice_ctb` instead when the user wants a `.ctb` file, gives their own exposure, waits or lift values, or wants parts of the print at different layer heights or settings. It writes the values given, layer by layer, and changes nothing for tilting vats.

- `settings` holds the normal layers' values; `exposure_s` is required. `bottom` holds the bottom layers' values; anything it leaves out comes from `settings`. `bottom_layers` defaults to 5 and `transition_layers` to 0.
- The waits are `wait_before_cure_s` (after the plate comes down, before the light), `wait_before_release_s` (after the exposure, before the lift) and `wait_after_release_s` (at the top of the lift).
- The lift is two stages: `lift_mm` at `lift_speed_mm_min`, then `lift2_mm` at `lift2_speed_mm_min`. The retract runs at `retract_speed_mm_min`, then its last `retract2_mm` at `retract2_speed_mm_min`. Defaults are the Saturn 4 Ultra 16K's: 0.05 mm at 60 then 4.5 mm at 240; retract 240, then 2 mm at 60. Bottom layers often lift slower; set that in `bottom`.
- `ranges` slices by height, from the plate up: each range has `up_to_mm` (left out on the last one), `layer_height_mm` and its own `settings`, falling back to `settings`. A range starts where the one below ends. To land a horizontal face exactly, add a one-layer range: for a face at 5.25 mm on 0.1 mm layers, a range to 5.20 at 0.1, one to 5.25 at 0.05, then the rest at 0.1. The bottom layers are always the first range's first layers, at its layer height.
- `resin` is written into the file (name, type, profile name, density); only the density changes anything, the weight.
- Images are black and white. The file has only been checked on the ELEGOO Saturn 4 Ultra 16K; say so for any other printer.

The result lists `runs`, the stretches of layers that share a layer height and settings, with their first and last z. Read them back to the user so they can check them against what they asked for. `area_mismatches` lists layers whose lit area differs from the STL's cross-section by more than 2%; a layer sliced exactly where a horizontal face lies can go either way, so check which face it is before calling it a problem. Pass `per_layer_area: true` for every layer's areas.

## 4. Report

Give the user the file's path, the layer count, the print time, and the resin volume and weight from the result (and for `slice_ctb`, the runs). Pass on every line in `notes`: they say when built-in profiles were used and that Scion Slicer's print files are new.

The part must already have any supports it needs: this tool doesn't add them. If the part is too big for the screen, the tool says so; suggest turning it or scaling it in a modelling tool.
