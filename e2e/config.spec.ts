import { test, expect } from '@playwright/test';

test.describe('Configuration Panel', () => {
  test('Given legacy voice settings When a pack download fails Then retry, offline language switching and removal stay available', async ({ page }) => {
    test.setTimeout(60_000);
    await page.addInitScript(() => {
      const config = {
        engines: [], selectedEngineId: '', connectionType: 'api_key', hasSeenOnboarding: true,
        voice: { sttLanguageCode: 'en-US' },
      };
      const capabilities = {
        mesh: { available: true, detail: 'bundled', path: null },
        recommendedAuthoringContext: { engineKind: 'ecky', sourceLanguage: 'ecky', geometryBackend: 'mesh' },
      };
      let installed = false;
      const downloads: string[] = [];
      (window as any).__DOWNLOADS__ = downloads;
      window.__TAURI_INTERNALS__ = window.__TAURI_INTERNALS__ || {};
      window.__TAURI_INTERNALS__.transformCallback = () => 1;
      window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
        if (cmd === 'get_boot_projection') return { config, history: [], workspace: null, selectedPartId: null };
        if (cmd === 'get_boot_runtime_projection') return { config, capabilities };
        if (cmd === 'get_agent_activity') return { events: [], latestCursor: 0 };
        if (cmd === 'open_external_url') {
          (window as any).__OPENED_LICENSE__ = args.url;
          return null;
        }
        if (cmd === 'save_config_projection') {
          (window as any).__SAVED_VOICE__ = structuredClone(args?.config.voice);
          return { config: args?.config, capabilities };
        }
        if (cmd === 'get_dictation_pack' || cmd === 'install_dictation_pack' || cmd === 'remove_dictation_pack') {
          if (cmd === 'install_dictation_pack') {
            downloads.push(args?.languageCode);
            if (downloads.length === 1) throw { code: 'persistence', message: 'Download interrupted. Try again.' };
            installed = true;
          }
          if (cmd === 'remove_dictation_pack') installed = false;
          const language = args?.languageCode === 'ru-Latn' ? null : args?.languageCode.split('-')[0];
          if (args?.languageCode === 'en-GB') {
            await new Promise<void>(resolve => { (window as any).__DELAYED_STATUS__ = resolve; });
          }
          return { installed, downloadBytes: 35_337_796, language, model: 'TinyASR' };
        }
        if (cmd === 'plugin:event|listen') return 1;
        if (['get_history', 'get_active_agent_sessions', 'get_agent_terminal_snapshots', 'get_app_logs', 'list_models'].includes(cmd)) return [];
        return null;
      };
    });

    await page.goto('/');
    await page.getByRole('button', { name: 'Settings' }).click();
    const settings = page.locator('[data-window-id="settings"]');
    await settings.getByRole('button', { name: 'APP', exact: true }).click();
    const engine = settings.getByLabel('Dictation engine');
    const language = settings.getByLabel('STT LANGUAGE CODE');
    const pack = settings.getByRole('region', { name: 'Offline speech pack' });
    await expect(engine).toHaveValue('local');
    await expect(language).toHaveValue('en-US');
    await expect(pack).toContainText('35.3 MB');
    await expect(pack).toContainText('Not installed');
    for (const name of ['TinyASR license', 'Silero VAD license']) {
      const link = pack.getByRole('link', { name });
      const href = await link.getAttribute('href');
      await link.click();
      expect(await page.evaluate(() => (window as any).__OPENED_LICENSE__)).toBe(href);
    }
    expect(await page.evaluate(() => (window as any).__DOWNLOADS__)).toEqual([]);
    await pack.getByRole('button', { name: 'Download pack' }).click();
    await expect(pack).toContainText('Download interrupted');
    await pack.getByRole('button', { name: 'Retry download' }).click();
    await expect(pack).toContainText('Installed');
    await page.context().setOffline(true);
    await language.fill('ru-RU');
    await expect(pack).toContainText('Installed');
    expect(await page.evaluate(() => (window as any).__DOWNLOADS__)).toEqual(['en-US', 'en-US']);
    await pack.getByRole('button', { name: 'Remove pack' }).click();
    await expect(pack).toContainText('Not installed');
    await language.fill('en-GB');
    await expect.poll(() => page.evaluate(() => typeof (window as any).__DELAYED_STATUS__)).toBe('function');
    await language.fill('ru-Latn');
    await expect(pack).toContainText('Unsupported');
    await page.evaluate(() => (window as any).__DELAYED_STATUS__());
    await expect(pack.getByRole('button', { name: 'Download pack' })).toBeDisabled();
    await engine.selectOption('nvidia');
    await expect(settings).toContainText('sends audio to NVIDIA');
    await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
    await expect(settings).toContainText('Registry saved successfully.');
    expect(await page.evaluate(() => (window as any).__SAVED_VOICE__)).toEqual({
      sttLanguageCode: 'ru-Latn', sttEngine: 'nvidia',
    });
    await settings.getByRole('button', { name: 'AGENTS', exact: true }).click();
    await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
    await settings.getByRole('button', { name: 'APP', exact: true }).click();
    await expect(settings).toContainText('Select Local to dictate in provider prompts');
    await expect(engine.locator('option[value="nvidia"]')).toBeDisabled();
    await engine.selectOption('local');
    await expect(pack).toContainText('Unsupported');
  });

  test('Given a sound recording awaiting permission When access is denied Then Settings releases the microphone', async ({ page }) => {
    await page.addInitScript(() => {
      Object.defineProperty(navigator, 'mediaDevices', {
        configurable: true,
        value: { getUserMedia: () => new Promise((_resolve, reject) => {
          (window as any).__DENY_MIC__ = () => reject(new Error('Permission denied'));
        }) },
      });
    });
    await page.goto('/');
    await page.getByRole('button', { name: 'Settings' }).click();
    const settings = page.locator('[data-window-id="settings"]');
    await settings.getByRole('button', { name: 'APP', exact: true }).click();
    const inputs = settings.getByRole('button', { name: 'LOAD INPUTS' });
    await settings.getByRole('button', { name: /RECORD/ }).first().click();
    await expect(inputs).toBeDisabled();
    await page.evaluate(() => (window as any).__DENY_MIC__());
    await expect(inputs).toBeEnabled();
    await expect(settings).toContainText('Permission denied');
  });

  test('Given legacy config When geometry cache and FEM settings are changed Then both policies are persisted', async ({ page }) => {
    test.setTimeout(60_000);
    await page.addInitScript(() => {
      const saveCalls: unknown[] = [];
      const saveCompletion = new Promise<void>(resolve => {
        (window as any).__COMPLETE_CONFIG_SAVE__ = resolve;
      });
      const config = {
        engines: [],
        selectedEngineId: '',
        freecadCmd: '',
        cadTextFontPath: '',
        freecadLibraryRoots: [],
        projectsRoot: '',
        assets: [],
        microwave: null,
        voice: { sttLanguageCode: 'en-US' },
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
        defaultEngineKind: 'ecky',
        defaultSourceLanguage: 'ecky',
        defaultGeometryBackend: 'mesh',
        maxGenerationAttempts: 3,
        maxVerifyAttempts: 2,
      };

      const capabilities = {
        freecad: { available: false, detail: 'missing', path: null },
        build123d: { available: false, detail: 'missing', path: null },
        mesh: { available: true, detail: 'bundled', path: null },
        recommendedAuthoringContext: {
          engineKind: 'ecky',
          sourceLanguage: 'ecky',
          geometryBackend: 'mesh',
        },
      };
      (window as any).__SAVE_CONFIG_CALLS__ = saveCalls;
      window.__TAURI_INTERNALS__ = window.__TAURI_INTERNALS__ || {};
      window.__TAURI_INTERNALS__.transformCallback = () => 1;
      window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
        if (cmd === 'get_boot_projection') {
          return { config, history: [], workspace: null, selectedPartId: null };
        }
        if (cmd === 'get_boot_runtime_projection') return { config, capabilities };
        if (cmd === 'save_config_projection') {
          saveCalls.push(structuredClone(args?.config));
          await saveCompletion;
          return { config: args?.config, capabilities };
        }
        if (cmd === 'plugin:event|listen') return 1;
        if (cmd === 'get_app_logs') return [];
        if (cmd === 'get_history') return [];
        if (cmd === 'get_last_design') return null;
        if (cmd === 'get_active_agent_sessions') return [];
        if (cmd === 'get_agent_terminal_snapshots') return [];
        if (cmd === 'get_thread_agent_state') {
          return {
            threadId: args?.threadId ?? null,
            connectionState: 'disconnected',
            sessions: [],
            primaryAgentLabel: null,
            statusText: '',
          };
        }
        if (cmd === 'list_models') return [];
        if (cmd === 'get_mess_stl_path') return '/mock/mess.stl';
        return null;
      };
    });

    await page.goto('/');
    await page.getByRole('button', { name: 'Settings' }).click();
    const settings = page.locator('[data-window-id="settings"]');
    await settings.getByRole('button', { name: 'APP', exact: true }).click();
    const cacheBudget = settings.getByLabel('GEOMETRY CACHE (GiB)');
    await expect(cacheBudget).toHaveValue('8');
    await cacheBudget.fill('0');
    await settings.getByLabel('FEM / Structural Analysis').check();
    await settings.getByRole('button', { name: 'COMPUTE' }).click();

    await expect(settings.getByLabel('FEM QUALITY')).toHaveValue('balanced');
    await expect(settings.getByLabel('FEM WALL TIME MINUTES')).toHaveValue('30');
    await expect(settings.getByLabel('FEM MEMORY MIB')).toHaveValue('8192');
    await expect(settings.getByLabel('FEM THREADS')).toHaveValue('0');

    await settings.getByLabel('FEM QUALITY').selectOption('fine');
    await settings.getByLabel('FEM WALL TIME MINUTES').fill('45');
    await settings.getByLabel('FEM MEMORY MIB').fill('12288');
    await settings.getByLabel('FEM THREADS').fill('8');
    await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
    await expect(settings.getByRole('button', { name: 'SAVING...' })).toBeDisabled();
    await page.evaluate(() => (window as any).__COMPLETE_CONFIG_SAVE__());
    await expect(settings.getByRole('button', { name: 'SAVE REGISTRY' })).toBeEnabled();

    await expect.poll(() => page.evaluate(() => (window as any).__SAVE_CONFIG_CALLS__.length)).toBeGreaterThan(0);
    const saved = await page.evaluate(() => (window as any).__SAVE_CONFIG_CALLS__.at(-1));
    expect(saved.geometryCacheGib).toBe(0);
    expect(saved.femCompute).toEqual({
      quality: 'fine',
      maximumWallTimeMinutes: 45,
      maximumMemoryMiB: 12288,
      threadCount: 8,
    });
    expect(saved.femCompute.maximumSolveCount).toBeUndefined();
  });

  test('Given persisted MCP config When settings opens Then models load only after engine connection changes', async ({ page }) => {
    await page.addInitScript(() => {
      const modelListCalls: unknown[] = [];
      const config = {
        engines: [{
          id: 'nim',
          name: 'NVIDIA NIM',
          provider: 'openai',
          apiKey: 'nvapi-original',
          model: 'meta/llama-3.1-70b-instruct',
          lightModel: '',
          baseUrl: 'https://integrate.api.nvidia.com/v1',
          enabled: true,
          visionOverrides: {},
        }],
        selectedEngineId: 'nim',
        freecadCmd: '',
        cadTextFontPath: '',
        freecadLibraryRoots: [],
        assets: [],
        microwave: { humId: null, dingId: null, muted: true },
        voice: { sttLanguageCode: 'en-US' },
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
        connectionType: 'mcp',
        defaultEngineKind: 'ecky',
        defaultSourceLanguage: 'ecky',
        defaultGeometryBackend: 'mesh',
        maxGenerationAttempts: 3,
        maxVerifyAttempts: 2,
      };

      (window as any).__MODEL_LIST_CALLS__ = modelListCalls;
      window.__TAURI_INTERNALS__ = window.__TAURI_INTERNALS__ || {};
      window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
        if (cmd === 'get_config') return structuredClone(config);
        if (cmd === 'save_config') return null;
        if (cmd === 'list_models') {
          modelListCalls.push(structuredClone(args));
          if ((window as any).__MODEL_LIST_FAILURE__) {
            throw new Error('OpenAI Models Error: raw provider failure body');
          }
          return ['meta/llama-3.1-70b-instruct'];
        }
        if (cmd === 'get_runtime_capabilities') {
          return {
            freecad: { available: false, detail: 'missing', path: null },
            build123d: { available: false, detail: 'missing', path: null },
            mesh: { available: true, detail: 'bundled', path: null },
            recommendedAuthoringContext: {
              engineKind: 'ecky',
              sourceLanguage: 'ecky',
              geometryBackend: 'mesh',
            },
          };
        }
        if (cmd === 'get_history') return [];
        if (cmd === 'get_last_design') return null;
        if (cmd === 'get_active_agent_sessions') return [];
        if (cmd === 'get_agent_terminal_snapshots') return [];
        if (cmd === 'get_thread_agent_state') {
          return {
            threadId: args?.threadId ?? null,
            connectionState: 'disconnected',
            sessions: [],
            primaryAgentLabel: null,
            statusText: '',
          };
        }
        if (cmd === 'get_mess_stl_path') return '/mock/mess.stl';
        if (cmd === 'get_design_system_prompt') return 'mock prompt';
        return null;
      };
    });

    await page.goto('/');
    await expect(page.getByRole('button', { name: 'Settings' })).toBeVisible();
    await expect.poll(() => page.evaluate(() => (window as any).__MODEL_LIST_CALLS__.length)).toBe(0);

    await page.getByRole('button', { name: 'Settings' }).click();
    await expect(page.locator('[data-window-id="settings"]')).toBeVisible();
    await expect.poll(() => page.evaluate(() => (window as any).__MODEL_LIST_CALLS__.length)).toBe(0);

    await page.getByRole('button', { name: 'API KEY' }).click();
    await page.locator('.engine-card').click();
    const apiKey = page.locator('#e-key');
    await apiKey.focus();
    await apiKey.blur();
    await expect.poll(() => page.evaluate(() => (window as any).__MODEL_LIST_CALLS__.length)).toBe(0);

    await apiKey.fill('nvapi-changed');
    await apiKey.blur();
    await expect.poll(() => page.evaluate(() => (window as any).__MODEL_LIST_CALLS__.length)).toBe(1);

    await page.evaluate(() => {
      (window as any).__MODEL_LIST_FAILURE__ = true;
    });
    const baseUrl = page.locator('#e-baseurl');
    await baseUrl.fill('https://integrate.api.nvidia.com/v2');
    await baseUrl.blur();
    await expect(page.locator('.status-msg')).toContainText('raw provider failure body');
  });

  test('Given workbench When settings toggles Then config window opens and closes', async ({ page }) => {
    await page.goto('/');

    await expect(page.getByRole('button', { name: /(PARAMS|Parameters)/i })).toBeVisible();

    await page.getByRole('button', { name: 'Settings' }).click();
    const settingsWindow = page.locator('[data-window-id="settings"]');
    await expect(settingsWindow).toBeVisible();
    await expect(settingsWindow.getByText('CONNECTION TYPE')).toBeVisible();

    await settingsWindow.locator('.window-close').click();
    await expect(settingsWindow).toBeHidden();
    await expect(page.getByRole('button', { name: /(PARAMS|Parameters)/i })).toBeVisible();
  });

  test('Given settings opens When default section renders Then connection type is visible', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'Settings' }).click();
    await expect(page.locator('[data-window-id="settings"]').getByText('CONNECTION TYPE')).toBeVisible();
  });

  test('Given legacy config missing verify attempts When settings opens Then screenshot verify defaults to 2 with updated help copy', async ({ page }) => {
    await page.addInitScript(() => {
      const config = {
        engines: [],
        selectedEngineId: '',
        freecadCmd: '',
        assets: [],
        microwave: null,
        voice: { sttLanguageCode: 'en-US' },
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
        defaultEngineKind: 'freecad',
        defaultSourceLanguage: 'legacyPython',
        defaultGeometryBackend: 'freecad',
        maxGenerationAttempts: 3,
      };

      window.__TAURI_INTERNALS__ = window.__TAURI_INTERNALS__ || {};
      window.__TAURI_INTERNALS__.transformCallback = () => 1;
      window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
        if (cmd === 'get_config') return structuredClone(config);
        if (cmd === 'save_config') return null;
        if (cmd === 'get_app_logs') return [];
        if (cmd === 'get_runtime_capabilities') {
          return {
            freecad: { available: true, detail: 'Ready at /mock/freecadcmd', path: '/mock/freecadcmd' },
            build123d: { available: true, detail: 'Ready at /mock/python3', path: '/mock/python3' },
            mesh: { available: true, detail: 'bundled', path: null },
            recommendedAuthoringContext: {
              engineKind: 'freecad',
              sourceLanguage: 'legacyPython',
              geometryBackend: 'freecad',
            },
          };
        }
        if (cmd === 'get_history') return [];
        if (cmd === 'get_last_design') return null;
        if (cmd === 'get_active_agent_sessions') return [];
        if (cmd === 'get_agent_terminal_snapshots') return [];
        if (cmd === 'get_thread_agent_state') {
          return {
            threadId: args?.threadId ?? null,
            connectionState: 'disconnected',
            sessions: [],
            primaryAgentLabel: null,
            statusText: '',
          };
        }
        if (cmd === 'list_models') return [];
        if (cmd === 'get_mcp_server_status') {
          return { running: true, endpointUrl: 'http://127.0.0.1:39249/mcp', lastStartupError: null };
        }
        if (cmd === 'get_mess_stl_path') return '/mock/mess.stl';
        return null;
      };
    });

    await page.goto('/');
    await page.waitForSelector('.workbench');
    await page.locator('button[title="Settings"], button[title="Configuration"]').click();
    const settings = page.locator('[data-window-id="settings"]');
    await expect(settings).toBeVisible();
    await expect(settings.getByText('CONNECTION TYPE')).toBeVisible();
    await settings.getByRole('button', { name: 'APP', exact: true }).click();
    await expect(settings.getByLabel('Ecky settings preview')).toBeVisible();

    const verifyAttempts = settings.locator('#max-verify-attempts');
    const verifyAttemptsField = verifyAttempts.locator('..');
    await expect(verifyAttempts).toHaveValue('2');
    await expect(verifyAttemptsField).toContainText('Default: 2');
    await expect(verifyAttemptsField).toContainText('structural verification still runs');
  });

  test('Given workbench When settings opens Then gear opens floating settings window', async ({ page }) => {
    await page.goto('/');

    await expect(page.getByRole('button', { name: 'Settings' })).toBeVisible();
    await page.getByRole('button', { name: 'Settings' }).click();
    await expect(page.locator('[data-window-id="settings"] .window-close')).toContainText('×');
  });

  test('Given Settings MCP When AST authoring toggled and saved Then config persists eckyAstAuthoring', async ({ page }) => {
    await page.addInitScript(() => {
      const saveCalls: unknown[] = [];
      const config = {
        engines: [],
        selectedEngineId: '',
        freecadCmd: '',
        assets: [],
        microwave: null,
        voice: { sttLanguageCode: 'en-US' },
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
        defaultEngineKind: 'freecad',
        defaultSourceLanguage: 'legacyPython',
        defaultGeometryBackend: 'freecad',
        maxGenerationAttempts: 3,
        maxVerifyAttempts: 0,
      };

      (window as Window & typeof globalThis & { __SAVE_CONFIG_CALLS__?: unknown[] }).__SAVE_CONFIG_CALLS__ = saveCalls;
      window.__TAURI_INTERNALS__ = window.__TAURI_INTERNALS__ || {};
      window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
        if (cmd === 'get_config') return structuredClone(config);
        if (cmd === 'save_config') {
          saveCalls.push(args?.config ?? null);
          Object.assign(config, args?.config ?? {});
          if ((window as any).__DELAY_SAVE_CONFIG__) {
            await new Promise<void>((resolve) => {
              (window as any).__RESOLVE_SAVE_CONFIG__ = resolve;
            });
          }
          return null;
        }
        if (cmd === 'get_runtime_capabilities') {
          return {
            freecad: { available: true, detail: 'Ready at /mock/freecadcmd', path: '/mock/freecadcmd' },
            build123d: { available: true, detail: 'Ready at /mock/python3', path: '/mock/python3' },
            mesh: { available: true, detail: 'bundled', path: null },
            recommendedAuthoringContext: {
              engineKind: 'freecad',
              sourceLanguage: 'legacyPython',
              geometryBackend: 'freecad',
            },
          };
        }
        if (cmd === 'get_history') return [];
        if (cmd === 'get_last_design') return null;
        if (cmd === 'get_active_agent_sessions') return [];
        if (cmd === 'get_agent_terminal_snapshots') return [];
        if (cmd === 'get_thread_agent_state') {
          return {
            threadId: args?.threadId ?? null,
            connectionState: 'disconnected',
            sessions: [],
            primaryAgentLabel: null,
            statusText: '',
          };
        }
        if (cmd === 'list_models') return [];
        if (cmd === 'get_mcp_server_status') {
          return { running: true, endpointUrl: 'http://127.0.0.1:39249/mcp', lastStartupError: null };
        }
        if (cmd === 'get_mess_stl_path') return '/mock/mess.stl';
        return null;
      };
    });

    await page.goto('/');
    await page.waitForSelector('.workbench');
    await page.locator('button[title="Settings"], button[title="Configuration"]').click();
    await page.getByRole('button', { name: 'MCP' }).click();

    const astToggleLabel = page.locator('.mcp-ast-authoring-toggle').filter({ hasText: 'ECKY AST AUTHORING' });
    const astToggle = page.getByRole('checkbox', { name: 'ECKY AST AUTHORING' });
    await expect(astToggleLabel).toBeVisible();

    await astToggleLabel.click();
    await expect(astToggle).toBeChecked();
    await page.evaluate(() => {
      (window as any).__DELAY_SAVE_CONFIG__ = true;
    });
    await page.getByRole('button', { name: 'SAVE REGISTRY' }).click();
    await expect(page.getByRole('button', { name: 'SAVING...' })).toBeDisabled();
    await page.evaluate(() => {
      (window as any).__RESOLVE_SAVE_CONFIG__?.();
    });
    await expect(page.locator('.status-msg')).toContainText('Registry saved successfully.');

    const saveCalls = await page.evaluate(() =>
      (window as Window & typeof globalThis & { __SAVE_CONFIG_CALLS__?: unknown[] }).__SAVE_CONFIG_CALLS__ ?? [],
    );
    expect(saveCalls.length).toBeGreaterThan(0);
    expect(saveCalls[saveCalls.length - 1]).toMatchObject({
      connectionType: 'mcp',
      mcp: {
        eckyAstAuthoring: true,
      },
    });
  });

  test('Given Settings MCP When Ecky MCP skill exported Then zip save command receives selected path', async ({ page }) => {
    await page.addInitScript(() => {
      const exportCalls: unknown[] = [];
      const config = {
        engines: [],
        selectedEngineId: '',
        freecadCmd: '',
        assets: [],
        microwave: null,
        voice: { sttLanguageCode: 'en-US' },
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
        connectionType: 'mcp',
        defaultEngineKind: 'freecad',
        defaultSourceLanguage: 'ecky',
        defaultGeometryBackend: 'freecad',
        maxGenerationAttempts: 3,
        maxVerifyAttempts: 0,
      };

      (window as Window & typeof globalThis & { __ECKY_SKILL_EXPORT_CALLS__?: unknown[] }).__ECKY_SKILL_EXPORT_CALLS__ = exportCalls;
      window.__TAURI_INTERNALS__ = window.__TAURI_INTERNALS__ || {};
      window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
        if (cmd === 'get_config') return structuredClone(config);
        if (cmd === 'save_config') return null;
        if (cmd === 'get_runtime_capabilities') {
          return {
            freecad: { available: true, detail: 'Ready at /mock/freecadcmd', path: '/mock/freecadcmd' },
            build123d: { available: true, detail: 'Ready at /mock/python3', path: '/mock/python3' },
            mesh: { available: true, detail: 'bundled', path: null },
            recommendedAuthoringContext: {
              engineKind: 'freecad',
              sourceLanguage: 'ecky',
              geometryBackend: 'freecad',
            },
          };
        }
        if (cmd === 'get_history') return [];
        if (cmd === 'get_last_design') return null;
        if (cmd === 'get_active_agent_sessions') return [];
        if (cmd === 'get_agent_terminal_snapshots') return [];
        if (cmd === 'get_thread_agent_state') {
          return {
            threadId: args?.threadId ?? null,
            connectionState: 'disconnected',
            sessions: [],
            primaryAgentLabel: null,
            statusText: '',
          };
        }
        if (cmd === 'list_models') return [];
        if (cmd === 'get_mcp_server_status') {
          return { running: true, endpointUrl: 'http://127.0.0.1:39249/mcp', lastStartupError: null };
        }
        if (cmd === 'get_mess_stl_path') return '/mock/mess.stl';
        if (cmd === 'safe_save_dialog') return '/mock/ecky-mcp-skill.zip';
        if (cmd === 'export_ecky_mcp_skill_zip') {
          exportCalls.push(args);
          if ((window as any).__DELAY_SKILL_EXPORT__) {
            await new Promise<void>((resolve) => {
              (window as any).__RESOLVE_SKILL_EXPORT__ = resolve;
            });
          }
          return null;
        }
        return null;
      };
    });

    await page.goto('/');
    await page.waitForSelector('.workbench');
    await page.locator('button[title="Settings"], button[title="Configuration"]').click();
    await page.getByRole('button', { name: 'MCP' }).click();

    await page.evaluate(() => {
      (window as any).__DELAY_SKILL_EXPORT__ = true;
    });
    await page.getByRole('button', { name: 'EXPORT SKILL ZIP' }).click();
    await expect(page.getByRole('button', { name: 'EXPORTING...' })).toBeDisabled();
    await page.evaluate(() => {
      (window as any).__RESOLVE_SKILL_EXPORT__?.();
    });
    await expect(page.locator('.status-msg')).toContainText('Ecky MCP skill exported.');

    const exportCalls = await page.evaluate(() =>
      (window as Window & typeof globalThis & { __ECKY_SKILL_EXPORT_CALLS__?: unknown[] }).__ECKY_SKILL_EXPORT_CALLS__ ?? [],
    );
    expect(exportCalls).toEqual([{ targetPath: '/mock/ecky-mcp-skill.zip' }]);
  });
});
