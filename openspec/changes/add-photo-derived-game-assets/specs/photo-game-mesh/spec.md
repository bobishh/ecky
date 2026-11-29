## ADDED Requirements

### Requirement: Select photos independently of scan readiness
Capture SHALL accept a user-selected set of views of one subject from disk or from a capture manifest. The Muse action SHALL be available for four distinct usable views without requiring local Object Capture availability, overlap or a completed scan. The local reconstruction action SHALL retain its own evidence rules.

#### Scenario: Four sparse views of a toy
- **GIVEN** front, back, left and right photos of a toy and no completed scan
- **WHEN** the user selects the four files for a game mesh
- **THEN** Capture shows all four views and can start a Muse request even on a host without Apple Object Capture
- **AND** four frames alone cannot satisfy local Object Capture's 20-frame requirement

#### Scenario: Use a subset from a capture run
- **GIVEN** a run with 24 accepted frames
- **WHEN** the user selects four of those frames for Muse
- **THEN** the request binds exactly those four digests and the original run retains all 24

#### Scenario: Unreadable or duplicate photo
- **GIVEN** a selection that includes duplicate bytes and a photo the host cannot decode
- **WHEN** Capture prepares the selection
- **THEN** it identifies the duplicate and failed file, retains the other views and lets the user revise the selection before sending anything

### Requirement: Explicit transfer of selected views
Rust SHALL bind each generation to the selected views, receiving provider, requested quality and target run. Before dispatch the user SHALL see which photos will leave the device and that generation uses their Muse subscription. Transmitted derivatives SHALL preserve orientation and omit location metadata. A local scan SHALL remain local even when it fails.

#### Scenario: Start with rotated phone photos
- **GIVEN** four supported phone images with orientation and GPS metadata
- **WHEN** the user confirms the displayed photos and Muse quality
- **THEN** the adapter submits four correctly oriented derivatives with location metadata removed and the original files retain their digests

#### Scenario: Cancel before dispatch
- **GIVEN** the user has selected views or received a local scan failure
- **WHEN** they close the remote generation action without starting it
- **THEN** the provider receives zero photos and zero generation jobs

### Requirement: Generate a traceable static asset
The Muse adapter SHALL use all selected views for one prepared reference and use that reference at its provider-issued location in the same run for 3D generation. It SHALL record input membership, reference, actual variant and validated mesh as distinct facts. The UI SHALL identify the result as generated and its scale as approximate.

#### Scenario: Inspect the generated object
- **GIVEN** a successful reference tool result conditioned on four selected views and a successful asset tool result
- **WHEN** the GLB passes validation
- **THEN** Capture shows the prepared reference and an orbitable textured mesh, records both digests and offers export for that run
- **AND** the user can compare the back of the mesh with the original back view before accepting its likeness

#### Scenario: Missing tool or incomplete input set
- **GIVEN** the CLI lacks asset generation, the requested variant is unavailable, or only one of four selected views can be accounted for
- **WHEN** the adapter resolves the attempt
- **THEN** Capture identifies the specific limitation and keeps the selected photos available for correction or retry
- **AND** it does not claim a four-view result or silently submit a second variant

### Requirement: Recover an accepted generation
Rust SHALL persist attempt identity and any reported provider job ID, reconcile status on reopen, and suppress duplicate dispatch or publication. Local cancellation SHALL stop progress for that attempt. Recovery SHALL distinguish a known job, an uncertain submission and an attempt known to have failed before submission.

#### Scenario: Double click, then restart after acceptance
- **GIVEN** the user clicks Generate twice and Muse reports a job ID before download
- **WHEN** Ecky restarts and the user retries
- **THEN** Rust checks or downloads that job and publishes at most one result for the original attempt

#### Scenario: Cancellation followed by a late result
- **GIVEN** a cancelled job for project A and a new active selection in project B
- **WHEN** the cancelled job later reports success
- **THEN** neither project's current result is replaced by the late response

#### Scenario: Submission outcome unknown
- **GIVEN** a disconnected run that may have submitted a job without recording an ID
- **WHEN** the user reopens Capture
- **THEN** Ecky reports the uncertainty and offers a distinct new-generation action without automatically spending more allowance

### Requirement: Portable export with truthful geometry provenance
Capture SHALL validate mesh data and required resources before marking a result exportable. A self-contained source GLB SHALL export byte-for-byte. Geometry, UVs and image content SHALL survive supported sidecar packaging. Generated surfaces SHALL be ineligible as observed evidence in Guided CAD. A user-entered scale SHALL retain its origin.

#### Scenario: Reopen and export offline
- **GIVEN** a validated GLB with embedded textures and an unavailable provider
- **WHEN** the user reopens the run, previews the mesh and exports the original
- **THEN** the exported GLB has the stored digest and renders offline with its textures

#### Scenario: Provider returns a preview or broken package
- **GIVEN** a previous successful mesh and an attempt returning only a PNG, invalid geometry or an unresolved required texture
- **WHEN** the adapter checks the new result
- **THEN** the attempt reports the missing or invalid resource and the previous export stays available

#### Scenario: Supply one measured dimension
- **GIVEN** a generated toy of unknown physical size and a measured height of 100 mm
- **WHEN** the user scales it for assembly
- **THEN** the assembly records the user-supplied height, the original GLB remains retrievable, and inferred surfaces acquire no measured-scan provenance
