import assert from "node:assert/strict";
import test from "node:test";

import {
  hasActiveLithophaneAttachments,
  normalizeArtifactBundle,
  normalizeConfig,
  normalizeDesignOutput,
  normalizeRuntimeCapabilities,
  normalizeLastDesignSnapshot,
  normalizeMessage,
  normalizePostProcessing,
  normalizeThread,
  toContractDesignOutput,
} from "./domain";

test("normalizeDesignOutput resolves legacy defaults", () => {
  const output = normalizeDesignOutput({
    engineKind: "freecad",
  } as any);

  assert.equal(output.sourceLanguage, "legacyPython");
  assert.equal(output.geometryBackend, "freecad");
});

test("normalizeThread does not synthesize authoring context", () => {
  const thread = normalizeThread({
    engine_kind: "freecad",
    engineKind: "ecky",
    source_language: "legacyPython",
    sourceLanguage: "ecky",
    geometry_backend: "freecad",
    geometryBackend: "mesh",
  } as any);

  assert.equal("engineKind" in thread, false);
  assert.equal("sourceLanguage" in thread, false);
  assert.equal("geometryBackend" in thread, false);
});

test("normalizeThread preserves reusable blank classification", () => {
  const thread = normalizeThread({ isBlank: true } as any);

  assert.equal(thread.isBlank, true);
});

test("toContractDesignOutput preserves authoring context fields", () => {
  const contract = toContractDesignOutput({
    title: "Threaded",
    versionName: "V2",
    response: "ok",
    interactionMode: "design",
    macroCode: "(model (part body (box 1 1 1)))",
    macroDialect: "ecky",
    engineKind: "ecky",
    sourceLanguage: "ecky",
    geometryBackend: "build123d",
    uiSpec: { fields: [] },
    initialParams: {},
    postProcessing: null,
  } as any);

  assert.equal(contract.engineKind, "ecky");
  assert.equal(contract.sourceLanguage, "ecky");
  assert.equal(contract.geometryBackend, "mesh");
});

test("normalizeMessage preserves parentMessageId when present and defaults to null", () => {
  const child = normalizeMessage({
    id: "m-child",
    parentMessageId: "m-parent",
    role: "assistant",
    content: "Child version.",
    status: "success",
    timestamp: 2,
  } as any);
  const root = normalizeMessage({
    id: "m-root",
    role: "assistant",
    content: "Root version.",
    status: "success",
    timestamp: 1,
  } as any);

  assert.equal(child.parentMessageId, "m-parent");
  assert.equal(root.parentMessageId, null);
});

test("normalizeMessage migrates build123d runtime bundle to native", () => {
  const message = normalizeMessage({
    id: "m1",
    role: "assistant",
    content: "",
    status: "success",
    timestamp: 0,
    output: {
      engineKind: "ecky",
      sourceLanguage: "ecky",
      geometryBackend: "mesh",
      macroCode: "(model (part body (box 1 1 1)))",
      uiSpec: { fields: [] },
      initialParams: {},
    } as any,
    artifactBundle: {
      modelId: "model",
      sourceKind: "generated",
      contentHash: "x",
      fcstdPath: "",
      manifestPath: "",
      modelStlPath: "",
      geometryBackend: "build123d",
    } as any,
    modelManifest: null,
  } as any);

  assert.equal(message.output?.geometryBackend, "mesh");
  assert.equal(message.output?.sourceLanguage, "ecky");
});

