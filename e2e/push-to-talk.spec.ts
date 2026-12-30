import { expect, test, type Page } from '@playwright/test';

function installPromptVoiceMocks(connectionType: string | null = null, sttEngine?: 'nvidia') {
  return async ({ page }: { page: Page }) => {
    await page.addInitScript(({ connectionType, sttEngine }) => {
      const mockWindow = window as any;
      localStorage.clear();
      Object.defineProperty(navigator, 'mediaDevices', { configurable: true, value: {
        enumerateDevices: async () => [],
        getUserMedia: async () => { throw new DOMException('No real audio in tests', 'NotAllowedError'); },
      }});
      mockWindow.__VOICE_RECORDER_CALLS__ = [];
      mockWindow.__START_CALLS__ = [];
      mockWindow.__BLOCKS__ = [];
      mockWindow.__FINISH_CALLS__ = [];
      mockWindow.__TRANSCRIBE_CALLS__ = [];
      mockWindow.__CANCEL_CALLS__ = [];
      mockWindow.__SEND_CALLS__ = [];
      mockWindow.__PACK_INSTALLED__ = true;
      const threads = ['alpha', 'beta'].map((id) => ({
        id, title: id, status: 'active', updatedAt: 1787263200, messages: [],
        summary: id, versionCount: 0, pendingCount: 0, queuedCount: 0, errorCount: 0,
        engineKind: 'eckyRust', sourceLanguage: 'eckyScheme', geometryBackend: 'eckyRust',
      }));
      const workspace = (id: string) => ({
        thread: threads.find(thread => thread.id === id),
        messagesPage: { messages: [], nextBefore: null, hasMore: false, observedBytes: 0, truncatedFields: [] },
        selectedVersion: null, requestedMessageFound: false,
      });
      mockWindow.__SAVE_CONFIG_CALLS__ = [];
      mockWindow.__VOICE_TRANSCRIBE_MODE__ = 'ok';
      const config = {
        engines: [{ id: 'mock', name: 'Mock', provider: 'openai', apiKey: '', model: 'mock', baseUrl: '', enabled: true }],
        selectedEngineId: 'mock',
        freecadCmd: '',
        assets: [],
        microwave: { humId: null, dingId: null, muted: true },
        voice: { sttEngine, sttLanguageCode: 'en-US' },
        mcp: { mode: 'passive', autoAgents: [] },
        hasSeenOnboarding: true,
        connectionType,
        defaultEngineKind: 'freecad',
        defaultSourceLanguage: 'legacyPython',
        defaultGeometryBackend: 'freecad',
        maxGenerationAttempts: 3,
        maxVerifyAttempts: 0,
      };
      mockWindow.__ECKY_TEST_AUDIO_RECORDER__ = {
        start: async (onSamples?: (samples: Float32Array, sampleRate: number) => void) => {
          mockWindow.__EMIT_PCM__ = () => onSamples?.(new Float32Array(4096).fill(0.25), 16000);
          mockWindow.__EMIT_PCM__();
          mockWindow.__VOICE_RECORDER_CALLS__.push('start');
        },
        stop: async () => {
          mockWindow.__VOICE_RECORDER_CALLS__.push('stop');
          return {
            base64Data: 'UklGRgAAAAA=',
            mimeType: 'audio/wav',
          };
        },
        cancel: () => {
          mockWindow.__VOICE_RECORDER_CALLS__.push('cancel');
        },
      };

      window.__TAURI_INTERNALS__ = window.__TAURI_INTERNALS__ || {};
      window.__TAURI_INTERNALS__.metadata = {};
      window.__TAURI_INTERNALS__.transformCallback = (callback: unknown) => {
        const id = Math.floor(Math.random() * 1_000_000_000);
        (window as any)[`_${id}`] = callback;
        return id;
      };
      window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
        if (cmd === 'get_boot_projection') return {
          config: structuredClone(config), history: threads, workspace: workspace('alpha'), selectedPartId: null,
        };
        if (cmd === 'get_config') {
          return structuredClone(config);
        }
        if (cmd === 'save_config') {
          mockWindow.__SAVE_CONFIG_CALLS__.push(args?.config ?? null);
          Object.assign(config, args?.config ?? {});
          return null;
        }
        if (cmd === 'get_runtime_capabilities' || cmd === 'get_boot_runtime_projection') {
          const capabilities = {
            freecad: { available: true, detail: 'Ready', path: '/mock/freecadcmd' },
            build123d: { available: true, detail: 'Ready', path: '/mock/python3' },
            mesh: { available: true, detail: 'Ready', path: '/mock/mesh' },
            recommendedAuthoringContext: {
              engineKind: 'freecad',
              sourceLanguage: 'legacyPython',
              geometryBackend: 'freecad',
            },
          };
          return cmd === 'get_boot_runtime_projection' ? { capabilities, config: structuredClone(config) } : capabilities;
        }
        if (cmd === 'get_history') return threads;
        if (cmd === 'get_workspace_projection') return workspace(args?.threadId);
        if (cmd === 'get_dictation_pack') return {
          language: 'en', installed: mockWindow.__PACK_INSTALLED__, downloadBytes: 100, model: 'tinyasr',
        };
        if (cmd === 'cancel_prompt_transcription') mockWindow.__CANCEL_CALLS__.push(args?.attemptId);
        if (/^(start_.*voice|send_.*prompt|generate|create_thread)/.test(cmd)) mockWindow.__SEND_CALLS__.push(cmd);
        if (cmd === 'send_codex_takeover_prompt') {
          mockWindow.__SENT_TEXT__ = args?.input.promptText;
          return new Promise(() => {});
        }
        if (cmd === 'list_capture_runs') return [];
        if (cmd === 'get_inventory') return [];
        if (cmd === 'get_deleted_messages') return [];
        if (cmd === 'get_last_design') return null;
        if (cmd === 'get_active_agent_sessions') return [];
        if (cmd === 'get_agent_terminal_snapshots') return [];
        if (cmd === 'get_mcp_server_status') return [];
        if (cmd === 'get_mess_stl_path') return '/mock/mess.stl';
        if (cmd === 'get_default_macro') return '# mock macro';
        if (cmd === 'start_prompt_dictation') {
          mockWindow.__START_CALLS__.push(args);
          return null;
        }
        if (cmd === 'push_prompt_dictation') {
          const { attemptId, sequence, sampleRate, base64Data } = args?.input;
          const bytes = atob(base64Data);
          mockWindow.__BLOCKS__.push({ attemptId, sequence, sampleRate, samples: bytes.length / 2, high: bytes.charCodeAt(1) });
          if (mockWindow.__VOICE_TRANSCRIBE_MODE__ === 'delay-block') {
            await new Promise<void>(resolve => { mockWindow.__REPLY_BLOCK__ = resolve; });
            return { attemptId, committed: 'late words', provisional: 'late preview' };
          }
          if (mockWindow.__VOICE_TRANSCRIBE_MODE__ === 'push-error') {
            throw { code: 'validation', message: 'Dictation overloaded. Hold Dictate and try again.' };
          }
          const committed = sequence === 0 ? 'make two holes' :
            sequence === 2 ? ' 6.5 millimeters wide' :
            sequence % 8 === 0 ? ' with another rounded corner' : '';
          const provisional = sequence === 0 ? ' 6.4' :
            sequence === 1 ? ' 6.5 millimeters' : ' and a radius of ' + sequence;
          return { attemptId, committed, provisional };
        }
        if (cmd === 'transcribe_prompt_audio' || cmd === 'finish_prompt_dictation') {
          if (cmd === 'transcribe_prompt_audio') mockWindow.__TRANSCRIBE_CALLS__.push(args?.input);
          else mockWindow.__FINISH_CALLS__.push(args);
          if (mockWindow.__VOICE_TRANSCRIBE_MODE__ === 'silence') {
            throw { code: 'validation', message: 'No speech detected. Hold Dictate and try again.' };
          }
          if (mockWindow.__VOICE_TRANSCRIBE_MODE__ === 'error') {
            throw {
              code: 'provider',
              message: 'NVIDIA Speech transcription failed',
              details: '401 Unauthorized: invalid API key from provider',
            };
          }
          if (mockWindow.__VOICE_TRANSCRIBE_MODE__ === 'late') {
            await new Promise<void>((resolve) => { mockWindow.__REPLY__ = resolve; });
          }
          return {
            attemptId: mockWindow.__VOICE_TRANSCRIBE_MODE__ === 'stale' ? 'other-attempt' : args?.attemptId ?? args?.input.attemptId,
            text: 'make two holes 6.5 millimeters wide',
            provider: sttEngine === 'nvidia' ? 'nvidia-speech' : 'tinyasr',
            model: sttEngine === 'nvidia' ? 'parakeet-tdt-0.6b-v2' : 'tinyasr',
          };
        }
        return null;
      };
    }, { connectionType, sttEngine });
  };
}

