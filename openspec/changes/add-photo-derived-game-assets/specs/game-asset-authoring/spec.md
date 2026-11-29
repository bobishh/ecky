## ADDED Requirements

### Requirement: Assemble generated meshes as rigid puppet parts
Puppet SHALL import a supported static game GLB from a selected result as one rigid part with its source transform, geometry, UVs and materials. Support SHALL include the observed Muse output with indexed triangles, normals, tangents, UVs, embedded base-color and normal textures, and core material factors. Separate inputs SHALL be independently jointable using the existing parent, pivot and motion controls. Saving and reopening a portable puppet SHALL retain those inputs.

#### Scenario: Articulate two photographed pieces
- **GIVEN** separate textured game meshes for a toy body and arm with distinct colored markings
- **WHEN** the user adds each as a part, parents the arm to the body, places the shoulder pivot, sets a swing and reopens the saved puppet
- **THEN** the exported GLB plays the arm motion about that pivot while the body stays fixed, both markings remain on the correct surfaces, and the material retains its base-color and normal textures

#### Scenario: Open an unsupported GLB for rigid assembly
- **GIVEN** a GLB using a material feature the rigid exporter cannot preserve
- **WHEN** the user adds it as a part
- **THEN** Puppet identifies the unsupported feature and preserves the existing assembly and validated original export

#### Scenario: Open a previous puppet or scan
- **GIVEN** a portable rigid puppet saved by the previous release and a legacy Object Capture run
- **WHEN** the user opens the puppet or adds that scan
- **THEN** the saved joints and motion load and the scan still resolves to its original textured OBJ

### Requirement: Build an editable parametric model against photo references
For a supported geometric shape, Ecky SHALL let the user bind selected reference views to a modeled `.ecky` template and set named feature dimensions. The resulting source and parameter snapshot SHALL own the geometry. Measured dimensions and visual estimates SHALL remain distinguishable. Unsupported shapes SHALL leave the source untouched until the user models or selects an appropriate template.

#### Scenario: Model a photographed wheel
- **GIVEN** front and side views of a wheel, a wheel template with outer radius, bore and width, and a user-measured outer diameter of 40 mm
- **WHEN** the user applies the template, confirms a bore and width and previews the model
- **THEN** the normal authoring path produces editable source with a 20 mm outer radius, an independently adjustable bore and width, and traceable dimension inputs

#### Scenario: No matching geometry
- **GIVEN** an irregular figurine and no applicable template
- **WHEN** the user requests parametric authoring
- **THEN** Ecky keeps the photos available for manual modeling and identifies any generated mesh as reference geometry

### Requirement: Export the selected parametric render
GLB export SHALL use a successful native render bound to the selected source revision, parameter values and assembled placement. It SHALL convert dimensions and axes exactly once and exclude guide geometry. A failed or outdated render SHALL be identified before export.

#### Scenario: Change one wheel dimension
- **GIVEN** a successfully rendered wheel with an outer diameter of 40 mm
- **WHEN** the user edits the radius to 25 mm, renders and exports the new version
- **THEN** the re-imported GLB has an outer diameter of 0.050 m within 0.0002 m of tessellation tolerance, the bore and width keep their chosen values, and the earlier revision still reproduces its 0.040 m diameter

#### Scenario: New parameters fail to render
- **GIVEN** a successful wheel render followed by invalid source
- **WHEN** the user requests export of the invalid revision
- **THEN** Ecky identifies the render error and offers the last successful artifact only under its own revision

### Requirement: Fit a humanoid rig to a continuous mesh
For the humanoid milestone, Puppet SHALL let a user fit a humanoid skeleton to one continuous textured mesh, adjust joint landmarks, bind skin weights and preview at least one named movement. The editable fit SHALL identify the source geometry and rest pose. Users SHALL be able to save and reopen the fit and export a self-contained skinned GLB.

#### Scenario: Fit and animate a photographed figurine
- **GIVEN** one continuous humanoid game mesh in a neutral pose
- **WHEN** the user fits the shoulders, elbows, hips, knees and ankles, binds the mesh, previews Walk, saves and reopens the fit
- **THEN** the re-imported GLB retains its textures, skeleton, valid joint indices, normalized vertex weights and named Walk clip
- **AND** on the acceptance fixture the pelvis stays attached, each foot follows its own leg and the arms move without dragging vertices marked as trouser fabric

#### Scenario: Reuse a fit after an edit
- **GIVEN** a saved fit and an image-only material edit with identical rest geometry
- **WHEN** the user reopens the fit
- **THEN** the original joints, weights and clips remain usable
- **AND** if the rest geometry or topology changes later, the fit requires rebind or weight transfer and motion verification before exporting the changed mesh as rigged

#### Scenario: Binding fails
- **GIVEN** a missing rigging tool, unsuitable pose or failed bind
- **WHEN** the user requests a skinned puppet
- **THEN** Puppet identifies the failing step, preserves the static GLB and fitted landmarks, and allows a corrected fit to be tried