test("normalizeMessage preserves structural verification authored checks from camelCase payloads", () => {
  const message = normalizeMessage({
    id: "m-verify",
    role: "assistant",
    content: "Version ready.",
    status: "success",
    timestamp: 0,
    output: null,
    artifactBundle: null,
    modelManifest: null,
    structuralVerification: {
      passed: false,
      summary: "Authored verify failed.",
      issues: [],
      authoredVerifyChecks: [
        {
          tag: "rib_clearance",
          status: "failed",
          message: "Gap below minimum.",
          stableNodeId: "part:rib",
          metricSource: "clearance",
          metricKey: "min-distance",
          comparator: ">=",
          expected: { kind: "number", value: 0.3 },
          actual: { kind: "number", value: 0.12 },
        },
      ],
      metrics: {
        partCount: 1,
        totalVolume: 1,
        totalArea: 1,
        bbox: null,
        modelStlSizeBytes: 1,
        modelStlTriangleCount: 1,
        modelStlComponentCount: 1,
        modelStlNonManifoldEdgeCount: 0,
        modelStlOverhangTriangleCount: 0,
        modelStlOverhangRatio: 0,
      },
      verifierStatus: "ok",
      verifierSource: "rust_structural",
    },
  } as any);

  assert.equal(message.structuralVerification?.authoredVerifyChecks?.length, 1);
  assert.deepEqual(message.structuralVerification?.authoredVerifyChecks?.[0], {
    tag: "rib_clearance",
    status: "failed",
    severity: "error",
    message: "Gap below minimum.",
    intent: null,
    condition: null,
    conditionResult: null,
    skipReason: null,
    stableNodeId: "part:rib",
    metricSource: "clearance",
    metricKey: "min-distance",
    comparator: ">=",
    expected: { kind: "number", value: 0.3 },
    actual: { kind: "number", value: 0.12 },
  });
});

test("normalizeMessage does not translate snake_case transport fields in the frontend", () => {
  const message = normalizeMessage({
    id: "m-snake",
    role: "assistant",
    content: "",
    status: "success",
    timestamp: 0,
    structural_verification: {
      passed: false,
      summary: "snake payload",
      issues: [],
    },
    model_manifest: {
      modelId: "snake-model",
      schemaVersion: 1,
      sourceKind: "generated",
      engineKind: "ecky",
      sourceLanguage: "ecky",
      geometryBackend: "mesh",
      document: { title: "snake" },
      parts: [],
      parameterGroups: [],
      controlPrimitives: [],
      controlRelations: [],
      controlViews: [],
      previewViews: [],
      advisories: [],
      selectionTargets: [],
      taggedAnchors: {},
      warnings: [],
      enrichmentState: { status: "none", proposals: [] },
    },
  } as any);

  assert.equal(message.structuralVerification, null);
  assert.equal(message.modelManifest, null);
});

test("normalizeArtifactBundle preserves topology target alias ids", () => {
  const bundle = normalizeArtifactBundle({
    modelId: "model",
    sourceKind: "generated",
    contentHash: "x",
    fcstdPath: "",
    manifestPath: "",
    modelStlPath: "",
    edgeTargets: [
      {
        targetId: "body:edge:0-0-0_10-0-0",
        durableTargetId: "body:node:42:edge:0-0-0_10-0-0",
        canonicalTargetId: "body:edge:0:0-0-0_10-0-0",
        aliasIds: ["body:edge:0:0-0-0_10-0-0"],
      },
    ],
    faceTargets: [
      {
        targetId: "body:face:0-0-10:100",
        durableTargetId: "body:node:42:face:0-0-10:100",
        canonicalTargetId: "body:face:5:0-0-10:100",
        aliasIds: ["body:face:5:0-0-10:100"],
      },
    ],
  } as any);

  assert.ok(bundle.edgeTargets?.[0]);
  assert.ok(bundle.faceTargets?.[0]);
  assert.equal(
    bundle.edgeTargets[0].durableTargetId,
    "body:node:42:edge:0-0-0_10-0-0",
  );
  assert.equal(
    bundle.faceTargets[0].durableTargetId,
    "body:node:42:face:0-0-10:100",
  );
  assert.equal(
    bundle.edgeTargets[0].canonicalTargetId,
    "body:edge:0:0-0-0_10-0-0",
  );
  assert.equal(
    bundle.faceTargets[0].canonicalTargetId,
    "body:face:5:0-0-10:100",
  );
  assert.deepEqual(bundle.edgeTargets[0].aliasIds, [
    "body:edge:0:0-0-0_10-0-0",
  ]);
  assert.deepEqual(bundle.faceTargets[0].aliasIds, ["body:face:5:0-0-10:100"]);
});

test("normalizeArtifactBundle preserves the backend's capture preview path", () => {
  const bundle = normalizeArtifactBundle({
    modelId: "persisted-model",
    sourceKind: "generated",
    contentHash: "persisted",
    fcstdPath: "",
    manifestPath: "/runtime/manifest.json",
    modelStlPath: "/runtime/generated-capture/scan/source.stl",
  } as any);

  assert.equal(bundle.modelStlPath, "/runtime/generated-capture/scan/source.stl");
});