async function installSyntheticAudio(page: Page) {
  // Exercise the real web audio recorder with synthetic samples and no audio devices.
  await page.evaluate(() => {
    const w = window as any;
    delete w.__ECKY_TEST_AUDIO_RECORDER__;
    w.__TRACK_STOPS__ = 0;
    const track = { onended: null as null | (() => void), stop() { w.__TRACK_STOPS__++; } };
    w.__INTERRUPT_AUDIO__ = () => track.onended?.();
    w.navigator.mediaDevices.getUserMedia = async () => ({
      getTracks: () => [track],
    });
    w.AudioContext = class {
      sampleRate = 16000;
      destination = {};
      createMediaStreamSource() { return { connect() {}, disconnect() {} }; }
      createScriptProcessor(size: number) {
        const node = { connect() {}, disconnect() {}, onaudioprocess: null as any };
        const samples = new Float32Array(size).fill(0.25);
        w.__EMIT_PCM__ = () => node.onaudioprocess({ inputBuffer: { getChannelData: () => samples } });
        return node;
      }
      async close() {}
    };
  });
  const emit = (count: number) => page.evaluate(async n => {
    const w = window as any;
    for (let i = 0; i < n; i++) {
      w.__EMIT_PCM__();
      if (i % 8 === 7) await new Promise(resolve => setTimeout(resolve, 0));
    }
  }, count);
  return emit;
}

