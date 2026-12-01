import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import ConfigPanel from '../../src/lib/ConfigPanel.svelte';
import type { AppConfig, RuntimeCapabilities } from '../../src/lib/types/domain';

vi.mock('../../src/lib/VertexGenie.svelte', () => ({
  default: () => {},
}));

vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: vi.fn(),
  save: vi.fn(),
}));

vi.mock('../../src/lib/tauri/client', () => ({
  formatBackendError: (err: unknown) => String(err),
  getAppLogs: vi.fn(async () => []),
  getDesignSystemPrompt: vi.fn(async () => ''),
  getMcpServerStatus: vi.fn(async () => null),
  exportEckyMcpSkillZip: vi.fn(async () => ''),
  listAgentModels: vi.fn(async () => ({ models: [] })),
  listProviderModels: vi.fn(async () => ({ models: [] })),
  saveRecordedAudio: vi.fn(async () => ''),
  uploadAsset: vi.fn(async () => ({ id: 'a1' })),
}));

function makeConfig(): AppConfig {
  return {
    engines: [],
    selectedEngineId: '',
    freecadCmd: '',
    projectsRoot: '',
    assets: [],
    microwave: null,
    mcp: {
      port: null,
      maxSessions: null,
      mode: 'passive',
      primaryAgentId: null,
      promptTimeoutSecs: 1800,
      eckyAstAuthoring: false,
      autoAgents: [],
    },
    hasSeenOnboarding: true,
    connectionType: null,
    defaultEngineKind: 'eckyIrV0',
    defaultSourceLanguage: 'eckyIrV0',
    defaultGeometryBackend: 'eckyRust',
    maxGenerationAttempts: 3,
    maxVerifyAttempts: 2,
    theme: 'midnight',
    experimentalModules: {
      fem: false,
      sketch: false,
      capture: false,
      freecad: false,
    },
  } as unknown as AppConfig;
}

function makeCapabilities(appVersion: string, gitCommit: string): RuntimeCapabilities {
  const ok = { available: true, detail: 'available', path: null };
  return {
    freecad: { available: false, detail: 'missing', path: null },
    build123d: { available: false, detail: 'removed', path: null },
    directOcct: ok,
    mesh: ok,
    recommendedAuthoringContext: {
      engineKind: 'eckyIrV0',
      sourceLanguage: 'eckyIrV0',
      geometryBackend: 'eckyRust',
    },
    compiledModules: { fem: true, sketch: true, capture: true, freecad: false },
    externalBackends: [],
    appVersion,
    gitCommit,
  };
}

describe('ConfigPanel build version and commit hash', () => {
  it('shows backend appVersion and gitCommit in the Settings sidebar and APP runtime status', async () => {
    render(ConfigPanel, {
      props: {
        config: makeConfig(),
        runtimeCapabilities: makeCapabilities('0.2.0', '3ba27a9'),
      },
    });

    const sidebarStamp = screen.getByTestId('settings-build-version');
    expect(sidebarStamp.textContent).toContain('v0.2.0 (3ba27a9)');

    await fireEvent.click(screen.getByRole('button', { name: 'APP' }));
    const runtimeBuild = screen.getByTestId('settings-runtime-build');
    expect(runtimeBuild.textContent).toContain('BUILD: v0.2.0 (3ba27a9)');
  });

  it('falls back to compile-time Vite build info when runtimeCapabilities is absent', () => {
    render(ConfigPanel, {
      props: {
        config: makeConfig(),
        runtimeCapabilities: null,
      },
    });

    const sidebarStamp = screen.getByTestId('settings-build-version');
    expect(sidebarStamp.textContent).toContain('v0.1.0-test (testsha)');
  });
});