test("normalizeMessage preserves durable topology target ids on manifest", () => {
  const sourceManifest = {
    modelId: "model",
    sourceKind: "generated",
    contentHash: "x",
    fcstdPath: "",
    manifestPath: "",
    modelStlPath: "",
    document: {
      documentName: "Doc",
      documentLabel: "Doc",
      sourcePath: null,
      objectCount: 1,
      warnings: [],
    },
    parts: [],
    parameterGroups: [],
    controlPrimitives: [],
    controlRelations: [],
    controlViews: [],
    advisories: [],
    selectionTargets: [
      {
        targetId: "body:edge:0-0-0_10-0-0",
        durableTargetId: "body:node:42:edge:0-0-0_10-0-0",
        canonicalTargetId: "body:edge:0:0-0-0_10-0-0",
        aliasIds: ["legacy-edge"],
        partId: "body",
        viewerNodeId: "Body001",
        label: "Body Edge",
        kind: "edge",
        editable: true,
        parameterKeys: [],
        primitiveIds: [],
        viewIds: [],
      },
    ],
    measurementAnnotations: [],
    taggedAnchors: {
      mountingTop: {
        kind: "face",
        authoredSelector: "target-id:body:edge:0-0-0_10-0-0",
        target: "body",
        targetIds: ["body:edge:0-0-0_10-0-0"],
        durableTargetIds: ["body:node:42:edge:0-0-0_10-0-0"],
        canonicalTargetIds: ["body:edge:0:0-0-0_10-0-0"],
        aliasIds: ["legacy-edge"],
      },
    },
    warnings: [],
    enrichmentState: { status: "none", proposals: [] },
  };
  const message = normalizeMessage({
    id: "m1",
    role: "assistant",
    content: "",
    status: "success",
    timestamp: 0,
    output: null,
    artifactBundle: null,
    modelManifest: sourceManifest as any,
  } as any);

  assert.equal(
    message.modelManifest?.selectionTargets?.[0]?.durableTargetId,
    "body:node:42:edge:0-0-0_10-0-0",
  );
  assert.equal(
    message.modelManifest?.taggedAnchors?.mountingTop?.durableTargetIds?.[0],
    "body:node:42:edge:0-0-0_10-0-0",
  );
  assert.notEqual(
    message.modelManifest?.taggedAnchors?.mountingTop?.targetIds,
    sourceManifest.taggedAnchors.mountingTop.targetIds,
  );
});

test("normalizeLastDesignSnapshot migrates build123d runtime bundle to native", () => {
  const snapshot = normalizeLastDesignSnapshot({
    design: {
      engineKind: "ecky",
      sourceLanguage: "ecky",
      geometryBackend: "mesh",
      macroCode: "(model (part body (box 1 1 1)))",
      uiSpec: { fields: [] },
      initialParams: {},
    },
    artifactBundle: {
      modelId: "model",
      sourceKind: "generated",
      contentHash: "x",
      fcstdPath: "",
      manifestPath: "",
      modelStlPath: "",
      geometryBackend: "build123d",
    },
    modelManifest: null,
  } as any);

  assert.equal(snapshot?.design?.geometryBackend, "mesh");
  assert.equal(snapshot?.design?.sourceLanguage, "ecky");
});

test("normalizeRuntimeCapabilities accepts legacy mesh alias and returns mesh only", () => {
  const normalized = normalizeRuntimeCapabilities({
    freecad: {
      available: true,
      detail: "FreeCAD ready",
      path: "/tmp/freecadcmd",
    },
    build123d: {
      available: true,
      detail: "BUILD123D ready",
      path: "/tmp/python3",
    },
    directOcct: {
      available: true,
      detail: "Direct OCCT ready",
      path: "/tmp/include",
    },
    eckyRust: { available: true, detail: "NATIVE ready", path: "/tmp/mesh" },
    recommendedAuthoringContext: {
      engineKind: "ecky",
      sourceLanguage: "ecky",
      geometryBackend: "mesh",
    },
  } as any);

  assert.equal(normalized.directOcct.detail, "Direct OCCT ready");
  assert.equal(normalized.mesh.detail, "NATIVE ready");
  assert.equal(normalized.recommendedAuthoringContext.engineKind, "ecky");
  assert.equal(normalized.recommendedAuthoringContext.sourceLanguage, "ecky");
  assert.equal(normalized.recommendedAuthoringContext.geometryBackend, "mesh");
});