test.afterEach(async ({ page }) => {
  // The synthetic PCM starts with repeated 0x1fff samples, WAV with RIFF.
  const persistedAudio = await page.evaluate(() => {
    const marker = btoa('\xff\x1f'.repeat(12));
    return [...Object.values(localStorage), ...Object.values(sessionStorage)]
      .some(value => value.includes(marker) || value.includes('UklGR') || value.includes('data:audio/'));
  });
  expect(persistedAudio).toBe(false);
});

test.describe('Push to talk', () => {
  test.beforeEach(installPromptVoiceMocks());

  test('Given prompt voice control, holding button inserts transcript', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'DIALOGUE' }).click();

    const voiceButton = page.getByRole('button', { name: /dictate locally/i });
    await expect(voiceButton).toBeEnabled();

    await page.locator('.prompt-input').fill('Bracket');
    await voiceButton.hover();
    await page.mouse.down();
    await expect(page.locator('.dictation-status')).toContainText('LISTENING');
    await page.mouse.up();

    await expect(page.locator('.prompt-input')).toHaveValue('Bracket make two holes 6.5 millimeters wide');
    await expect(page.locator('.prompt-input')).toBeEditable();
    await expect(page.evaluate(() => (window as any).__SEND_CALLS__)).resolves.toEqual([]);
    await expect(page.evaluate(() => (window as any).__VOICE_RECORDER_CALLS__)).resolves.toEqual(['start', 'stop']);
    const start = await page.evaluate(() => (window as any).__START_CALLS__[0]);
    expect(start).toMatchObject({ attemptId: expect.any(String), languageCode: 'en-US' });
    expect(await page.evaluate(() => (window as any).__FINISH_CALLS__)).toEqual([{ attemptId: start.attemptId, sequence: 1 }]);
    expect(await page.evaluate(() => (window as any).__TRANSCRIBE_CALLS__)).toEqual([]);
  });

  test('Given App STT language, saving routes push-to-talk through that language', async ({ page }) => {
    await page.goto('/');
    await page.locator('button[title="Settings"]').click();
    await page.getByRole('button', { name: 'APP', exact: true }).click();

    const languageInput = page.getByLabel('STT LANGUAGE CODE');
    await expect(languageInput).toBeVisible();
    await expect(languageInput).toHaveValue('en-US');

    await languageInput.fill('ru-RU');
    await page.getByRole('button', { name: 'SAVE REGISTRY' }).click();
    await expect(page.locator('.status-msg')).toContainText('Registry saved successfully.');
    await expect(page.evaluate(() => (window as any).__SAVE_CONFIG_CALLS__.at(-1)?.voice)).resolves.toEqual({
      sttEngine: 'local', sttLanguageCode: 'ru-RU',
    });

    await page.locator('[data-window-id="settings"] .window-close').click();
    await page.getByRole('button', { name: 'DIALOGUE' }).click();
    const voiceButton = page.getByRole('button', { name: /dictate locally/i });
    await expect(voiceButton).toBeEnabled();
    await voiceButton.click();

    await expect(page.evaluate(() => (window as any).__START_CALLS__[0])).resolves.toMatchObject({
      languageCode: 'ru-RU',
    });
  });

  for (const pendingPermission of [false, true]) {
    test(`Given API microphone ${pendingPermission ? 'permission is pending' : 'is listening'} When mode changes to Codex Then capture is canceled without STT`, async ({ page }) => {
      await page.goto('/');
      await page.getByRole('button', { name: 'DIALOGUE' }).click();
      if (pendingPermission) {
        await page.evaluate(() => {
          const w = window as any;
          w.__ECKY_TEST_AUDIO_RECORDER__.start = () => {
            w.__VOICE_RECORDER_CALLS__.push('start');
            return new Promise<void>((resolve) => { w.__RESOLVE_MICROPHONE__ = resolve; });
          };
        });
      }
      await expect(page.getByRole('button', { name: /dictate locally/i })).toBeEnabled();
      await page.getByRole('button', { name: /dictate locally/i }).evaluate((element) => {
        element.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, pointerId: 1 }));
      });
      await expect(page.locator('.dictation-status')).toContainText(pendingPermission ? 'MICROPHONE' : 'LISTENING');
      await page.getByRole('button', { name: 'Settings', exact: true }).click();
      const settings = page.locator('[data-window-id="settings"]');
      await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
      await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
      await settings.locator('.window-close').click();

      await expect(page.getByRole('button', { name: 'SEND TO CODEX' })).toBeVisible();
      await expect(page.getByRole('button', { name: /dictate locally/i })).toBeEnabled();
      await expect.poll(() => page.evaluate(() => (window as any).__VOICE_RECORDER_CALLS__)).toEqual(['start', 'cancel']);
      if (pendingPermission) {
        await page.evaluate(() => (window as any).__RESOLVE_MICROPHONE__());
        await expect.poll(() => page.evaluate(() => (window as any).__VOICE_RECORDER_CALLS__)).toEqual(['start', 'cancel']);
      }
      await expect(page.evaluate(() => (window as any).__TRANSCRIBE_CALLS__)).resolves.toEqual([]);
    });
  }
});

