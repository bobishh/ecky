---
id: craft-04-components-and-ports
title: Chapter 4: Components, Ports, and Assemblies
---

# Chapter 4: Components, Ports, and Assemblies

Once a design grows beyond a single part, inline geometry becomes brittle. Repeating a bracket or clip by hand multiplies magic offsets, and chaining nested `translate` and `rotate` calls to attach part B onto a side wall of part A turns every dimension tweak into a trigonometry puzzle.

Ecky solves both problems at the language level: **`define-component`** packages self-contained reusable geometry with a strict parameter contract, and **`ports` + `place-component`** mate parts face-to-face using typed coordinate frames—zero manual Euler-angle math.

![Studio render of the Modular Desk Caddy with a central bronze storage bin, slate steel side tray mated on the east rail, and sage tool hook mated on the west rail](../assets/craft/04-modular-caddy.png)

## Package closed geometry with `define-component` {#define-component}

A `define-component` block lives above `(model ...)`. It declares its name, its typed inputs with default values, optional `ports` and `verify` clauses, and the geometry expression it produces:

```scheme
(define-component tool-hook
  ((number reach 22mm) (number width 16mm) (number thickness 4mm))
  (ports
    (port mount
      :type "caddy-rail.v1"
      :frame (frame
        :origin '(0 0 0)
        :x-axis '(0 1 0)
        :z-axis '(-1 0 0))))
  (let* ((plate (box thickness width 20mm :align '(min center center)))
         (arm (translate (- thickness 0.6mm) 0 -6mm
           (box reach width thickness :align '(min center min))))
         (upturn (translate (+ thickness reach -4.6mm) 0 -6mm
           (box thickness width 14mm :align '(min center min)))))
    (union plate arm upturn)))
```

Components in Ecky are **lexically closed**. Inside `tool-hook`, the body can read only its own signature (`reach`, `width`, `thickness`), local `let*` bindings, and top-level immutable helpers. It **cannot** silently reach into the model's `(params ...)`.

That restriction is deliberate. If a component depended on an ambient global called `wall_t`, copying it into another file or publishing it to a package registry would silently break. Every dependency must travel visibly through the signature.

Reference: [define-component](/docs/components-and-ports/#define-component), [Closedness](/docs/components-and-ports/#closedness).

## Declare typed interfaces with `ports` and `frame` {#ports-and-frames}

Instead of remembering that `main_bin` has its right wall at `X = +bin_width / 2` and height `bin_height / 2`, we declare two named mounting ports directly on the part:

```scheme
(part main_bin
  (ports
    (port east-rail
      :type "caddy-rail.v1"
      :frame (frame
        :origin '(38 0 27)
        :x-axis '(0 1 0)
        :z-axis '(1 0 0)))
    (port west-rail
      :type "caddy-rail.v1"
      :frame (frame
        :origin '(-38 0 27)
        :x-axis '(0 -1 0)
        :z-axis '(-1 0 0))))
  (storage-bin :width 76mm :height 54mm))
```

Each port frame defines a right-handed local coordinate system at the mating surface:

- `:origin` is the point where the two parts meet.
- `:z-axis` is the outward normal pointing *away* from the solid.
- `:x-axis` is an in-plane reference axis orthogonal to `:z-axis` (controlling twist/roll alignment).
- `:y-axis` is derived automatically by the compiler as `z × x`.

![Technical diagram illustrating outward-facing port frames on a host bin and clip component, and :normal opposed head-to-head mating](../assets/diagrams/port-frame-mating.svg)

## Mate parts cleanly with `place-component` {#place-component}

Now look how clean the assembly becomes inside `(model ...)`:

```scheme
(part east_tray
  (place-component (side-tray :width tray_width)
    :from mount
    :to (port-ref main_bin east-rail)
    :normal opposed
    :offset '(0 0 0.35)))

(part west_hook
  (place-component (tool-hook :reach hook_reach :width hook_width)
    :from mount
    :to (port-ref main_bin west-rail)
    :normal opposed
    :offset '(0 0 0.35)))
```

Read `:normal opposed` as "bring the two outward faces head-to-head so their Z normals point directly opposite each other." The `:offset '(0 0 0.35)` backs the mated module off by `0.35 mm` along the port's local Z normal—leaving an exact mechanical clearance gap without touching any world-space X/Y coordinates!

The compiler checks two invariants automatically at compile time:

1. **Interface compatibility:** both ports must share a compatible `:type` (`"caddy-rail.v1"` or an explicit `:compatible-with` list). Trying to mate an electrical socket to a mechanical rail fails compilation immediately.
2. **Orthogonal frames:** zero-length or non-orthogonal `:x-axis` / `:z-axis` vectors are rejected before rendering ever starts.

Change `tray_width` or `hook_reach` in the controls: each attachment recomputes its own geometry and port origin while staying locked to `main_bin`'s side walls with its exact `0.35 mm` gap intact.

Reference: [ports](/docs/components-and-ports/#ports), [frame](/docs/components-and-ports/#frame), [place-component](/docs/components-and-ports/#place-component).

## Reuse across projects with Cairn packages {#cairn-packages}

Local `define-component` blocks keep one `.ecky` file clean. When a proven hinge, clip, or hardware bracket belongs in *ten* projects, publish or install it as an exact **Cairn** package and bring it into your model with `import-component`:

```scheme
(import-component rail-clip
  :package "workshop/caddy-clips"
  :version "1.2.0"
  :export "clip")
```

Cairn resolves packages against a committed `ecky.lock.edn` lockfile pointing to exact content-addressed digests in the local store. Compilation never reaches out to the network, never interprets floating semver ranges like `^1.0`, and never silently converts exact STEP-backed components into lossy meshes. See the [Live package references](/docs/components-and-ports/#live-package-references) section and the [Cairn guide](../../cairn.md) for registry publishing and lock workflows.

## Complete model {#modular-caddy-source}

<!-- example: ../examples/craft/04-modular-caddy.ecky -->

[Download Modular Desk Caddy](../examples/craft/04-modular-caddy.ecky)

## Workbench experiments {#modular-caddy-experiments}

1. **Resize attached modules:** drag `tray_width` from `48` to `70` and `hook_reach` from `22` to `34`. Because `side-tray` anchors its mounting face at local origin `'(0 0 0)`, the widening tray grows cleanly outward without ever encroaching on `main_bin`.
2. **Test type safety:** change `tool-hook`'s port `:type` from `"caddy-rail.v1"` to `"hook-rail.v2"`. Compilation immediately refuses the mismatched mate instead of silently placing geometry in the wrong spot. Restore `"caddy-rail.v1"`.
3. **Rotate with `:roll`:** add `:roll 180deg` to `west_hook`'s `place-component` call. The hook flips upside-down cleanly around the port's normal axis without disturbing its wall position.
4. **Inspect the clearance gap:** toggle the `exploded_assembly` preview view to pull both side attachments 18 mm outward, then turn it off and inspect the `0.35 mm` `clip_gap` separating the modules.