test("normalizeRuntimeCapabilities gives internal direct OCCT safe fallback", () => {
  const normalized = normalizeRuntimeCapabilities({
    freecad: { available: false, detail: "missing" },
    build123d: { available: false, detail: "missing" },
    mesh: { available: true, detail: "bundled" },
  } as any);

  assert.equal(normalized.directOcct.available, false);
  assert.equal(normalized.directOcct.detail, "Unavailable");
});

test("normalizePostProcessing lifts legacy displacement into a lithophane attachment", () => {
  const normalized = normalizePostProcessing({
    displacement: {
      imageParam: "image_path",
      projection: "planar",
      depthMm: 2.5,
      invert: true,
    },
  });

  assert.ok(normalized);
  assert.equal(normalized?.lithophaneAttachments?.length, 1);
  assert.deepEqual(normalized?.lithophaneAttachments?.[0], {
    id: "legacy-image-path",
    enabled: true,
    source: { kind: "param", imageParam: "image_path" },
    targetPartId: "",
    placement: {
      mode: "partSidePatch",
      side: "front",
      projection: "planar",
      widthMm: 0,
      heightMm: 0,
      offsetXMm: 0,
      offsetYMm: 0,
      rotationDeg: 0,
      overflowMode: "contain",
      bleedMarginMm: 0,
    },
    relief: {
      depthMm: 2.5,
      invert: true,
    },
    color: {
      mode: "mono",
      channelThicknessMm: 0.4,
    },
  });
});

test("hasActiveLithophaneAttachments ignores disabled attachments", () => {
  assert.equal(
    hasActiveLithophaneAttachments({
      lithophaneAttachments: [
        {
          id: "off",
          enabled: false,
          source: { kind: "file", imagePath: "/tmp/x.png" },
          targetPartId: "",
          placement: {
            mode: "partSidePatch",
            side: "front",
            projection: "auto",
          },
          relief: { depthMm: 1, invert: false },
          color: { mode: "mono", channelThicknessMm: 0.4 },
        },
      ],
    }),
    false,
  );
});

test("normalizeConfig defaults STT language to en-US when voice config is missing", () => {
  const config = normalizeConfig({
    engines: [],
    selectedEngineId: "",
  } as any);

  assert.equal(config.voice.sttLanguageCode, "en-US");
  assert.equal(config.voice.sttEngine, "local");
});

test("normalizeConfig only enables remote dictation for an explicit NVIDIA preference", () => {
  for (const sttEngine of [undefined, "unknown", "local", "nvidia"]) {
    const config = normalizeConfig({
      engines: [],
      selectedEngineId: "",
      voice: { sttLanguageCode: " uk-UA ", sttEngine },
    } as any);
    assert.deepEqual(config.voice, {
      sttLanguageCode: "uk-UA",
      sttEngine: sttEngine === "nvidia" ? "nvidia" : "local",
    });
  }
});

test("normalizeConfig materializes muted audio defaults when microwave config is missing", () => {
  const config = normalizeConfig({
    engines: [],
    selectedEngineId: "",
    microwave: null,
  } as any);

  assert.deepEqual(config.microwave, {
    humId: null,
    dingId: null,
    muted: false,
  });
});

test("normalizeConfig preserves configured STT language code", () => {
  const config = normalizeConfig({
    engines: [],
    selectedEngineId: "",
    voice: { sttLanguageCode: "ru-RU" },
  } as any);

  assert.equal(config.voice.sttLanguageCode, "ru-RU");
});

test("normalizeConfig keeps a missing Grok model selection blank", () => {
  const config = normalizeConfig({
    engines: [],
    selectedEngineId: "",
    providerModels: { codex: "gpt-6", agy: "" },
  } as any);

  assert.deepEqual(config.providerModels, {
    codex: "gpt-6",
    agy: "",
    grok: "",
  });
});

test("normalizeConfig preserves CAD text font path", () => {
  const config = normalizeConfig({
    engines: [],
    selectedEngineId: "",
    cadTextFontPath: "/System/Library/Fonts/Supplemental/Arial Black.ttf",
  } as any);

  assert.equal(
    config.cadTextFontPath,
    "/System/Library/Fonts/Supplemental/Arial Black.ttf",
  );
});