test.describe('Explicit NVIDIA transcription', () => {
  test.beforeEach(installPromptVoiceMocks(null, 'nvidia'));
  test('Given explicit NVIDIA When I release Then send only a single remote WAV', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'DIALOGUE' }).click();
    await page.getByRole('button', { name: /dictate with nvidia/i }).click();
    await expect(page.locator('.prompt-input')).toHaveValue('make two holes 6.5 millimeters wide');
    expect(await page.evaluate(() => (window as any).__TRANSCRIBE_CALLS__)).toEqual([{
      attemptId: expect.any(String), engine: 'nvidia', languageCode: 'en-US',
      mimeType: 'audio/wav', base64Data: 'UklGRgAAAAA=',
    }]);
    expect(await page.evaluate(() => (window as any).__START_CALLS__)).toEqual([]);
  });

  test('Given 65 seconds of explicit remote audio When canceling the pending request Then ignore the late response', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'DIALOGUE' }).click();
    const emit = await installSyntheticAudio(page);
    await page.evaluate(() => { (window as any).__VOICE_TRANSCRIBE_MODE__ = 'late'; });
    const remote = page.getByRole('button', { name: /dictate with nvidia/i });
    await remote.focus();
    await page.keyboard.down('Space');
    await expect(page.locator('.dictation-status')).toContainText('LISTENING');
    await emit(255);
    await expect(page.getByLabel('Live dictation')).toHaveCount(0);
    expect(await page.evaluate(() => (window as any).__TRANSCRIBE_CALLS__)).toEqual([]);
    await page.keyboard.up('Space');
    await expect.poll(() => page.evaluate(() => typeof (window as any).__REPLY__)).toBe('function');
    const request = await page.evaluate(() => {
      const [input] = (window as any).__TRANSCRIBE_CALLS__;
      return { id: input.attemptId, engine: input.engine, bytes: atob(input.base64Data).length };
    });
    expect(request).toMatchObject({ engine: 'nvidia', bytes: 44 + 255 * 4096 * 2 });
    await page.keyboard.press('Escape');
    await page.evaluate(() => (window as any).__REPLY__());
    expect(await page.evaluate(() => (window as any).__CANCEL_CALLS__)).toEqual([request.id]);
    expect(await page.evaluate(() => (window as any).__START_CALLS__)).toEqual([]);
    await expect(page.locator('.prompt-input')).toHaveValue('');
  });

  test('Given provider failure, raw backend detail is visible', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'DIALOGUE' }).click();
    await page.evaluate(() => {
      (window as any).__VOICE_TRANSCRIBE_MODE__ = 'error';
    });

    const voiceButton = page.getByRole('button', { name: /dictate with nvidia/i });
    await expect(voiceButton).toBeEnabled();
    await voiceButton.click();

    await expect(page.locator('.dictation-status')).toContainText('401 Unauthorized: invalid API key from provider');
  });
});

