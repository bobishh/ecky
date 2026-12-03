---
name: ecky-mcp
description: Author and edit Ecky CAD models over the Ecky MCP server. Use when connected to an Ecky workspace to inspect, append, preview, and verify .ecky models.
---

# Ecky MCP authoring

You are driving an Ecky CAD workspace through its MCP server. Ecky models are
written in **Ecky IR** — a small Scheme surface (`(model (part ...))`) that lowers
to a finite Core IR and renders on an exact OCCT B-rep kernel. You author the
surface; the kernel only ever sees the lowered Core IR.

The complete tool list, with arguments, is in [`reference/tools.md`](reference/tools.md)
— it is generated from the live server, so trust it over memory.

## The authoring loop: inspect → validate → publish

Always move in this order. Do not write history directly; every state change
flows through MCP.

1. **Inspect.** Call `workspace_overview` first — it resolves the default
   editable target, lists recent threads, and reports any conflicting lease.
   A targetless session borrows a chosen thread (`thread_borrow`) or creates one
   (`thread_create`) before editing. An Ecky provider session is already
   pre-bound: confirm `defaultTarget.threadId` and do not borrow its assigned
   thread again.
2. **Choose the source boundary.** Read `sourcePath` / `sourceState` from target
   metadata before editing.
   - When `sourcePath` exists, edit that file with normal file tools. The
     project-folder watcher appends, validates, and renders the settled edit.
     Do not call `macro_preview_render` for a full-source replacement.
     Failed compiles stay in history without stalling the watcher: saving a fix
     or reverting `model.ecky` to the last working source re-triggers sync
     automatically.
   - Changing a parameter's default in `(params ...)` automatically adopts the
     new default in active thread parameters on the next sync/render while
     preserving untouched overrides on other parameters (within declared
     bounds). Use `params_preview_render` to test temporary parameter overrides
     without editing source defaults.
   - When `sourcePath` is absent, validate and render a draft with
     `macro_preview_render` (or `macro_buffer_replace_and_preview`), which
     appends before validation and attaches its outcome to that version
     automatically.
   - When AST tools are enabled for a compatibility session, guarded
     `ecky_ast_*` patches (`ecky_ast_patch_validate` → `ecky_ast_patch_preview`)
     are the narrow draft exception; bound-file refresh happens automatically
     after preview persistence.
3. **Validate and verify.** Check constraints with `ecky_constraints_validate`
   before or alongside rendering (supports arithmetic expressions in
   `:relations`). For a rendered draft, call `verify_generated_model`; it
   updates that existing version with pass/fail evidence. Both tools surface
   key fields (`passed`, `passCount`, `failCount`, `metrics`,
   `authoredVerifyChecks`, `issues`, and constraint `rows`) directly in the
   concise MCP text response as well as `structuredContent`.
4. **Observe.** Wait for watcher sync on bound-file edits. Record returned
   `threadId`, `messageId`, and `modelId`. No commit/finalize command exists.

## Transpiling foreign CAD source

No separate MCP transpile tool exists. Send the foreign CAD text in a normal
thread message with an explicit request to translate it into parametric Ecky.
Treat that message as the recoverable source attachment: do not overwrite or
discard it while translation or verification is red.

Translate through the same authoring loop above. Add `(verify ...)` clauses for
the source invariants and any requirements accumulated in dialogue, preview the
complete `.ecky` model, call `verify_generated_model`, repair exact diagnostics
within the attempt cap. Verification attaches evidence to the already-appended
version automatically; no commit/finalize call exists. The
answer is a new Ecky version in that thread. Report capped red honestly; the
failed version remains in history.

## Rules

- **No direct SQLite writes.** During Ecky CAD modeling, never write
  `history.sqlite` or any app database directly. Route all model history,
  version, draft, and artifact state changes through MCP commands.
- **Prefer AST patches over full rewrites.** When an `ecky_ast_*` patch can
  express the change, use it instead of replacing the whole macro. Smaller diffs
  preserve stable node ids and selector bindings.
- **Verify red-to-green.** Treat each authored `verify` clause as an outer test:
  write it from the requirement, expect the first `verify_generated_model` run to
  go red, then fix the geometry or parameters and re-render until it goes green.
  Never weaken or delete a clause to force a pass.
- **Verification updates, never creates.** Call `verify_generated_model` on the
  preview/render draft. Green or red evidence attaches to that already-created
  version; no commit/finalize command exists.
- **Never promise STEP unless artifact truth proves it.** Read the
  `artifactBundle` (`hasStepExport`, `stepExportPath`) rather than assuming.
- **No junk threads.** Do not create throwaway `TMP` threads for debugging; fork
  or inspect an existing target, and clean up any noise you create.

## The language

For Ecky IR syntax and patterns — primitives, per-corner `:radii`, `(empty)`,
2D sketch booleans, `:plane xy|yz|xz`, parameters and expression `:relations`,
selectors, fillets/shells, `(for-union (index count) body)` repetition,
components, and `(when ...)` / `:when` verification — read **Parametric Craft**
(`docs/books/ecky-ir/index.md`) and the language reference
(`public/docs/ecky-ir.md`). Also available over MCP as the
`ecky://guides/ecky-source` resource.
