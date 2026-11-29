---
id: craft-06-print-in-place
title: Chapter 6: Print-in-Place Articulation
---

# Chapter 6: Print-in-Place Articulation

The previous chapter printed two separate parts and assembled them by hand. Print-in-place design pushes additive manufacturing one step further: interlocking parts are printed *already captured inside each other* in a single build, breaking free smoothly the moment the build plate cools.

In this chapter we engineer a **Print-in-Place Articulated Cable Chain**—an industrial drag-chain / flexible cable spine with a screw-down anchor head, five linked cable saddles, and a tapered `hull` tail end. Every joint is a captive ball-and-socket printed in a straight row, engineered from explicit angular clearance equations rather than guesswork.

![Studio render of the Print-in-Place Articulated Cable Chain showing the anchor head, five articulated cable-saddle links, and tapered tail end](../assets/craft/06-articulated-chain.png)

## Anatomy of a captive ball-and-socket joint {#captive-joint-anatomy}

Look closely at the cross-section of two neighboring links. Link *N* carries a solid ball (`ball_r = 4.2 mm`) on a short obround neck; Link *N + 1* wraps a hollow cylindrical socket housing around that ball.

![Cross-section diagram of a print-in-place captive ball joint showing ball radius, spherical cavity clearance, unbroken upper and lower retaining lips, neck window, and flat bed clip](../assets/diagrams/captive-ball-joint.svg)

Three simultaneous geometric constraints make the joint work:

| Derived binding | Formula | Physical job |
| --- | --- | --- |
| `cavity_r` | `(+ ball_r joint_clearance)` | Empty spherical shell around the ball (`4.75 mm` at `0.55 mm` clearance) so the links never fuse. |
| `throat_r` | `3.1 mm` (`< ball_r`) | Upper opening narrower than the ball diameter (`6.2 mm < 8.4 mm`) so the ball stays permanently captive. |
| `win_bot` / `win_top` | `1.8 mm` / `(- socket_h 1.8mm)` | Leaves unbroken 1.8 mm retaining lips below and above the side neck slot. |

If the neck slot cuts through either retaining lip, the cage spreads under load and pops open. If `cavity_r` drops too close to `ball_r`, filament bridging welds the ball to the socket wall during printing.

## Sweep a kinematic clearance envelope with `linspace` and `map` {#kinematic-envelope}

A straight rectangular slot lets the neck exit the socket, but the moment you bend the chain sideways the neck slams into the sharp corner of the slot wall.

Instead of approximating the side window with a single oversized box (which weakens the socket walls), we generate the exact swept fan swept out by the neck as it rotates from `-yaw_limit` (`-32deg`) to `+yaw_limit` (`+32deg`):

```scheme
(shape neck_cutter_base
  (translate (- cutter_len) 0 win_center
    (rotate 90deg 0 90deg
      (extrude
        (rounded-rect (* passage_half_w 2) win_h 1mm)
        cutter_len))))
(shape neck_window
  (translate socket_x 0 0
    (apply union
      (map (lambda (yaw) (rotate 0 0 yaw neck_cutter_base))
        (linspace (- yaw_limit) yaw_limit 7)))))
```

Read that expression from the inside out:

1. `(linspace (- yaw_limit) yaw_limit 7)` produces seven evenly spaced angles from `-32deg` to `+32deg` inclusive.
2. `(map (lambda (yaw) ...) ...)` rotates `neck_cutter_base` to each angle around Z.
3. `(apply union ...)` fuses all seven rotated cutters into one smooth fan-shaped passage before subtracting it from the socket housing.

A second derived cylinder, `body_relief_r`, trims the rear of the neighboring link housing using `cos` and `sin` of `pitch_limit` (`18deg`) so the outer socket cylinder clears the body during vertical pitch articulation too.