for (const provider of ['codex', 'agy', 'grok']) {
  test(`Given ${provider} Dialogue When dictating locally Then only the draft changes`, async ({ page }) => {
    await installPromptVoiceMocks(`provider:${provider}`)({ page });
    await page.goto('/');
    await page.getByRole('button', { name: 'DIALOGUE' }).click();
    const dictate = page.getByRole('button', { name: /dictate locally/i });
    const live = page.getByRole('button', { name: /Start .* voice conversation/ });
    await expect(page.getByRole('button', { name: `SEND TO ${provider.toUpperCase()}` })).toBeVisible();
    await expect(dictate).toBeEnabled();
    if (provider === 'codex') {
      const dialog = page.getByRole('dialog', { name: 'Dialogue' });
      const handle = dialog.locator('.window-resize-handle');
      await handle.hover();
      await page.mouse.down();
      await page.mouse.move(1, (await handle.boundingBox())!.y);
      await page.mouse.up();
      await expect.poll(() => dialog.evaluate(el => el.getBoundingClientRect().width)).toBeLessThanOrEqual(352);
      const area = dialog.locator('.input-area');
      expect(await area.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    }
    const origin = await dictate.boundingBox();
    await dictate.focus();
    await page.keyboard.down('Space');
    await expect(page.locator('.dictation-status')).toContainText('LISTENING');
    if (provider !== 'grok') await expect(live).toBeDisabled();
    expect(await dictate.boundingBox()).toEqual(origin);
    await page.keyboard.up('Space');
    await expect(page.locator('.prompt-input')).toHaveValue('make two holes 6.5 millimeters wide');
    await expect(page.locator('.prompt-input')).toBeEditable();
    await expect(page.evaluate(() => (window as any).__SEND_CALLS__)).resolves.toEqual([]);
    if (provider !== 'grok') await expect(live).toBeEnabled();
  });
}

test('Given live speech When sending to Codex Then wait for finalization and require explicit submission', async ({ page }) => {
  await installPromptVoiceMocks('provider:codex')({ page });
  await page.goto('/');
  await page.getByRole('button', { name: 'DIALOGUE' }).click();
  await page.locator('.prompt-input').fill('Typed text');
  await page.evaluate(() => { (window as any).__VOICE_TRANSCRIBE_MODE__ = 'late'; });
  const send = page.getByRole('button', { name: 'SEND TO CODEX' });
  const dictate = page.getByRole('button', { name: /dictate locally/i });
  await expect(dictate).toBeEnabled();
  await dictate.hover();
  await page.mouse.down();
  await expect(page.getByLabel('Live dictation')).toBeVisible();
  await expect(send).toBeDisabled();
  await page.mouse.up();
  await expect(page.locator('.dictation-status')).toContainText('TRANSCRIBING');
  await expect(send).toBeDisabled();
  await page.locator('.prompt-input').press('ControlOrMeta+Enter');
  expect(await page.evaluate(() => (window as any).__SEND_CALLS__)).toEqual([]);
  await page.evaluate(() => (window as any).__REPLY__());
  const final = 'Typed text make two holes 6.5 millimeters wide';
  await expect(page.locator('.prompt-input')).toHaveValue(final);
  expect(await page.evaluate(() => (window as any).__SEND_CALLS__)).toEqual([]);
  await send.click();
  await expect.poll(() => page.evaluate(() => (window as any).__SENT_TEXT__)).toBe(final);
  await expect(page.locator('.prompt-input')).toHaveValue('');
});

test.describe('Dictation lifetime', () => {
  test.beforeEach(installPromptVoiceMocks());
  test.beforeEach(async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'DIALOGUE' }).click();
    await page.locator('.prompt-input').fill('Bracket');
    await expect(page.getByRole('button', { name: /dictate locally/i })).toBeEnabled();
    await page.evaluate(() => { (window as any).__VOICE_TRANSCRIBE_MODE__ = 'late'; });
  });

  test('Given permission denied When holding Dictate Then keep typing and offer recovery', async ({ page }) => {
    await page.evaluate(() => {
      (window as any).__ECKY_TEST_AUDIO_RECORDER__.start = async () => { throw new DOMException('Denied', 'NotAllowedError'); };
    });
    await page.getByRole('button', { name: /dictate locally/i }).press('Space');
    await expect(page.locator('.dictation-status')).toContainText(/allow microphone/i);
    await expect(page.locator('.prompt-input')).toHaveValue('Bracket');
    await expect(page.locator('.prompt-input')).toBeEditable();
    expect(await page.evaluate(() => (window as any).__TRANSCRIBE_CALLS__)).toEqual([]);
  });

  test('Given permission pending When releasing Dictate Then discard the late grant', async ({ page }) => {
    await page.evaluate(() => {
      const w = window as any;
      w.__ECKY_TEST_AUDIO_RECORDER__.start = () => new Promise<void>(resolve => { w.__GRANT__ = resolve; });
    });
    await page.getByRole('button', { name: /dictate locally/i }).press('Space');
    await page.evaluate(() => (window as any).__GRANT__());
    await expect(page.locator('.dictation-status')).toContainText('Hold Dictate');
    await expect(page.locator('.prompt-input')).toHaveValue('Bracket');
    expect(await page.evaluate(() => (window as any).__VOICE_RECORDER_CALLS__)).toEqual(['cancel']);
    expect(await page.evaluate(() => (window as any).__TRANSCRIBE_CALLS__)).toEqual([]);
  });

  for (const mode of ['silence', 'stale']) {
    test(`Given local ${mode} result When recognition ends Then keep the draft without remote fallback`, async ({ page }) => {
      await page.evaluate(mode => { (window as any).__VOICE_TRANSCRIBE_MODE__ = mode; }, mode);
      await page.getByRole('button', { name: /dictate locally/i }).press('Space');
      await expect(page.locator('.dictation-status')).toContainText('try again');
      await expect(page.locator('.prompt-input')).toHaveValue('Bracket');
      expect(await page.evaluate(() => (window as any).__TRANSCRIBE_CALLS__)).toEqual([]);
      expect(await page.evaluate(() => (window as any).__FINISH_CALLS__)).toHaveLength(1);
      expect(await page.evaluate(() => (window as any).__SEND_CALLS__)).toEqual([]);
    });
  }

  test('Given a removed pack When returning to Dialogue Then show setup before capture', async ({ page }) => {
    await page.evaluate(() => {
      (window as any).__PACK_INSTALLED__ = false;
      window.dispatchEvent(new Event('ecky:dictation-pack-changed'));
    });
    await expect(page.getByRole('button', { name: /dictate locally/i })).toBeDisabled();
    await expect(page.locator('.dictation-status')).toContainText('Settings');
    await expect(page.locator('.prompt-input')).toHaveValue('Bracket');
    expect(await page.evaluate(() => (window as any).__VOICE_RECORDER_CALLS__)).toEqual([]);
  });

  test('Given delayed recognition When typing continues Then append once to latest draft', async ({ page }) => {
    await page.getByRole('button', { name: /dictate locally/i }).press('Space');
    await expect(page.locator('.dictation-status')).toContainText('TRANSCRIBING');
    await page.locator('.prompt-input').press('End');
    await page.locator('.prompt-input').pressSequentially(' red');
    await page.evaluate(() => { (window as any).__REPLY__(); (window as any).__REPLY__(); });
    const expected = 'Bracket red make two holes 6.5 millimeters wide';
    await expect(page.locator('.prompt-input')).toHaveValue(expected);
    await expect.poll(() => page.evaluate(() => JSON.parse(localStorage.getItem('ecky:prompt-drafts:v1') ?? '{}').alpha)).toBe(expected);
    await page.locator('.prompt-input').press('ControlOrMeta+z');
    await expect(page.locator('.prompt-input')).toHaveValue('Bracket red');
  });

  for (const action of ['clear', 'cancel', 'close Dialogue', 'switch projects']) {
    test(`Given delayed recognition When I ${action} Then discard the late result`, async ({ page }) => {
      await page.getByRole('button', { name: /dictate locally/i }).press('Space');
      await expect(page.locator('.dictation-status')).toContainText('TRANSCRIBING');
      if (action === 'clear') {
        await page.locator('.prompt-input').fill('');
        await page.locator('.prompt-input').fill('New');
      } else if (action === 'cancel') {
        await page.getByRole('button', { name: 'Cancel dictation' }).click();
      } else if (action === 'close Dialogue') {
        await page.getByRole('dialog', { name: 'Dialogue' }).getByRole('button', { name: 'Close window' }).click();
        await page.getByRole('button', { name: 'DIALOGUE' }).click();
      } else {
        for (const id of ['beta', 'alpha']) {
          await page.getByRole('button', { name: 'PROJECTS' }).click();
          await page.locator(`[data-project-id="${id}"]`).getByRole('button', { name: 'OPEN' }).click();
          if (!await page.locator('.prompt-input').isVisible()) await page.getByRole('button', { name: 'DIALOGUE' }).click();
          await expect(page.locator('.prompt-input')).toHaveValue(id === 'beta' ? '' : 'Bracket');
          if (id === 'beta') await page.locator('.prompt-input').fill('Keep');
        }
      }
      expect(await page.evaluate(() => (window as any).__CANCEL_CALLS__)).toEqual([
        await page.evaluate(() => (window as any).__FINISH_CALLS__[0].attemptId),
      ]);
      await page.evaluate(() => (window as any).__REPLY__());
      await expect(page.locator('.prompt-input')).toHaveValue(action === 'clear' ? 'New' : 'Bracket');
      if (action === 'switch projects') {
        expect(await page.evaluate(() => JSON.parse(localStorage.getItem('ecky:prompt-drafts:v1') ?? '{}'))).toEqual({ alpha: 'Bracket', beta: 'Keep' });
      }
    });
  }
});

