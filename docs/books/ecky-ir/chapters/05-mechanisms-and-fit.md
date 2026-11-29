---
id: craft-05-mechanisms-and-fit
title: Chapter 5: Moving Fits, Threads, and Calibration Coupons
---

# Chapter 5: Moving Fits, Threads, and Calibration Coupons

A static enclosure forgives a 0.2 mm error. A threaded lid does not. Too tight, and the cap locks half a turn in and shears off in your hand; too loose, and the flanks barely engage and rattle open in a backpack.

In this chapter we build a **Knurled Threaded Filter Case** sized for camera lens filters, spare SD cards, or small hardware—alongside a **fast 8 mm calibration ring pair** that lets you dial in thread clearance on your own printer in twelve minutes before committing to the full container.

![Studio render of the Knurled Threaded Filter Case laid flat in print layout showing the fluted barrel with male threads and open-side-up threaded cap](../assets/craft/05-threaded-case-print.png)

## Why printable threads differ from metal fasteners {#printable-threads}

Standard machine screws use sharp 60° V-profiles with fine pitches (0.8 mm to 1.25 mm). On a 0.4 mm FDM nozzle printing 0.2 mm layers, a 60° overhang droops and a fine pitch bridges poorly across curved walls.

Printable threads use three deliberate adaptations:

1. **Coarse pitch (`3 mm`):** every turn has 15 full layers at 0.2 mm layer height, giving strong inter-layer bonding along the thread root.
2. **Trapezoidal flanks:** a wider `:base-width 1.65mm` narrowing to `:crest-width 0.55mm` over `:depth 1.15mm` keeps flank overhangs near 45° so the threads print cleanly without support material.
3. **Explicit radial clearance (`thread_clearance`):** instead of shrinking the male core secretly, we keep the male barrel at its nominal radius and expand the female cap cutter by one named clearance parameter (`0.35 mm` default).

![Cross-section diagram showing printable trapezoidal thread pitch and radial clearance alongside split-pin snap-fit barb geometry](../assets/diagrams/thread-and-snap-profile.svg)

## Share nominal dimensions, expand only the female cutter {#mating-threads}

Look at the male barrel component (`threaded-barrel`) and the female cap component (`threaded-cap`):

```scheme
;; Male thread on barrel
(thread
  :radius outer_r
  :pitch thread_pitch
  :length (+ thread_h 0.6mm)
  :depth thread_depth
  :base-width 1.65mm
  :crest-width 0.55mm)

;; Female thread cutter inside cap
(union
  (cylinder (+ outer_r thread_clearance) (+ thread_h 3mm))
  (thread
    :radius outer_r
    :pitch thread_pitch
    :length (+ thread_h 2.4mm)
    :depth thread_depth
    :base-width 1.65mm
    :crest-width 0.55mm
    :female #t
    :clearance thread_clearance))
```

Notice the symmetry: both calls pass the **exact same** `:radius outer_r`, `:pitch`, `:depth`, `:base-width`, and `:crest-width`. Adding `:female #t :clearance thread_clearance` tells Ecky to construct the matching relief ridge cutter offset radially by `thread_clearance`. Unioning that ridge cutter with the slightly oversized minor-diameter bore cylinder `(+ outer_r thread_clearance)` produces one clean internal thread cutter to subtract from `cap_blank`.

> **ISO shortcut:** When you need standard metric hardware (such as an M8 or M12 bolt hole) rather than a large container lid, Ecky also provides `(thread :iso "M8" :length 20)` and `(tapped-hole :iso "M8" :length 14)`. Both decode pitch and minor/major diameters automatically.

Reference: [thread](/docs/threads-meshes-and-procedural-ops/#thread), [tapped-hole](/docs/threads-meshes-and-procedural-ops/#tapped-hole), [helical-ridge](/docs/threads-meshes-and-procedural-ops/#helical-ridge).

## Add tactile grip flutes and verify both poses {#grip-and-poses}

Smooth round cylinders are miserable to unscrew with cold or wet fingers. Around both the lower barrel and the screw cap, a `repeat-union` loop cuts 24 shallow cylindrical flutes spaced every `15deg`:

```scheme
(grip_flutes
  (repeat-union i flute_count
    (rotate 0 0 (* i (/ 360deg flute_count))
      (translate (+ cap_outer_r 0.1mm) 0 2mm
        (cylinder 0.9mm (- cap_height 4mm))))))
```

Stopping the flutes `2 mm` short of both ends keeps the bottom chamfer crisp and prevents ragged flute tips at the rim.

![Studio render of the Knurled Threaded Filter Case in assembled closed pose](../assets/craft/05-threaded-case-assembled.png)

Toggle `print_layout` to switch between printing (cap resting flat on its roof, threads opening upward—zero supports) and assembled inspection (cap inverted 180° and threaded onto the barrel). Use `(view unscrewed_check ...)` to lift the cap in the viewport without altering export coordinates.

## Print the fit coupon before the full case {#fit-coupon}

Never wait two hours for a full enclosure just to discover your matte PLA swells 0.1 mm more than your PETG. Before slicing `05-threaded-case.ecky`, open and print its companion calibration pair: two open 8 mm tall rings sharing the exact thread geometry, pitch, and `thread_clearance` parameter.

![Studio render of the Thread Calibration Fit Coupon showing the 8 mm male and female test rings side by side](../assets/craft/05-fit-coupon.png)

<!-- example: ../examples/craft/05-fit-coupon.ecky -->

[Download Thread Calibration Fit Coupon](../examples/craft/05-fit-coupon.ecky)

Print the pair at your target layer height (0.16 mm or 0.20 mm), let both rings cool completely to room temperature, and twist them together:

- **Locks after half a turn:** increase `thread_clearance` in `+0.05 mm` steps (`0.40 mm`, `0.45 mm`).
- **Spins with noticeable lateral wobble:** decrease `thread_clearance` to `0.25–0.30 mm`.
- **Smooth, zero-slop engagement:** carry that exact number straight into `05-threaded-case.ecky`.

## Complete model {#threaded-case-source}

<!-- example: ../examples/craft/05-threaded-case.ecky -->

[Download Knurled Threaded Filter Case](../examples/craft/05-threaded-case.ecky)

## Workbench experiments {#threaded-case-experiments}

1. **Resize for a different object:** change `inner_radius` from `22` to `30` (a 60 mm interior pocket). Predict what stays invariant: wall thickness, thread pitch, thread depth, and radial clearance all remain unchanged while the barrel, flutes, cap, and print-layout spacing scale outward cleanly.
2. **Inspect thread engagement:** set `print_layout` to `false` and toggle `unscrewed_check` to watch how the male neck enters the female cap cavity.
3. **Check shell count:** run verification and confirm `two-threaded-parts` reports `2` and `closed-thread-surfaces` reports `0` non-manifold edges. Never fuse threaded mates into one part to silence a check—separate bodies are the whole point of a mechanism.
4. **Slicing note:** when exporting with `print_layout = true`, use "Split to Objects" in your slicer if you want to assign different filament colors to the barrel and cap, or configure `print.orca.json` for two-color 3MF export.