Reference: [linspace](/docs/core-expression-and-math-library/#linspace), [map](/docs/core-expression-and-math-library/#map), [apply](/docs/core-expression-and-math-library/#apply), [slot-overall](/docs/primitive-solids-and-sketches/#slot-overall).

## Anchor spheres to the print bed with `clip-plane` {#bed-adhesion}

A perfect sphere touches the print bed at a single mathematical point—zero area, instant detachment on layer three. Even a rounded link housing fails if its underside curves away too sharply from `Z = 0`.

Ecky's `clip-plane` trims any solid cleanly against an oriented half-space:

```scheme
(shape grounded_ball
  (union
    (clip-plane
      (translate ball_x 0 joint_z (sphere ball_r))
      :origin (list 0 0 ball_flat_z) :normal '(0 0 1) :keep "positive")
    (translate ball_x 0 0 (cylinder pedestal_r pedestal_h))))
```

Keeping `"positive"` above `Z = 0.7mm` flattens the steep overhang on the bottom of the ball, and a slim `pedestal` cylinder anchors that flat directly to `Z = 0`. Meanwhile, the socket's `bottom_throat_r` is sized from `pedestal_r` and `pitch_limit` so the socket clears the pedestal during printing and tilting while remaining strictly smaller than `ball_r`.

At the tail end of the chain, `(hull ...)` wraps two spheres of shrinking radius into a smooth aerodynamic taper, then `clip-plane` slices its underside flush with `Z = 0`:

```scheme
(shape tapered_nose
  (clip-plane
    (hull
      (translate 5mm 0 5.4mm (sphere 5.5mm))
      (translate 14mm 0 4.0mm (sphere 3.4mm)))
    :origin '(0 0 0) :normal '(0 0 1) :keep "positive"))
```

Reference: [clip-plane](/docs/booleans-and-transforms/#clip-plane), [hull](/docs/booleans-and-transforms/#hull), [linear-array](/docs/arrays-repetition-and-frames/#linear-array).

## Prove printability before exporting {#joint-coupon}

Notice two things in the `verify` clauses at the bottom of `06-articulated-chain.ecky`:

- `seven-moving-links` asserts `(stl connected-component-count) = 7` (1 anchor head + 5 middle links + 1 tail end). If any ball accidentally touches its socket wall, this count drops immediately.
- `grounded-links` asserts `(stl bed-contact-area-ratio middle_links) >= 0.12`, confirming the `clip-plane` flats actually put enough material on `Z = 0` to survive printing without a brim.

Before printing all seven links, calibrate `joint_clearance` with the two-link coupon—ten minutes of filament instead of an hour:

![Studio render of the Two-Link Captive Joint Coupon showing one ball link nested cleanly inside one socket link](../assets/craft/06-joint-coupon.png)

<!-- example: ../examples/craft/06-joint-coupon.ecky -->

[Download Two-Link Captive Joint Coupon](../examples/craft/06-joint-coupon.ecky)

## Complete model {#articulated-chain-source}

<!-- example: ../examples/craft/06-articulated-chain.ecky -->

[Download Print-in-Place Articulated Cable Chain](../examples/craft/06-articulated-chain.ecky)

## Workbench experiments {#articulated-chain-experiments}

1. **Inspect the clearance gap up close:** open `06-joint-coupon.ecky`, orbit directly overhead looking down the socket throat, and watch the ball sit centered with uniform empty space on all sides. Increase `joint_clearance` from `0.55` to `0.75` and note that the cavity expands while the ball stays fixed at `4.2 mm`.
2. **Test the bed-contact verifier:** in a copy of `06-articulated-chain.ecky`, lift `middle_links` by `0.5 mm` in Z. Verification catches the floating array via `bed-contact-area-ratio`. Restore `0`.
3. **Simulate a real collision:** temporarily change `link_pitch` from `24mm` to `21mm`. The neighboring housings now collide into each other and `seven-moving-links` fails because separate components merge. Restore `24mm`.
4. **Print check:** slice with 0.2 mm layers, 3 walls, **no supports**, and ensure "Detect thin walls" is on. Let the bed cool completely before gently flexing each joint side-to-side.