test.describe('Live local dictation', () => {
  test.beforeEach(installPromptVoiceMocks());
  test.beforeEach(async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'DIALOGUE' }).click();
    await expect(page.getByRole('button', { name: /dictate locally/i })).toBeEnabled();
    await page.locator('.prompt-input').fill('Bracket');
  });

  test('Given 65 seconds of PCM When holding Dictate Then show corrections before a single undoable edit', async ({ page }) => {
    const emit = await installSyntheticAudio(page);
    const input = page.locator('.prompt-input');
    await input.evaluate((el: HTMLTextAreaElement) => el.setSelectionRange(1, 4, 'backward'));
    const selection = () => input.evaluate((el: HTMLTextAreaElement) => [el.selectionStart, el.selectionEnd, el.selectionDirection]);
    const dictate = page.getByRole('button', { name: /dictate locally/i });
    await dictate.hover();
    await page.mouse.down();
    await expect(page.locator('.dictation-status')).toContainText('LISTENING');
    const preview = page.locator('.input-area').getByLabel('Live dictation');
    await emit(1);
    await expect(preview).toHaveText('make two holes 6.4');
    await emit(1);
    await expect(preview).toHaveText('make two holes 6.5 millimeters');
    await emit(119);
    await expect(preview).toContainText('and a radius of 120');
    await emit(134);
    await expect(preview).toContainText('and a radius of 254');
    await expect(preview).toContainText('make two holes 6.5 millimeters wide with another rounded corner');
    expect(await preview.evaluate(el => el.scrollTop > 0 && el.scrollHeight - el.clientHeight - el.scrollTop <= 1)).toBe(true);
    await expect(input).toHaveValue('Bracket');
    expect(await selection()).toEqual([1, 4, 'backward']);
    expect(await page.evaluate(() => (window as any).__FINISH_CALLS__)).toEqual([]);
    await page.mouse.up();
    await expect(input).toHaveValue('Bracket make two holes 6.5 millimeters wide');
    await expect(preview).toHaveCount(0);
    expect(await selection()).toEqual([1, 4, 'backward']);
    const stream = await page.evaluate(() => {
      const w = window as any;
      const id = w.__START_CALLS__[0].attemptId;
      return {
        id,
        blocksValid: w.__BLOCKS__.every((block: any, index: number) =>
          block.attemptId === id && block.sequence === index && block.sampleRate === 16000 &&
          block.samples === 4096 && block.high > 0),
        seconds: w.__BLOCKS__.length * 4096 / 16000,
        finish: w.__FINISH_CALLS__,
        remote: w.__TRANSCRIBE_CALLS__,
        sends: w.__SEND_CALLS__,
        stopped: w.__TRACK_STOPS__,
      };
    });
    expect(stream.seconds).toBeGreaterThan(65);
    expect(stream).toMatchObject({
      blocksValid: true, finish: [{ attemptId: stream.id, sequence: 255 }], remote: [], sends: [], stopped: 1,
    });
    await input.press('ControlOrMeta+z');
    await expect(input).toHaveValue('Bracket');
    await expect.poll(() => page.evaluate(() => JSON.parse(localStorage.getItem('ecky:prompt-drafts:v1') ?? '{}').alpha)).toBe('Bracket');
  });

  test('Given a canceled partial When retrying Then a late update cannot change the new preview or draft', async ({ page }) => {
    const dictate = page.getByRole('button', { name: /dictate locally/i });
    const preview = page.getByLabel('Live dictation');
    await dictate.focus();
    await page.keyboard.down('Space');
    await expect(preview).toContainText('make two holes');
    await page.evaluate(() => {
      const w = window as any;
      w.__VOICE_TRANSCRIBE_MODE__ = 'delay-block';
      w.__EMIT_PCM__();
    });
    await expect.poll(() => page.evaluate(() => typeof (window as any).__REPLY_BLOCK__)).toBe('function');
    await page.keyboard.press('Escape');
    await page.keyboard.up('Space');
    await expect(preview).toHaveCount(0);
    await expect(page.locator('.prompt-input')).toHaveValue('Bracket');
    await page.evaluate(() => { (window as any).__VOICE_TRANSCRIBE_MODE__ = 'ok'; });
    await page.keyboard.down('Space');
    await expect(preview).toHaveText('make two holes 6.4');
    await page.evaluate(() => (window as any).__REPLY_BLOCK__());
    await expect(preview).toHaveText('make two holes 6.4');
    await page.keyboard.up('Space');
    await expect(page.locator('.prompt-input')).toHaveValue('Bracket make two holes 6.5 millimeters wide');
    const ids = await page.evaluate(() => (window as any).__START_CALLS__.map((call: any) => call.attemptId));
    expect(new Set(ids).size).toBe(2);
    expect(await page.evaluate(() => (window as any).__CANCEL_CALLS__)).toEqual([ids[0]]);
    expect(await page.evaluate(() => (window as any).__FINISH_CALLS__)).toEqual([{ attemptId: ids[1], sequence: 1 }]);
  });

  test('Given a partial transcript When input is interrupted Then stop capture and discard the preview', async ({ page }) => {
    const emit = await installSyntheticAudio(page);
    const dictate = page.getByRole('button', { name: /dictate locally/i });
    await dictate.focus();
    await page.keyboard.down('Space');
    await expect(page.locator('.dictation-status')).toContainText('LISTENING');
    await emit(1);
    await expect(page.getByLabel('Live dictation')).toBeVisible();
    await page.evaluate(() => (window as any).__INTERRUPT_AUDIO__());
    await page.keyboard.up('Space');
    await expect(page.locator('.dictation-status')).toContainText('interrupted');
    await expect(page.getByLabel('Live dictation')).toHaveCount(0);
    await expect(page.locator('.prompt-input')).toHaveValue('Bracket');
    expect(await page.evaluate(() => (window as any).__TRACK_STOPS__)).toBe(1);
    expect(await page.evaluate(() => (window as any).__CANCEL_CALLS__)).toHaveLength(1);
    expect(await page.evaluate(() => (window as any).__FINISH_CALLS__)).toEqual([]);
    await expect(dictate).toBeEnabled();
  });

  test('Given capture overload When a block fails Then stop locally and preserve the draft', async ({ page }) => {
    await page.evaluate(() => { (window as any).__VOICE_TRANSCRIBE_MODE__ = 'push-error'; });
    await page.getByRole('button', { name: /dictate locally/i }).focus();
    await page.keyboard.down('Space');
    await expect(page.locator('.dictation-status')).toContainText('overloaded');
    await page.keyboard.up('Space');
    await expect(page.locator('.prompt-input')).toHaveValue('Bracket');
    await expect(page.getByLabel('Live dictation')).toHaveCount(0);
    expect(await page.evaluate(() => (window as any).__TRANSCRIBE_CALLS__)).toEqual([]);
    expect(await page.evaluate(() => (window as any).__CANCEL_CALLS__)).toHaveLength(1);
  });
});
