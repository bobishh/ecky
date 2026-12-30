import { expect, test, type Page } from '@playwright/test';

type ProviderMockMode = 'activeMcp' | 'happy' | 'startFailure' | 'turnFailure' | 'controls' | 'delayed';

const eckyThread = {
  id: 'ecky-thread-1', title: 'Gearbox housing', summary: 'Current target: gearbox housing', updatedAt: 1787263200,
  versionCount: 0, pendingCount: 0, queuedCount: 0, errorCount: 0, status: 'active',
  finalizedAt: null, pendingConfirm: null, engineKind: 'eckyRust',
  sourceLanguage: 'eckyScheme', geometryBackend: 'eckyRust', messages: [{
    id: 'ecky-version-1', role: 'assistant', content: 'Housing V1 generated.', status: 'success', timestamp: 1787262900,
    output: { interactionMode: 'direct', title: 'Housing V1', versionName: 'V1', response: 'Housing V1 generated.' },
  }],
};

const binding = {
  eckyThreadId: eckyThread.id, codexThreadId: 'codex-owned-by-ecky-7', label: eckyThread.title,
  cwd: '/workspace/gearbox', bootstrapVersion: 1, createdAt: 1787263200, updatedAt: 1787263200,
};

const initialSnapshot = {
  binding,
  messages: [
    { id: 'codex:user-1', role: 'user', content: 'Keep wall thickness at 3 mm.', status: 'success', timestamp: 1787263000 },
    { id: 'codex:assistant-1', role: 'assistant', content: 'Wall thickness locked. Ready for mounting ribs.', status: 'success', timestamp: 1787263010 },
  ],
  liveMessages: [],
  turnTraces: [],
  nextCursor: 'older-cursor-1', backwardsCursor: 'newer-cursor-1',
  runtime: { phase: 'idle', activeTurnId: null, error: null }, queue: [],
};

const agyBinding = {
  eckyThreadId: eckyThread.id, agyConversationId: 'agy-owned-by-ecky-8', label: eckyThread.title,
  cwd: '/workspace/gearbox', bootstrapVersion: 1, createdAt: 1787263200, updatedAt: 1787263200,
};

const initialAgySnapshot = {
  binding: agyBinding,
  messages: [
    { id: 'agy:user-1', role: 'user', content: 'Inspect current constraints.', status: 'success', timestamp: 1787263000 },
    { id: 'agy:assistant-1', role: 'assistant', content: 'Constraints inspected through Ecky MCP.', status: 'success', timestamp: 1787263010 },
  ],
  liveMessages: [], nextCursor: null, backwardsCursor: null,
  turnTraces: [],
  runtime: { phase: 'idle', activeTurnId: null, error: null }, queue: [],
  capabilities: { steer: false, stop: true },
};

async function installProviderMocks(page: Page, mode: ProviderMockMode, initiallyBound = false, persistedImage = false) {
  await page.addInitScript(({ mode, eckyThread, binding, initialSnapshot, agyBinding, initialAgySnapshot, initiallyBound, persistedImage }) => {
    const w = window as any;
    localStorage.clear();
    w.__CODEX_CALLS__ = [];
    w.__JEV_CLASSIFICATIONS__ = JSON.parse(sessionStorage.getItem('e2e-jev-classifications') || '[]');
    w.__CODEX_BINDING__ = initiallyBound ? structuredClone(binding) : null;
    w.__CODEX_SNAPSHOT__ = structuredClone(initialSnapshot);
    if (persistedImage) {
      w.__CODEX_SNAPSHOT__.messages[0].attachments = [{
        path: '/workspace/gearbox/.ecky/attachments/gearbox-reference.png',
        name: 'gearbox-reference.png',
        explanation: 'Match this bearing shoulder.',
        dataUrl: 'data:image/png;base64,iVBORw0KGgo=',
        kind: 'image',
      }];
    }
    w.__AGY_BINDING__ = initiallyBound ? structuredClone(agyBinding) : null;
    w.__AGY_SNAPSHOT__ = structuredClone(initialAgySnapshot);
    w.__EVENT_HANDLERS__ = {};
    w.__AGY_VOICE_SNAPSHOT__ = null;
    w.__PUBLISH_AGY_VOICE__ = (threadId: string, phase: string, detail: string | null, terminal = true) => {
      const terminalId = terminal ? `agy-voice:${threadId}` : null;
      w.__AGY_VOICE_SNAPSHOT__ = { eckyThreadId: threadId, phase, detail, terminalId };
      if (terminalId) {
        w.__EVENT_HANDLERS__['agent-terminal-updated']?.({ payload: {
          agentId: terminalId, agentLabel: 'Agy Voice', sessionId: threadId, providerKind: 'agy',
          sessionNonce: 1, screenText: '', vtStream: 'Agy terminal ready', attentionRequired: phase === 'error',
          summary: null, active: phase !== 'closed', updatedAt: Date.now() / 1000,
        } });
      }
      w.__EVENT_HANDLERS__['agy-voice-updated']?.({ payload: w.__AGY_VOICE_SNAPSHOT__ });
    };
    w.__START_FAILURES__ = 0;
    w.__PROVIDER_WRITER_ACTIVATION_ERROR__ = null;
    w.__PROJECT_SOURCE_ERROR__ = null;
    w.__PENDING_CODEX_SENDS__ = [];
    w.__PENDING_CODEX_ACKS__ = [];
    w.__PENDING_CODEX_STEERS__ = [];
    w.__RESOLVE_CODEX_ACK__ = () => {
      const pending = w.__PENDING_CODEX_ACKS__.shift();
      if (pending) pending.resolve(structuredClone(w.__CODEX_SNAPSHOT__));
    };
    w.__REJECT_CODEX_ACK__ = (reason: string) => {
      const pending = w.__PENDING_CODEX_ACKS__.shift();
      if (pending) pending.reject(reason);
    };
    w.__REJECT_CODEX_STEER__ = (reason: string) => {
      const pending = w.__PENDING_CODEX_STEERS__.shift();
      if (pending) pending.reject(reason);
    };
    w.__RESOLVE_CODEX_STEER__ = () => {
      const pending = w.__PENDING_CODEX_STEERS__.shift();
      if (pending) pending.resolve(structuredClone(w.__CODEX_SNAPSHOT__));
    };
    w.__PENDING_QUEUE_REMOVALS__ = [];
    w.__RESOLVE_QUEUE_REMOVE__ = () => {
      const pending = w.__PENDING_QUEUE_REMOVALS__.shift();
      if (!pending) return;
      w.__CODEX_SNAPSHOT__.queue = w.__CODEX_SNAPSHOT__.queue.filter((entry: any) => entry.id !== pending.queueId);
      pending.resolve(structuredClone(w.__CODEX_SNAPSHOT__));
    };
    w.__RESOLVE_CODEX_SEND__ = () => {
      const pending = w.__PENDING_CODEX_SENDS__.shift();
      if (!pending) return;
      const sentAt = Math.floor(Date.now() / 1000);
      w.__CODEX_SNAPSHOT__ = {
        binding: structuredClone(binding),
        messages: [
          { id: 'codex:user-delayed', role: 'user', content: pending.prompt, status: 'pending', timestamp: sentAt },
          { id: 'codex:assistant-delayed', role: 'assistant', content: 'Dovetail checked.', status: 'success', timestamp: sentAt },
        ],
        liveMessages: [],
        turnTraces: [],
        nextCursor: null, backwardsCursor: 'newer-cursor-2', runtime: { phase: 'idle', activeTurnId: null, error: null }, queue: [],
      };
      w.__EMIT_CODEX_EVENT__('turn/completed');
    };
    w.__EMIT_CODEX_EVENT__ = (method: string, liveMessages?: unknown[], runtime?: unknown, turnTraces?: unknown[]) => w.__EVENT_HANDLERS__['codex-provider-updated']?.({
      event: 'codex-provider-updated', id: 1, payload: {
        threadId: binding.codexThreadId,
        method,
        ...(liveMessages ? { liveMessages } : {}),
        ...(runtime ? { runtime } : {}),
        ...(turnTraces ? { turnTraces } : {}),
      },
    });
    w.__EMIT_CODEX_OWNED_EVENT__ = (method: string, eckyThreadId = binding.eckyThreadId, threadId = binding.codexThreadId) => w.__EVENT_HANDLERS__['codex-provider-updated']?.({
      payload: { method, eckyThreadId, threadId },
    });
    w.__EMIT_AGY_EVENT__ = (method: string, liveMessages?: unknown[], runtime?: unknown, turnTraces?: unknown[]) => w.__EVENT_HANDLERS__['agy-provider-updated']?.({
      event: 'agy-provider-updated', id: 1, payload: {
        conversationId: agyBinding.agyConversationId,
        method,
        ...(liveMessages ? { liveMessages } : {}),
        ...(runtime ? { runtime } : {}),
        ...(turnTraces ? { turnTraces } : {}),
      },
    });

    const config = {
      engines: [{ id: 'api-main', name: 'API Main', provider: 'openai', apiKey: 'sk-live', model: 'gpt-5', lightModel: 'gpt-5-mini', baseUrl: '', enabled: true }],
      selectedEngineId: 'api-main', freecadCmd: '', cadTextFontPath: '', projectsRoot: '', freecadLibraryRoots: [], assets: [],
      microwave: { humId: null, dingId: null, muted: true }, voice: { sttLanguageCode: 'en-US' },
      mcp: {
        port: null, maxSessions: null, mode: mode === 'activeMcp' ? 'active' : 'passive',
        primaryAgentId: mode === 'activeMcp' ? 'gemini' : null,
        promptTimeoutSecs: 1800, eckyAstAuthoring: false,
        autoAgents: mode === 'activeMcp' ? [{ id: 'gemini', label: 'Gemini', cmd: 'gemini', args: [], enabled: true }] : [],
      },
      hasSeenOnboarding: true, connectionType: mode === 'activeMcp' ? 'mcp' : 'api_key', defaultEngineKind: 'eckyRust',
      providerModels: { codex: '', agy: '', grok: '' },
      defaultSourceLanguage: 'eckyScheme', defaultGeometryBackend: 'eckyRust', maxGenerationAttempts: 1, maxVerifyAttempts: 0,
    };

    window.__TAURI_INTERNALS__ = window.__TAURI_INTERNALS__ || {};
    window.__TAURI_INTERNALS__.metadata = {};
    window.__TAURI_INTERNALS__.transformCallback = (callback: unknown) => {
      const id = Math.floor(Math.random() * 1_000_000_000); w[`_${id}`] = callback; return id;
    };
    window.__TAURI_INTERNALS__.invoke = async (cmd: string, args?: Record<string, unknown>) => {
      w.__CODEX_CALLS__.push({ cmd, args });
      if (cmd === 'get_dictation_pack') return { language: 'en', installed: true, downloadBytes: 100, model: 'tinyasr' };
      if (cmd === 'start_codex_voice') {
        if (w.__VOICE_ERROR__) throw { code: 'provider', message: w.__VOICE_ERROR__ };
        if (!w.__CODEX_BINDING__) {
          w.__CODEX_BINDING__ = structuredClone(w.__CODEX_SNAPSHOT__.binding);
          w.__CODEX_SNAPSHOT__.messages = [];
          w.__CODEX_SNAPSHOT__.nextCursor = null;
          w.__EMIT_CODEX_OWNED_EVENT__('binding/created');
        }
        const answer = { sessionId: (args?.input as any).sessionId, threadId: 'codex-owned-by-ecky-7', sdp: 'answer-sdp' };
        if (w.__VOICE_PENDING__) return new Promise((resolve) => { w.__VOICE_RESOLVE__ = () => resolve(answer); });
        return answer;
      }
      if (cmd === 'stop_codex_voice') return null;
      if (cmd === 'get_agy_voice') return w.__AGY_VOICE_SNAPSHOT__;
      if (cmd === 'start_agy_voice' || cmd === 'stop_agy_voice') {
        const threadId = String(args?.eckyThreadId);
        if (cmd === 'start_agy_voice') {
          w.__PUBLISH_AGY_VOICE__(threadId, 'waiting', 'Waiting for Agy to become available.', false);
        } else {
          w.__PUBLISH_AGY_VOICE__(threadId, 'idle', null, Boolean(w.__AGY_VOICE_SNAPSHOT__?.terminalId));
        }
        return structuredClone(w.__AGY_VOICE_SNAPSHOT__);
      }
      if (cmd === 'plugin:event|listen') {
        const event = String(args?.event ?? ''); const handler = Number(args?.handler ?? -1);
        w.__EVENT_HANDLERS__[event] = w[`_${handler}`]; return 1;
      }
      if (cmd === 'plugin:event|unlisten') return null;
      if (cmd === 'get_config') return structuredClone(config);
      if (cmd === 'safe_save_dialog') return w.__CANCEL_DOC_SAVE__ ? null : '/tmp/worm.ecky';
      if (cmd === 'export_docs_asset') {
        if (w.__DOC_EXPORT_ERROR__) throw { code: 'persistence', message: w.__DOC_EXPORT_ERROR__ };
        return null;
      }
      if (cmd === 'open_external_url') {
        if (w.__EXTERNAL_LINK_ERROR__) throw { code: 'internal', message: w.__EXTERNAL_LINK_ERROR__ };
        return null;
      }
      if (cmd === 'save_config') {
        if (w.__CONFIG_SAVE_ERROR__) throw 'config.edn: encode: invalid config field connection-type';
        return null;
      }
      if (cmd === 'list_agent_models') {
        const provider = String(args?.cmd ?? '');
        return {
          models: provider === 'agy'
            ? ['gemini-3.7-flash-high', 'claude-sonnet-4-6']
            : ['gpt-5.6', 'gpt-5.6-mini'],
          isLive: true,
        };
      }
      if (cmd === 'list_provider_models') {
        if (w.__PROVIDER_MODEL_ERROR__) throw w.__PROVIDER_MODEL_ERROR__;
        const provider = String(args?.provider ?? '');
        return {
          models: provider === 'agy'
            ? ['gemini-3.7-flash-high', 'claude-sonnet-4-6']
            : ['gpt-6.1-sol', 'gpt-6-astra', 'gpt-6-sol', 'gpt-6-luna', 'gpt-5.6-sol', 'gpt-5.6-terra'],
          isLive: true,
        };
      }
      if (cmd === 'get_runtime_capabilities') return {
        freecad: { available: true, detail: 'Ready', path: '/mock/freecadcmd' },
        build123d: { available: true, detail: 'Ready', path: '/mock/python3' }, mesh: { available: true, detail: 'Ready', path: null },
        recommendedAuthoringContext: { engineKind: 'eckyRust', sourceLanguage: 'eckyScheme', geometryBackend: 'eckyRust' },
      };
      if (cmd === 'check_freecad') return true;
      if (cmd === 'get_default_macro') return '(model)';
      if (cmd === 'get_history') return [structuredClone(eckyThread)];
      if (cmd === 'get_jev_classification_results') return structuredClone(w.__JEV_CLASSIFICATIONS__);
      if (cmd === 'get_thread') return structuredClone(eckyThread);
      if (cmd === 'get_thread_messages_page') return { messages: structuredClone(eckyThread.messages), hasMore: false, nextBefore: null };
      if (cmd === 'get_project_source') {
        if (w.__PROJECT_SOURCE_ERROR__) throw w.__PROJECT_SOURCE_ERROR__;
        const lines = Array.from({ length: 120 }, (_, index) => index === 109
          ? '(param dryer_section_height 80mm)'
          : `; line ${index + 1}`);
        return {
          threadId: eckyThread.id,
          slug: 'c-dc939cfd',
          folder: '/Users/bogdan/Library/Application Support/com.alcoholics-audacious.ecky-cad/projects/c-dc939cfd',
          file: '/Users/bogdan/Library/Application Support/com.alcoholics-audacious.ecky-cad/projects/c-dc939cfd/model.ecky',
          source: lines.join('\n'),
        };
      }
      if (cmd === 'get_thread_latest_version' || cmd === 'get_last_design') return null;
      if (cmd === 'get_active_agent_sessions' || cmd === 'get_agent_terminal_snapshots') return [];
      if (cmd === 'get_thread_agent_state') return { threadId: args?.threadId ?? null, connectionState: 'disconnected', sessions: [], primaryAgentLabel: null, statusText: '', phase: null, busy: false, agentLabel: null, activityLabel: '', sessionId: null };
      if (cmd === 'get_mcp_server_status') return { running: true, endpointUrl: 'http://127.0.0.1:39249/mcp', sessions: [] };
      if (cmd === 'prepare_prompt_attachments') {
        return ((args?.attachments as any[]) ?? []).map((attachment: any) => ({
          ...attachment,
          path: attachment.dataUrl ? '' : `/workspace/gearbox/.ecky/attachments/${attachment.name}`,
          dataUrl: attachment.dataUrl ?? null,
        }));
      }
      if (cmd === 'prepare_prompt_workspace_capture') {
        const input = args?.input as any;
        return { path: '', name: input?.name, explanation: input?.explanation, dataUrl: input?.dataUrl, kind: 'image' };
      }
      if (cmd === 'activate_provider_writer') {
        if (w.__PROVIDER_WRITER_ACTIVATION_ERROR__) throw w.__PROVIDER_WRITER_ACTIVATION_ERROR__;
        w.__ACTIVE_PROVIDER_WRITER__ = structuredClone(args?.input ?? null);
        return null;
      }
      if (cmd === 'get_codex_takeover') {
        if (w.__CODEX_READ_ERROR__) throw { code: 'persistence', message: w.__CODEX_READ_ERROR__ };
        return w.__CODEX_BINDING__ ? structuredClone(w.__CODEX_SNAPSHOT__) : null;
      }
      if (cmd === 'get_agy_provider') return w.__AGY_BINDING__ ? structuredClone(w.__AGY_SNAPSHOT__) : null;
      if (cmd === 'get_agy_provider_messages') return { messages: [], nextCursor: null, backwardsCursor: null };
      if (cmd === 'get_codex_takeover_messages') return {
        messages: [{ id: 'codex:user-old', role: 'user', content: 'Original gearbox envelope: 120 × 80 mm.', status: 'success', timestamp: 1787250000 }],
        nextCursor: null, backwardsCursor: 'newer-cursor-2',
      };
      if (cmd === 'send_codex_takeover_prompt') {
        const input = args?.input as any;
        const prompt = String(input?.promptText ?? '');
        if (w.__DELAY_CODEX_ACK__) {
          return new Promise((resolve, reject) => w.__PENDING_CODEX_ACKS__.push({ resolve, reject }));
        }
        if (mode === 'delayed') {
          const queued = {
            id: 'queue-delayed', eckyThreadId: eckyThread.id, promptText: prompt,
            attachments: (input?.attachments ?? []).map((attachment: any) => ({
              ...attachment,
              dataUrl: attachment.dataUrl ?? 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/p9sAAAAASUVORK5CYII=',
            })),
            status: 'queued', error: null, createdAt: 1787263300, updatedAt: 1787263300,
          };
          w.__PENDING_CODEX_SENDS__.push({ prompt });
          w.__CODEX_SNAPSHOT__.queue = [queued];
          return structuredClone(w.__CODEX_SNAPSHOT__);
        }
        if (mode === 'startFailure' && w.__START_FAILURES__++ === 0) throw 'thread/start failed: Codex login expired (401 raw body)';
        w.__CODEX_BINDING__ = structuredClone(binding);
        if (mode === 'turnFailure') {
          w.__CODEX_SNAPSHOT__.queue = [{ id: 'queue-failed', eckyThreadId: eckyThread.id, promptText: prompt, attachments: [], status: 'failed', error: 'turn/start failed: workspace sandbox denied write', createdAt: 1787263300, updatedAt: 1787263300 }];
          return structuredClone(w.__CODEX_SNAPSHOT__);
        }
        if (mode === 'controls') {
          w.__CODEX_SNAPSHOT__.queue.push({ id: 'queue-2', eckyThreadId: eckyThread.id, promptText: prompt, attachments: [], status: 'queued', error: null, createdAt: 1787263300, updatedAt: 1787263300 });
          return structuredClone(w.__CODEX_SNAPSHOT__);
        }
        w.__CODEX_SNAPSHOT__ = {
          binding: structuredClone(binding),
          messages: [
            { id: 'codex:user-2', role: 'user', content: prompt, status: 'success', timestamp: 1787263300 },
            { id: 'codex:assistant-2', role: 'assistant', content: 'Four constrained ribs added and previewed.', status: 'success', timestamp: 1787263310 },
          ],
          liveMessages: [],
          turnTraces: [],
          nextCursor: null, backwardsCursor: 'newer-cursor-2', runtime: { phase: 'idle', activeTurnId: null, error: null }, queue: [],
        };
        return structuredClone(w.__CODEX_SNAPSHOT__);
      }
      if (cmd === 'send_agy_provider_prompt') {
        const prompt = String((args?.input as any)?.promptText ?? '');
        if (mode === 'startFailure') throw 'Antigravity CLI 1.0.6 does not support bidirectional stream-json; Ecky requires >=1.1.15. Run `agy update`.';
        w.__AGY_BINDING__ = structuredClone(agyBinding);
        w.__AGY_SNAPSHOT__ = {
          ...structuredClone(initialAgySnapshot),
          messages: [
            { id: 'agy:user-2', role: 'user', content: prompt, status: 'success', timestamp: 1787263300 },
            { id: 'agy:assistant-2', role: 'assistant', content: 'Current model inspected through Ecky MCP.', status: 'success', timestamp: 1787263310 },
          ],
        };
        return structuredClone(w.__AGY_SNAPSHOT__);
      }
      if (cmd === 'dispatch_agy_prompt_queue') return structuredClone(w.__AGY_SNAPSHOT__);
      if (cmd === 'stop_agy_provider') { w.__AGY_SNAPSHOT__.runtime.phase = 'stopping'; return structuredClone(w.__AGY_SNAPSHOT__); }
      if (cmd === 'retry_agy_queued_prompt' || cmd === 'remove_agy_queued_prompt') return structuredClone(w.__AGY_SNAPSHOT__);
      if (cmd === 'steer_codex_takeover') {
        const prompt = String((args?.input as any)?.promptText ?? '');
        if (w.__DELAY_CODEX_STEER__) {
          return new Promise((resolve, reject) => w.__PENDING_CODEX_STEERS__.push({ resolve, reject }));
        }
        const message = {
          id: `codex:steer:${w.__CODEX_SNAPSHOT__.messages.length}`,
          role: 'user', content: prompt, status: 'success', timestamp: Math.floor(Date.now() / 1000),
          attachments: (args?.input as any)?.attachments ?? [],
        };
        w.__CODEX_SNAPSHOT__.messages.push(message);
        if (w.__STEER_CLASSIFICATION__) {
          w.__JEV_CLASSIFICATIONS__.push({
            ...w.__STEER_CLASSIFICATION__, threadId: eckyThread.id, provider: 'codex',
            requestId: 'steer-request-1', messageId: message.id, acceptedAt: message.timestamp,
          });
          w.__EVENT_HANDLERS__['jev-classification-accepted']?.({
            event: 'jev-classification-accepted', id: 1, payload: { threadId: eckyThread.id },
          });
        }
        return structuredClone(w.__CODEX_SNAPSHOT__);
      }
      if (cmd === 'stop_codex_takeover') { w.__CODEX_SNAPSHOT__.runtime.phase = 'stopping'; return structuredClone(w.__CODEX_SNAPSHOT__); }
      if (cmd === 'dispatch_codex_prompt_queue') return structuredClone(w.__CODEX_SNAPSHOT__);
      if (cmd === 'retry_codex_queued_prompt') {
        const item = w.__CODEX_SNAPSHOT__.queue.find((entry: any) => entry.id === String(args?.queueId ?? ''));
        if (item) { item.status = 'queued'; item.error = null; } return structuredClone(w.__CODEX_SNAPSHOT__);
      }
      if (cmd === 'remove_codex_queued_prompt') {
        if (w.__QUEUE_REMOVE_ERROR__) throw w.__QUEUE_REMOVE_ERROR__;
        if (w.__DELAY_QUEUE_REMOVE__) {
          return new Promise((resolve) => w.__PENDING_QUEUE_REMOVALS__.push({ queueId: String(args?.queueId ?? ''), resolve }));
        }
        w.__CODEX_SNAPSHOT__.queue = w.__CODEX_SNAPSHOT__.queue.filter((entry: any) => entry.id !== String(args?.queueId ?? ''));
        return structuredClone(w.__CODEX_SNAPSHOT__);
      }
      if (cmd === 'get_mess_stl_path') return '/mock/mess.stl';
      return null;
    };
  }, { mode, eckyThread, binding, initialSnapshot, agyBinding, initialAgySnapshot, initiallyBound, persistedImage });
}

async function selectCodexProvider(page: Page) {
  await expect(page.locator('.boot-overlay')).toHaveCount(0);
  await page.getByRole('button', { name: 'Settings' }).click();
  const settings = page.locator('[data-window-id="settings"]');
  await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
  await expect(settings.getByRole('button', { name: 'CODEX', exact: true })).toBeVisible();
  await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
}

async function openDialogue(page: Page) {
  await page.getByRole('button', { name: 'PROJECTS' }).click();
  await page.getByRole('button', { name: 'OPEN' }).first().click();
  await page.getByRole('button', { name: 'DIALOGUE' }).click();
  await expect(page.getByRole('region', { name: 'Prompt panel' })).toBeVisible();
}

async function bootProviderDialogue(page: Page) {
  await page.goto('/'); await selectCodexProvider(page); await openDialogue(page);
  await expect(page.getByRole('button', { name: 'TAKE OVER CODEX' })).toHaveCount(0);
}

async function bootAgyDialogue(page: Page, initiallyBound = true) {
  await installProviderMocks(page, 'happy', initiallyBound);
  await page.goto('/');
  await expect(page.locator('.boot-overlay')).toHaveCount(0);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const settings = page.locator('[data-window-id="settings"]');
  await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
  await settings.getByRole('button', { name: 'AGY', exact: true }).click();
  await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
  await openDialogue(page);
}

test('Given Agy voice is requested When its PTY appears Then the terminal handles input and stays open after hanging up', async ({ page }) => {
  await bootAgyDialogue(page);
  const terminal = page.locator('[data-window-id="terminal"]');
  const launcher = page.getByRole('button', { name: 'Agent terminal', exact: true });
  const start = page.getByRole('button', { name: 'Start Agy voice conversation', exact: true });
  await page.evaluate(() => (window as any).__PUBLISH_AGY_VOICE__('some-other-thread', 'connected', null));
  await expect(start).toBeDisabled();
  const dictate = page.getByRole('button', { name: /dictate locally/i });
  await expect(dictate).toBeDisabled();
  await page.evaluate(() => (window as any).__PUBLISH_AGY_VOICE__('some-other-thread', 'closed', null));
  await expect(dictate).toBeEnabled();
  await expect(terminal).toBeHidden();
  await expect(launcher).toHaveCount(0);

  await start.click();
  await expect(dictate).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Cancel Agy voice startup', exact: true })).toBeVisible();
  await expect(terminal).toBeHidden();
  await page.evaluate(() => {
    const w = window as any;
    w.__ECKY_SPEECH_CANCELLATIONS__ = 0;
    Object.defineProperty(window, 'speechSynthesis', {
      configurable: true,
      value: { cancel: () => { w.__ECKY_SPEECH_CANCELLATIONS__ += 1; } },
    });
  });
  await page.evaluate((id) => (window as any).__PUBLISH_AGY_VOICE__(id, 'connected', 'Listening.'), eckyThread.id);
  await expect(terminal).toBeVisible();
  await expect(terminal).toContainText('CONNECTED');
  await expect.poll(() => page.evaluate(() => (window as any).__ECKY_SPEECH_CANCELLATIONS__)).toBe(1);
  await terminal.locator('.agent-terminal-window__input').fill('terminal input');
  await terminal.getByRole('button', { name: 'SEND', exact: true }).click();
  await expect.poll(() => page.evaluate(() => (window as any).__CODEX_CALLS__.findLast(
    (call: { cmd: string }) => call.cmd === 'send_agent_terminal_input',
  )?.args?.input)).toMatchObject({ agentId: `agy-voice:${eckyThread.id}`, text: 'terminal input' });

  await terminal.getByRole('button', { name: 'Hang up Agy voice', exact: true }).click();
  await expect(terminal).toContainText('IDLE');
  await expect(dictate).toBeEnabled();
  await expect(terminal).toContainText('LIVE PTY');
  await terminal.locator('.window-close').click();
  await expect(terminal).toBeHidden();
  await expect(start).toBeEnabled();
  await launcher.click();
  await expect(terminal).toBeVisible();
  const calls = await page.evaluate(() => (window as any).__CODEX_CALLS__.filter(
    (call: { cmd: string }) => ['start_agy_voice', 'stop_agy_voice', 'stop_agy_provider'].includes(call.cmd),
  ));
  expect(calls).toEqual([
    { cmd: 'start_agy_voice', args: { eckyThreadId: eckyThread.id } },
    { cmd: 'stop_agy_voice', args: { eckyThreadId: eckyThread.id } },
  ]);
});

test('Given an unbound Agy project When voice creates a binding Then Dialogue refreshes and a generic terminal stays available', async ({ page }) => {
  await bootAgyDialogue(page, false);
  const terminal = page.locator('[data-window-id="terminal"]');
  const providerReads = () => page.evaluate(() => (window as any).__CODEX_CALLS__.filter(
    (call: { cmd: string }) => call.cmd === 'get_agy_provider',
  ).length);
  await expect.poll(providerReads).toBeGreaterThan(0);
  const initialReads = await providerReads();
  await page.evaluate(() => {
    const w = window as any;
    w.__EVENT_HANDLERS__['agent-terminal-updated']?.({ payload: {
      agentId: 'model-agent', agentLabel: 'Model agent', sessionNonce: 1,
      screenText: '', vtStream: 'Generic agent terminal ready', attentionRequired: false,
      active: true, updatedAt: Date.now() / 1000,
    } });
    w.__AGY_BINDING__ = w.__AGY_SNAPSHOT__.binding;
    w.__EVENT_HANDLERS__['agy-provider-updated']?.({ payload: {
      eckyThreadId: 'some-other-project', conversationId: w.__AGY_BINDING__.agyConversationId, method: 'binding/voice',
    } });
  });
  await page.getByRole('button', { name: 'Agent terminal', exact: true }).click();
  await expect(terminal.getByLabel('Model agent terminal')).toBeVisible();
  await expect(terminal.getByRole('button', { name: 'Hang up Agy voice' })).toHaveCount(0);
  await terminal.locator('.window-close').click();
  expect(await providerReads()).toBe(initialReads);

  await page.evaluate((id) => {
    const w = window as any;
    w.__EVENT_HANDLERS__['agy-provider-updated']?.({ payload: {
      eckyThreadId: id, conversationId: w.__AGY_BINDING__.agyConversationId, method: 'binding/voice',
    } });
  }, eckyThread.id);
  await expect(page.locator('.trail-assistant').filter({ hasText: 'Constraints inspected through Ecky MCP.' })).toBeVisible();
  expect(await providerReads()).toBe(initialReads + 1);
  await expect(page.getByRole('button', { name: 'Agent terminal', exact: true })).toBeVisible();
});

test('Given Agy voice needs terminal input When the PTY reports a startup error Then it opens only for the Agy project', async ({ page }) => {
  await bootAgyDialogue(page);
  const terminal = page.locator('[data-window-id="terminal"]');
  await page.getByRole('button', { name: 'Start Agy voice conversation', exact: true }).click();
  await page.evaluate((id) => (window as any).__PUBLISH_AGY_VOICE__(
    id, 'error', 'Review the workspace trust prompt in the terminal.',
  ), eckyThread.id);
  await expect(terminal).toBeVisible();
  await expect(terminal).toContainText('Review the workspace trust prompt in the terminal.');
  await terminal.locator('.window-close').click();
  await page.getByRole('button', { name: 'Open Agy voice terminal', exact: true }).click();
  await expect(terminal).toBeVisible();

  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const settings = page.locator('[data-window-id="settings"]');
  await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
  await settings.getByRole('button', { name: 'CODEX', exact: true }).click();
  await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
  await expect(terminal).toBeHidden();
  await expect(page.getByRole('button', { name: 'Start Codex voice conversation', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Open Agy voice terminal', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Agent terminal', exact: true })).toHaveCount(0);
});

async function drawViewportAnnotation(page: Page, offset = 0) {
  if (!await page.locator('.draw-toolbar').isVisible()) await page.locator('[data-dock-id="draw"]').click();
  await expect(page.locator('.draw-toolbar')).toBeVisible();
  const bounds = await page.locator('.drawing-canvas').boundingBox();
  if (!bounds) throw new Error('Drawing canvas unavailable');
  const point = await page.locator('.drawing-canvas').evaluate((canvas) => {
    const rect = canvas.getBoundingClientRect();
    for (let y = 80; y < rect.height - 80; y += 100) {
      for (let x = 40; x < rect.width - 120; x += 100) {
        if (document.elementFromPoint(rect.x + x, rect.y + y) === canvas && document.elementFromPoint(rect.x + x + 80, rect.y + y + 40) === canvas) return { x: rect.x + x, y: rect.y + y };
      }
    }
    throw new Error('No exposed drawing area');
  });
  await page.mouse.move(point.x, point.y + offset);
  await page.mouse.down();
  await page.mouse.move(point.x + 80, point.y + 40 + offset, { steps: 8 });
  await page.mouse.up();
  await expect(page.getByText('Enabled automatically because the current viewport has annotated content.')).toBeVisible();
}

test.describe('Codex provider integration', () => {
  test('Given provider projection contains original text When dialogue opens Then user sees no internal turn policy', async ({ page }) => {
    const original = 'Покажи, что изменилось после проверки.';
    await installProviderMocks(page, 'happy', true);
    await page.addInitScript(({ original }) => {
      (window as any).__CODEX_SNAPSHOT__.messages[0].content = original;
    }, { original });
    await bootProviderDialogue(page);

    await expect(page.getByText(original, { exact: true })).toBeVisible();
    await expect(page.getByText('[TURN POLICY]', { exact: false })).toHaveCount(0);
    await expect(page.getByText('[USER MESSAGE]', { exact: false })).toHaveCount(0);

    await page.reload();
    await selectCodexProvider(page);
    await openDialogue(page);
    await expect(page.getByText(original, { exact: true })).toBeVisible();
    await expect(page.getByText('[TURN POLICY]', { exact: false })).toHaveCount(0);
  });

  test('Given bound Codex and Agy conversations When each Ecky thread opens Then both read Ecky history without provider writer activation', async ({ page }) => {
    await installProviderMocks(page, 'happy', true);
    await bootProviderDialogue(page);
    let calls = await page.evaluate(() => (window as any).__CODEX_CALLS__);
    const codexActivation = calls.findIndex((call: any) => call.cmd === 'activate_provider_writer'
      && call.args?.input?.provider === 'codex');
    const codexRead = calls.findIndex((call: any) => call.cmd === 'get_codex_takeover');
    expect(codexActivation).toBe(-1);
    expect(codexRead).toBeGreaterThanOrEqual(0);
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Wall thickness locked. Ready for mounting ribs.' })).toBeVisible();

    await page.getByRole('button', { name: 'Settings' }).click();
    const settings = page.locator('[data-window-id="settings"]');
    await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
    await settings.getByRole('button', { name: 'AGY' }).click();
    await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Constraints inspected through Ecky MCP.' })).toBeVisible();

    calls = await page.evaluate(() => (window as any).__CODEX_CALLS__);
    const agyActivation = calls.findIndex((call: any) => call.cmd === 'activate_provider_writer'
      && call.args?.input?.provider === 'agy');
    const agyRead = calls.findIndex((call: any) => call.cmd === 'get_agy_provider');
    expect(agyActivation).toBe(-1);
    expect(agyRead).toBeGreaterThanOrEqual(0);
  });

  test('Given Codex has another active writer When Ecky thread opens Then durable Ecky history renders without owner error', async ({ page }) => {
    await installProviderMocks(page, 'happy', true);
    await bootProviderDialogue(page);
    await page.evaluate(() => {
      (window as any).__PROVIDER_WRITER_ACTIVATION_ERROR__ = 'thread codex-owned-by-ecky-7 already has an active writer';
    });
    await selectCodexProvider(page);
    await openDialogue(page);

    await expect(page.locator('.trail-assistant').filter({ hasText: 'Wall thickness locked. Ready for mounting ribs.' })).toBeVisible();
    await expect(page.locator('.provider-conversation-error')).toHaveCount(0);
    const calls = await page.evaluate(() => (window as any).__CODEX_CALLS__);
    expect(calls.some((call: any) => call.cmd === 'activate_provider_writer'
      && call.args?.input?.provider === 'codex')).toBe(false);
    expect(calls.some((call: any) => call.cmd === 'get_codex_takeover')).toBe(true);
  });

  test('Given queued Codex delivery waits for another writer When Dialogue refreshes Then user sees automatic wait and later delivery', async ({ page }) => {
    await installProviderMocks(page, 'happy', true);
    await page.goto('/');
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.queue = [{
        id: 'queue-writer-wait', eckyThreadId: 'ecky-thread-1', promptText: 'Add mounting ribs.',
        attachments: [], status: 'queued', canCancel: true,
        error: 'thread codex-owned-by-ecky-7 already has an active writer',
        createdAt: 1, updatedAt: 2,
      }];
    });
    await selectCodexProvider(page);
    await openDialogue(page);

    const queue = page.getByRole('region', { name: 'Codex prompt queue' });
    await expect(queue).toContainText('Add mounting ribs.');
    await expect(queue).toContainText('Codex is busy. This request will send automatically when ready.');
    await expect(queue).not.toContainText('already has an active writer');
    await expect(queue.getByRole('button', { name: 'RETRY' })).toHaveCount(0);

    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.queue = [];
      (window as any).__CODEX_SNAPSHOT__.messages.push({
        id: 'codex:user-writer-wait', role: 'user', content: 'Add mounting ribs.',
        status: 'success', timestamp: 3,
      });
      (window as any).__EMIT_CODEX_EVENT__('queue/dispatched');
    });
    await expect(queue).toHaveCount(0);
    await expect(page.locator('.trail-user').filter({ hasText: 'Add mounting ribs.' })).toBeVisible();
  });

  test('Given Provider settings When AGY is selected Then Dialogue routes the Ecky thread to the Agy adapter', async ({ page }) => {
    await installProviderMocks(page, 'happy');
    await page.goto('/');
    await page.getByRole('button', { name: 'Settings' }).click();
    const settings = page.locator('[data-window-id="settings"]');
    await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
    await settings.getByRole('button', { name: 'AGY' }).click();
    const modelField = settings.locator('.provider-model-field');
    await modelField.locator('.select-trigger').click();
    await modelField.getByRole('button', { name: 'claude-sonnet-4-6', exact: true }).click();
    await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
    await openDialogue(page);

    const input = page.getByPlaceholder(/Type a question or design change/i);
    await input.fill('Inspect the current model through Ecky MCP.');
    await page.getByRole('button', { name: 'SEND TO AGY' }).click();

    const calls = await page.evaluate(() => (window as any).__CODEX_CALLS__);
    expect(calls.find((call: any) => call.cmd === 'save_config')?.args?.config?.connectionType).toBe('provider:agy');
    expect(calls.find((call: any) => call.cmd === 'save_config')?.args?.config?.providerModels).toEqual({
      codex: '',
      agy: 'claude-sonnet-4-6',
      grok: '',
    });
    expect(calls).toContainEqual({
      cmd: 'send_agy_provider_prompt',
      args: { input: { eckyThreadId: 'ecky-thread-1', promptText: 'Inspect the current model through Ecky MCP.', attachments: [] } },
    });
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Current model inspected through Ecky MCP.' })).toBeVisible();
  });

  test('Given Codex and AGY return LaTeX When Dialogue renders each answer Then complete formulas use math layout and an incomplete formula stays readable', async ({ page }) => {
    await installProviderMocks(page, 'happy', true);
    await page.goto('/');
    await page.evaluate(() => {
      const content = [
        'Углы от $50^\\circ$ до $75^\\circ$.',
        'Сторона $30\\text{ см}$, диаметр $\\approx 2.4\\text{ м}$.',
        'Незакрытая $формула',
      ].join('\n');
      (window as any).__CODEX_SNAPSHOT__.messages[1].content = content;
      (window as any).__AGY_SNAPSHOT__.messages[1].content = content;
    });

    await selectCodexProvider(page);
    await openDialogue(page);
    let answer = page.locator('.trail-assistant').filter({ hasText: 'Углы от' });
    await expect(answer.locator('.provider-math')).toHaveCount(4);
    await expect(answer.locator('.provider-math .katex')).toHaveCount(4);
    await expect(answer).toContainText('Незакрытая $формула');

    await page.getByRole('button', { name: 'Settings' }).click();
    const settings = page.locator('[data-window-id="settings"]');
    await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
    await settings.getByRole('button', { name: 'AGY' }).click();
    await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();

    answer = page.locator('.trail-assistant').filter({ hasText: 'Углы от' });
    await expect(answer.locator('.provider-math')).toHaveCount(4);
    await expect(answer.locator('.provider-math .katex')).toHaveCount(4);
    await expect(answer).toContainText('Незакрытая $формула');
  });

  test('Given Codex and AGY return Markdown with Mermaid When Dialogue renders each answer Then rich content and diagrams appear and invalid Mermaid exposes its error', async ({ page }) => {
    await installProviderMocks(page, 'happy', true);
    await page.goto('/');
    await page.evaluate(() => {
      const content = [
        '## Геометрия',
        '',
        '**Частота:** `3V`',
        '',
        '- PLAN',
        '- BUILD',
        '',
        'Угол $60^\\circ$.',
        '',
        '```mermaid',
        'flowchart LR',
        '  PLAN --> BUILD',
        '```',
        '',
        '```mermaid',
        'flowchart LR',
        '  BROKEN -->',
        '```',
      ].join('\n');
      (window as any).__CODEX_SNAPSHOT__.messages[1].content = content;
      (window as any).__AGY_SNAPSHOT__.messages[1].content = content;
    });

    const assertRichAnswer = async () => {
      const answer = page.locator('.trail-assistant').filter({ hasText: 'Геометрия' });
      await expect(answer.getByRole('heading', { name: 'Геометрия', level: 2 })).toBeVisible();
      await expect(answer.locator('strong')).toContainText('Частота:');
      await expect(answer.locator('code')).toContainText('3V');
      await expect(answer.getByRole('listitem')).toHaveCount(2);
      await expect(answer.locator('.provider-math .katex')).toHaveCount(1);
      await expect(answer.locator('.provider-mermaid svg')).toHaveCount(1, { timeout: 10_000 });
      await expect(answer.locator('.provider-mermaid-error')).toContainText(/Parse error|Syntax error/i);
    };

    await selectCodexProvider(page);
    await openDialogue(page);
    await assertRichAnswer();

    await page.getByRole('button', { name: 'Settings' }).click();
    const settings = page.locator('[data-window-id="settings"]');
    await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
    await settings.getByRole('button', { name: 'AGY' }).click();
    await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
    await assertRichAnswer();
  });

  test('Given provider history contains an image When dialogue reloads Then the original attachment remains visible', async ({ page }) => {
    await installProviderMocks(page, 'happy', true, true);
    await bootProviderDialogue(page);

    const image = page.locator('.trail-user .trail-image');
    await expect(image).toHaveCount(1);
    await expect(image).toHaveAttribute('src', 'data:image/png;base64,iVBORw0KGgo=');
  });

  test('Given Codex persisted a generated concept sketch When dialogue reloads Then the assistant image remains visible', async ({ page }) => {
    await installProviderMocks(page, 'happy', true);
    await page.goto('/');
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.messages[1].attachments = [{
        path: '/workspace/gearbox/.ecky/attachments/engine-sketch.png',
        name: 'engine-sketch.png',
        explanation: 'Generated concept sketch.',
        dataUrl: 'data:image/png;base64,iVBORw0KGgo=',
        kind: 'image',
      }];
    });
    await selectCodexProvider(page);
    await openDialogue(page);

    const image = page.locator('.trail-assistant .trail-image');
    await expect(image).toHaveCount(1);
    await expect(image).toHaveAttribute('src', 'data:image/png;base64,iVBORw0KGgo=');
  });

  test('Given Codex persisted an Ecky sketch MCP result When dialogue reloads Then the sketch result remains visible', async ({ page }) => {
    await installProviderMocks(page, 'happy', true);
    await page.goto('/');
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.messages.push({
        id: 'codex:mcp:engine-layout',
        role: 'assistant',
        content: 'Ecky sketch draft created · engine-layout · 1 sketch.',
        status: 'success',
        timestamp: 1787263020,
      });
    });
    await selectCodexProvider(page);
    await openDialogue(page);

    await expect(page.locator('.trail-assistant').filter({ hasText: 'Ecky sketch draft created · engine-layout · 1 sketch.' })).toBeVisible();
  });

  test('Given a Codex provider image attachment When sending Then the provider receives it and the composer clears it', async ({ page }) => {
    await installProviderMocks(page, 'happy', true);
    await bootProviderDialogue(page);

    await page.evaluate(() => {
      const container = document.querySelector('.prompt-container');
      if (!container) throw new Error('Prompt container missing');
      const transfer = new DataTransfer();
      transfer.items.add(new File(['image'], 'gearbox-reference.png', { type: 'image/png' }));
      container.dispatchEvent(new DragEvent('drop', {
        bubbles: true,
        cancelable: true,
        dataTransfer: transfer,
      }));
    });

    await expect(page.locator('.attachment-item')).toContainText('gearbox-reference.png');
    await page.locator('.att-explanation').fill('Match this bearing shoulder.');
    await page.locator('.prompt-input').fill('Update the housing from this reference.');

    const send = page.getByRole('button', { name: 'SEND TO CODEX' });
    await expect(send).toBeEnabled();
    await send.click();

    await expect(page.locator('.attachment-item')).toHaveCount(0);
    const calls = await page.evaluate(() => (window as any).__CODEX_CALLS__);
    const sendCall = calls.find((call: any) => call.cmd === 'send_codex_takeover_prompt');
    expect(sendCall).toEqual({
      cmd: 'send_codex_takeover_prompt',
      args: {
        input: {
          eckyThreadId: 'ecky-thread-1',
          promptText: 'Update the housing from this reference.',
          attachments: [{
            path: '/workspace/gearbox/.ecky/attachments/gearbox-reference.png',
            name: 'gearbox-reference.png',
            explanation: 'Match this bearing shoulder.',
            dataUrl: null,
            kind: 'image',
          }],
        },
      },
    });
  });

  test('Given provider delivery fails When sending an image Then raw error shows and the complete draft returns', async ({ page }) => {
    await installProviderMocks(page, 'startFailure', true);
    await bootProviderDialogue(page);

    await page.evaluate(() => {
      const container = document.querySelector('.prompt-container');
      if (!container) throw new Error('Prompt container missing');
      const transfer = new DataTransfer();
      transfer.items.add(new File(['image'], 'failed-reference.png', { type: 'image/png' }));
      container.dispatchEvent(new DragEvent('drop', {
        bubbles: true,
        cancelable: true,
        dataTransfer: transfer,
      }));
    });

    await expect(page.locator('.attachment-item')).toContainText('failed-reference.png');
    await page.locator('.att-explanation').fill('Keep the failed reference note.');
    await page.locator('.prompt-input').fill('Try this reference.');
    await page.getByRole('button', { name: 'SEND TO CODEX' }).click();

    await expect(page.locator('.provider-conversation-error')).toContainText('Codex login expired (401 raw body)');
    await expect(page.locator('.prompt-input')).toHaveValue('Try this reference.');
    await expect(page.locator('.attachment-item')).toContainText('failed-reference.png');
    await expect(page.locator('.att-explanation')).toHaveValue('Keep the failed reference note.');
  });

  test('Given an Ecky thread switched from AGY to Codex When config saves once Then the next message uses Codex runtime', async ({ page }) => {
    await installProviderMocks(page, 'happy', true);
    await page.goto('/');
    await page.getByRole('button', { name: 'Settings' }).click();
    const settings = page.locator('[data-window-id="settings"]');
    await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
    await settings.getByRole('button', { name: 'AGY' }).click();
    await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
    await openDialogue(page);
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Constraints inspected through Ecky MCP.' })).toBeVisible();

    await page.getByRole('button', { name: 'Settings' }).click();
    await settings.getByRole('button', { name: 'CODEX', exact: true }).click();
    await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Wall thickness locked. Ready for mounting ribs.' })).toBeVisible();
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Constraints inspected through Ecky MCP.' })).toHaveCount(0);

    const input = page.getByPlaceholder(/Type a question or design change/i);
    await input.fill('Back on Codex.');
    await page.getByRole('button', { name: 'SEND TO CODEX' }).click();
    const calls = await page.evaluate(() => (window as any).__CODEX_CALLS__);
    expect(calls.filter((call: any) => call.cmd === 'send_codex_takeover_prompt')).toHaveLength(1);
    expect(calls.filter((call: any) => call.cmd === 'send_agy_provider_prompt')).toHaveLength(0);
  });

  test('Given Codex provider settings When models are fetched Then real provider models render in the shared dropdown without API fallbacks', async ({ page }) => {
    await installProviderMocks(page, 'happy');
    await page.goto('/');
    await page.getByRole('button', { name: 'Settings' }).click();
    const settings = page.locator('[data-window-id="settings"]');
    await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();

    await settings.getByRole('button', { name: 'FETCH MODELS' }).click();
    const modelField = settings.locator('.provider-model-field');
    await modelField.locator('.select-trigger').click();
    await expect(modelField.getByRole('button', { name: 'gpt-6.1-sol', exact: true })).toBeVisible();
    await expect(modelField.getByRole('button', { name: 'gpt-4o', exact: true })).toHaveCount(0);
    await modelField.getByRole('button', { name: 'gpt-6.1-sol', exact: true }).click();
    await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();

    const calls = await page.evaluate(() => (window as any).__CODEX_CALLS__);
    expect(calls.some((call: any) => call.cmd === 'list_provider_models' && call.args?.provider === 'codex')).toBe(true);
    expect(calls.findLast((call: any) => call.cmd === 'save_config')?.args?.config?.providerModels?.codex).toBe('gpt-6.1-sol');
  });

  test('Given provider model discovery fails When models are fetched Then raw provider error remains visible', async ({ page }) => {
    await installProviderMocks(page, 'happy');
    await page.goto('/');
    await page.evaluate(() => { (window as any).__PROVIDER_MODEL_ERROR__ = 'model/list failed: subscription catalog unavailable (raw)'; });
    await page.getByRole('button', { name: 'Settings' }).click();
    const settings = page.locator('[data-window-id="settings"]');
    await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
    await settings.getByRole('button', { name: 'FETCH MODELS' }).click();
    await expect(settings.locator('.status-msg')).toContainText('model/list failed: subscription catalog unavailable (raw)');
  });

  test('Given an old Agy CLI When first delivery starts Then raw version failure remains retryable', async ({ page }) => {
    await installProviderMocks(page, 'startFailure');
    await page.goto('/');
    await page.getByRole('button', { name: 'Settings' }).click();
    const settings = page.locator('[data-window-id="settings"]');
    await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
    await settings.getByRole('button', { name: 'AGY' }).click();
    await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
    await openDialogue(page);
    const input = page.getByPlaceholder(/Type a question or design change/i);
    await input.fill('Inspect the current target.');
    await page.getByRole('button', { name: 'SEND TO AGY' }).click();
    await expect(page.locator('.provider-conversation-error')).toContainText('requires >=1.1.15');
    await expect(input).toHaveValue('Inspect the current target.');
  });

  test('Given active Agy work When Dialogue opens Then queue and STOP render without fake STEER', async ({ page }) => {
    await installProviderMocks(page, 'controls', true);
    await page.goto('/');
    await page.evaluate(() => {
      (window as any).__AGY_SNAPSHOT__.runtime = { phase: 'active', activeTurnId: 'agy-turn-1', error: null };
      (window as any).__AGY_SNAPSHOT__.liveMessages = [
        { id: 'agy:work-1', role: 'assistant', content: 'WORKING · Inspecting authored constraints', status: 'working', timestamp: 2, providerEventKind: 'activity' },
        { id: 'agy:work-2', role: 'assistant', content: 'WORKING · Validating current model', status: 'working', timestamp: 3, providerEventKind: 'activity' },
        { id: 'agy:answer-1', role: 'assistant', content: 'Проверяю соединение перед изменением.', status: 'working', timestamp: 4, providerEventKind: 'assistant' },
      ];
      (window as any).__AGY_SNAPSHOT__.messages.push({
        id: 'agy:user:active', role: 'user', content: 'Inspect the current joint.', status: 'success', timestamp: 1,
      });
      (window as any).__AGY_SNAPSHOT__.queue = [
        {
          id: 'agy-queue-active', eckyThreadId: 'ecky-thread-1', promptText: 'Inspect the current joint.',
          status: 'sending', error: null, createdAt: 1, updatedAt: 1,
        },
        {
          id: 'agy-queue-next', eckyThreadId: 'ecky-thread-1', promptText: 'Add the next rib.',
          status: 'queued', error: null, createdAt: 2, updatedAt: 2,
        },
      ];
    });
    await page.getByRole('button', { name: 'Settings' }).click();
    const settings = page.locator('[data-window-id="settings"]');
    await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
    await settings.getByRole('button', { name: 'AGY' }).click();
    await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
    await openDialogue(page);
    await expect(page.getByRole('region', { name: 'Agy prompt queue' })).toContainText('Add the next rib.');
    await expect(page.getByRole('region', { name: 'Agy prompt queue' })).not.toContainText('Inspect the current joint.');
    await expect(page.getByRole('region', { name: 'Agy prompt queue' })).not.toContainText('SENDING');
    await expect(page.getByRole('button', { name: 'STOP' })).toBeEnabled();
    await expect(page.getByRole('button', { name: 'STEER' })).toHaveCount(0);
    const agyActivity = page.getByRole('region', { name: 'Agy working activity' });
    await expect(agyActivity).toHaveCount(1);
    await expect(agyActivity.getByText('2 EVENTS')).toBeVisible();
    await expect(agyActivity.locator('.provider-working__summary')).toHaveText('WORKING · Validating current model');
    await expect(agyActivity).not.toContainText('SYSTEM MESSAGE');
    await expect(agyActivity).not.toContainText('UNKNOWN');
    await expect(agyActivity).not.toContainText('Проверяю соединение перед изменением.');
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Проверяю соединение перед изменением.' })).toBeVisible();
    await expect(agyActivity.getByText('Inspecting authored constraints')).not.toBeVisible();
    await agyActivity.getByLabel('Show Agy working details').click();
    await expect(agyActivity.getByRole('listitem')).toHaveCount(2);
    await expect(agyActivity.getByText('Inspecting authored constraints')).toBeVisible();
    await page.getByPlaceholder(/Type a question or design change/i).fill('Then inspect the fillets.');
    await expect(page.getByRole('button', { name: 'QUEUE' })).toBeEnabled();
    await expect(page.getByRole('button', { name: 'STOP' })).toHaveClass(/provider-control--stop/);
  });

  test('Given Codex provider mode When first message is sent Then Ecky creates its owned Codex conversation automatically', async ({ page }) => {
    await installProviderMocks(page, 'happy'); await bootProviderDialogue(page);
    const input = page.getByPlaceholder(/Type a question or design change/i);
    await input.fill('Add four constrained mounting ribs.');
    await page.getByRole('button', { name: 'SEND TO CODEX' }).click();
    await expect(page.locator('.trail-assistant').last()).toContainText('Four constrained ribs added and previewed.');
    const calls = await page.evaluate(() => (window as any).__CODEX_CALLS__);
    expect(calls).toContainEqual({ cmd: 'send_codex_takeover_prompt', args: { input: { eckyThreadId: 'ecky-thread-1', promptText: 'Add four constrained mounting ribs.', attachments: [] } } });
    expect(calls.some((call: any) => call.cmd === 'list_codex_threads' || call.cmd === 'take_over_codex_thread')).toBe(false);
  });

  test('Given slow Codex delivery When user sends Then pending input lives only in queue until Codex accepts it', async ({ page }) => {
    await installProviderMocks(page, 'delayed', true); await bootProviderDialogue(page);
    await expect(page.getByText('Housing V1 generated.')).toBeVisible();
    await expect(page.locator('.trail-version-event').filter({ hasText: 'Housing V1 generated.' })).toBeVisible();
    const input = page.getByPlaceholder(/Type a question or design change/i);
    await input.fill('Dovetail не вижу');
    await page.getByRole('button', { name: 'SEND TO CODEX' }).click();

    const queued = page.getByRole('region', { name: 'Codex prompt queue' });
    await expect(queued).toContainText('Dovetail не вижу');
    await expect(page.locator('.trail-user').filter({ hasText: 'Dovetail не вижу' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'SENDING...' })).toHaveCount(0);
    await input.fill('Next queued prompt');
    await expect(page.getByRole('button', { name: 'SEND TO CODEX' })).toBeEnabled();
    await input.fill('');

    await page.evaluate(() => (window as any).__RESOLVE_CODEX_SEND__());
    await expect(page.getByRole('region', { name: 'Codex prompt queue' })).toHaveCount(0);
    await expect(page.locator('.trail-user').filter({ hasText: 'Dovetail не вижу' })).toHaveCount(1);
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Dovetail checked.' })).toBeVisible();
    const visibleDialogue = await page.locator('.trail-item').evaluateAll((items) =>
      items.map((item) => item.textContent ?? '').filter((text) => text.includes('Dovetail')),
    );
    expect(visibleDialogue).toHaveLength(2);
    expect(visibleDialogue[0]).toContain('Dovetail не вижу');
    expect(visibleDialogue[1]).toContain('Dovetail checked.');
    await expect(page.getByText('Housing V1 generated.')).toBeVisible();

    await page.getByRole('button', { name: 'VERSIONS' }).click();
    await expect(page.getByText('Housing V1 generated.')).toBeVisible();
    await expect(page.getByText('Dovetail checked.')).toHaveCount(0);
    await page.getByRole('searchbox', { name: 'Search timeline' }).fill('housing v1');
    await expect(page.getByText('Housing V1 generated.')).toBeVisible();
  });

  test('Given a queued provider image When delivery is pending Then its image appears with the queued message', async ({ page }) => {
    await installProviderMocks(page, 'delayed', true); await bootProviderDialogue(page);
    await page.evaluate(() => {
      const container = document.querySelector('.prompt-container');
      if (!container) throw new Error('Prompt container missing');
      const transfer = new DataTransfer();
      transfer.items.add(new File(['image'], 'queued-reference.png', { type: 'image/png' }));
      container.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: transfer }));
    });
    await expect(page.locator('.attachment-item')).toContainText('queued-reference.png');
    await page.locator('.prompt-input').fill('Inspect this reference.');
    await page.getByRole('button', { name: 'SEND TO CODEX' }).click();

    const queued = page.getByRole('region', { name: 'Codex prompt queue' });
    await expect(queued).toContainText('Inspect this reference.');
    const image = queued.getByAltText('Queued attachment preview');
    await expect(image).toBeVisible();
    await expect(image).toHaveJSProperty('naturalWidth', 1);
  });

  test('Given a send is awaiting acceptance When capture is enabled and Draw is active Then acceptance clears both controls', async ({ page }) => {
    await installProviderMocks(page, 'happy', true); await bootProviderDialogue(page);
    await page.evaluate(() => { (window as any).__DELAY_CODEX_ACK__ = true; });
    const input = page.getByPlaceholder(/Type a question or design change/i);
    await input.fill('Check this viewport.');
    await page.getByRole('button', { name: 'SEND TO CODEX' }).click();
    await expect(input).toHaveValue('');

    const captureCheckbox = page.locator('.workspace-capture-toggle input');
    await captureCheckbox.check();
    await page.locator('[data-dock-id="draw"]').click();
    await expect(page.locator('.draw-toolbar')).toBeVisible();
    await page.evaluate(() => (window as any).__RESOLVE_CODEX_ACK__());

    await expect(captureCheckbox).not.toBeChecked();
    await expect(page.locator('.draw-toolbar')).toHaveCount(0);
  });

  test('Given slow acknowledgement When user sends Then pending prompt paints immediately and failure restores draft', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await page.goto('/'); await selectCodexProvider(page);
    await openDialogue(page);
    await page.evaluate(() => { (window as any).__DELAY_CODEX_ACK__ = true; });
    const input = page.getByPlaceholder(/Type a question or design change/i);
    await input.fill('Check bearing clearance.');
    await page.getByRole('button', { name: 'SEND TO CODEX' }).click();
    await expect(input).toHaveValue('');
    await expect(page.getByRole('region', { name: 'Codex prompt queue' })).toContainText('Check bearing clearance.');
    await page.evaluate(() => (window as any).__REJECT_CODEX_ACK__('queue write failed: disk full'));
    await expect(input).toHaveValue('Check bearing clearance.');
    await expect(page.getByRole('region', { name: 'Codex prompt queue' })).toHaveCount(0);
    await expect(page.getByText('queue write failed: disk full')).toBeVisible();
  });

  test('Given pending provider input When backend accepts it Then one durable copy replaces the pending row', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await page.goto('/'); await selectCodexProvider(page);
    await openDialogue(page);
    await page.evaluate(() => { (window as any).__DELAY_CODEX_ACK__ = true; });
    const input = page.getByPlaceholder(/Type a question or design change/i);
    await input.fill('Check bearing clearance.');
    await page.getByRole('button', { name: 'SEND TO CODEX' }).click();
    const queue = page.getByRole('region', { name: 'Codex prompt queue' });
    await expect(queue.locator('.codex-queue__item')).toHaveCount(1);
    await page.evaluate(() => {
      const w = window as any;
      w.__CODEX_SNAPSHOT__.queue = [{
        id: 'queue-accepted', eckyThreadId: 'ecky-thread-1', promptText: 'Check bearing clearance.',
        status: 'queued', error: null, createdAt: 1787263300, updatedAt: 1787263300,
      }];
      w.__RESOLVE_CODEX_ACK__();
    });
    await expect(queue.locator('.codex-queue__item')).toHaveCount(1);
    await expect(queue).toContainText('Check bearing clearance.');
    await page.evaluate(() => {
      const w = window as any;
      w.__CODEX_SNAPSHOT__.queue = [];
      w.__CODEX_SNAPSHOT__.messages.push({
        id: 'codex:accepted-bearing', role: 'user', content: 'Check bearing clearance.',
        status: 'success', timestamp: 1787263400,
      });
      w.__EMIT_CODEX_EVENT__('turn/completed');
    });
    await expect(queue).toHaveCount(0);
    await expect(page.locator('.trail-user').filter({ hasText: 'Check bearing clearance.' })).toHaveCount(1);
  });

  test('Given an identical queued prompt When user sends it again Then the new pending input remains visible', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await page.goto('/'); await selectCodexProvider(page);
    await page.evaluate(() => {
      const w = window as any;
      w.__CODEX_SNAPSHOT__.queue = [{
        id: 'queue-existing', eckyThreadId: 'ecky-thread-1', promptText: 'Check bearing clearance.',
        status: 'queued', error: null, createdAt: 1787263200, updatedAt: 1787263200,
      }];
    });
    await openDialogue(page);
    await page.evaluate(() => (window as any).__EMIT_CODEX_EVENT__('queue/updated'));
    await expect(page.getByRole('region', { name: 'Codex prompt queue' })).toContainText('Check bearing clearance.');
    await page.evaluate(() => { (window as any).__DELAY_CODEX_ACK__ = true; });
    await page.getByPlaceholder(/Type a question or design change/i).fill('Check bearing clearance.');
    await page.getByRole('button', { name: 'SEND TO CODEX' }).click();
    await expect(page.getByRole('region', { name: 'Codex prompt queue' }).locator('.codex-queue__item')).toHaveCount(2);
    await page.evaluate(() => (window as any).__REJECT_CODEX_ACK__('queue write failed: disk full'));
    await expect(page.getByRole('region', { name: 'Codex prompt queue' }).locator('.codex-queue__item')).toHaveCount(1);
  });

  test('Given active Codex turn When steering acknowledgement is slow Then user sees pending steer and failure restores draft', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await page.goto('/');
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.runtime = { phase: 'active', activeTurnId: 'turn-steer', error: null };
    });
    await selectCodexProvider(page); await openDialogue(page);
    await page.evaluate(() => { (window as any).__DELAY_CODEX_STEER__ = true; });
    const input = page.getByPlaceholder(/Type a question or design change/i);
    await input.fill('Keep ribs symmetric.');
    await page.getByRole('button', { name: 'STEER' }).click();
    await expect(input).toHaveValue('');
    await expect(page.locator('.trail-user').filter({ hasText: 'Keep ribs symmetric.' })).toHaveCount(1);
    await expect(page.getByRole('region', { name: 'Codex prompt queue' })).toHaveCount(0);
    await page.evaluate(() => (window as any).__REJECT_CODEX_STEER__('turn/steer failed: active turn changed'));
    await expect(input).toHaveValue('Keep ribs symmetric.');
    await expect(page.locator('.trail-user').filter({ hasText: 'Keep ribs symmetric.' })).toHaveCount(0);
    await expect(page.getByText('turn/steer failed: active turn changed')).toBeVisible();
  });

  test('Given an image reference during an active turn When steering Then the exact turn receives the image and the composer clears it', async ({ page }) => {
    await installProviderMocks(page, 'controls', true);
    await page.goto('/');
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.runtime = { phase: 'active', activeTurnId: 'turn-steer', error: null };
    });
    await selectCodexProvider(page); await openDialogue(page);
    await page.locator('.prompt-container').evaluate((container) => {
      const transfer = new DataTransfer();
      transfer.items.add(new File(['image'], 'steer-reference.png', { type: 'image/png' }));
      container.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: transfer }));
    });
    await expect(page.locator('.attachment-item')).toContainText('steer-reference.png');
    await page.locator('.att-explanation').fill('Inspect the highlighted shoulder.');
    await page.locator('.prompt-input').fill('Check this image first.');
    await page.getByRole('button', { name: 'STEER', exact: true }).click();
    await expect.poll(async () => page.evaluate(() => (window as any).__CODEX_CALLS__
      .find((call: any) => call.cmd === 'steer_codex_takeover')?.args?.input?.attachments)).toEqual([{
      path: '/workspace/gearbox/.ecky/attachments/steer-reference.png', name: 'steer-reference.png',
      explanation: 'Inspect the highlighted shoulder.', dataUrl: null, kind: 'image',
    }]);
    await expect(page.locator('.attachment-item')).toHaveCount(0);
    await expect(page.locator('.prompt-input')).toHaveValue('');
    await expect(page.getByRole('region', { name: 'Codex prompt queue' })).toHaveCount(0);
  });

  test('Given an annotated viewport When exiting DRAW and steering Then the sent image retains the actual strokes', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await page.goto('/');
    await page.evaluate(() => { (window as any).__CODEX_SNAPSHOT__.runtime = { phase: 'active', activeTurnId: 'turn-steer', error: null }; });
    await selectCodexProvider(page); await openDialogue(page);
    await drawViewportAnnotation(page);
    await page.locator('[data-dock-id="draw"]').click();
    await page.locator('.prompt-input').fill('Inspect the red drawing.');
    await page.getByRole('button', { name: 'STEER', exact: true }).click();
    await expect.poll(async () => page.evaluate(() => (window as any).__CODEX_CALLS__
      .find((call: any) => call.cmd === 'steer_codex_takeover')?.args?.input?.attachments?.[0]?.dataUrl)).toMatch(/^data:image\//);
    const redPixels = await page.evaluate(async () => {
      const attachment = (window as any).__CODEX_CALLS__.find((call: any) => call.cmd === 'steer_codex_takeover').args.input.attachments[0];
      const img = new Image(); img.src = attachment.dataUrl; await img.decode();
      const canvas = document.createElement('canvas'); canvas.width = img.width; canvas.height = img.height;
      const ctx = canvas.getContext('2d')!; ctx.drawImage(img, 0, 0);
      const pixels = ctx.getImageData(0, 0, img.width, img.height).data;
      let count = 0;
      for (let i = 0; i < pixels.length; i += 4) if (pixels[i] > 130 && pixels[i] > pixels[i + 1] * 1.5 && pixels[i] > pixels[i + 2] * 1.5) count++;
      return count;
    });
    expect(redPixels).toBeGreaterThan(80);
    await expect(page.locator('.trail-user').filter({ hasText: 'Inspect the red drawing.' }).locator('.trail-image')).toHaveCount(1);
    await expect(page.getByText('Enabled automatically because the current viewport has annotated content.')).toHaveCount(0);
  });

  test('Given viewport capture fails When steering Then no provider call occurs and the drawing and draft remain', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await page.goto('/');
    await page.evaluate(() => { (window as any).__CODEX_SNAPSHOT__.runtime = { phase: 'active', activeTurnId: 'turn-steer', error: null }; });
    await selectCodexProvider(page); await openDialogue(page);
    await drawViewportAnnotation(page);
    await page.evaluate(() => {
      const original = HTMLCanvasElement.prototype.getContext;
      (window as any).__RESTORE_CANVAS_CONTEXT__ = () => { HTMLCanvasElement.prototype.getContext = original; };
      HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, ...args: any[]) {
        if (args[0] === '2d' && !this.isConnected) return null;
        return (original as any).apply(this, args);
      } as any;
    });
    await page.locator('.prompt-input').fill('Check the drawing.');
    await page.getByRole('button', { name: 'STEER', exact: true }).click();
    await expect(page.locator('.provider-conversation-error')).toContainText('Workspace image capture failed');
    await expect(page.locator('.prompt-input')).toHaveValue('Check the drawing.');
    await expect(page.getByText('Enabled automatically because the current viewport has annotated content.')).toBeVisible();
    expect(await page.evaluate(() => (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'steer_codex_takeover'))).toHaveLength(0);
    await page.evaluate(() => (window as any).__RESTORE_CANVAS_CONTEXT__());
  });

  test('Given Jev rejects a drawn steering request When failure returns Then drawing and reference draft remain available', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await page.goto('/');
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.runtime = { phase: 'active', activeTurnId: 'turn-steer', error: null };
      (window as any).__DELAY_CODEX_STEER__ = true;
    });
    await selectCodexProvider(page); await openDialogue(page);
    await drawViewportAnnotation(page);
    await page.locator('.prompt-input').fill('Inspect my drawing.');
    await page.getByRole('button', { name: 'STEER', exact: true }).click();
    await expect(page.locator('.prompt-input')).toHaveValue('');
    await expect.poll(() => page.evaluate(() => (window as any).__PENDING_CODEX_STEERS__.length)).toBe(1);
    await page.evaluate(() => (window as any).__REJECT_CODEX_STEER__('Jev classifier failed: HTTP 429 raw rate-limit body'));
    await expect(page.locator('.provider-conversation-error')).toContainText('HTTP 429 raw rate-limit body');
    await expect(page.locator('.prompt-input')).toHaveValue('Inspect my drawing.');
    await expect(page.getByText('Enabled automatically because the current viewport has annotated content.')).toBeVisible();
    await expect(page.locator('.trail-user').filter({ hasText: 'Inspect my drawing.' })).toHaveCount(0);
  });

  test('Given a drawing changes while STEER is pending When delivery succeeds Then the newer drawing is retained', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await page.goto('/');
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.runtime = { phase: 'active', activeTurnId: 'turn-steer', error: null };
      (window as any).__DELAY_CODEX_STEER__ = true;
    });
    await selectCodexProvider(page); await openDialogue(page);
    await drawViewportAnnotation(page);
    await page.locator('.prompt-input').fill('Inspect this stroke.');
    await page.getByRole('button', { name: 'STEER', exact: true }).click();
    await expect.poll(() => page.evaluate(() => (window as any).__PENDING_CODEX_STEERS__.length)).toBe(1);
    await drawViewportAnnotation(page, 20);
    await page.evaluate(() => (window as any).__RESOLVE_CODEX_STEER__());
    await expect(page.getByRole('button', { name: 'STEER', exact: true })).toBeVisible();
    await expect(page.getByText('Enabled automatically because the current viewport has annotated content.')).toBeVisible();
  });

  test('Given a fresh STEER classification When backend accepts it Then probabilities appear under that steering message', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await page.goto('/');
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.runtime = { phase: 'active', activeTurnId: 'turn-steer', error: null };
      (window as any).__STEER_CLASSIFICATION__ = {
        intent: 'inspect', actionProbabilities: { answer: 0.02, plan: 0.01, clarify: 0.02, inspect: 0.85, modify: 0.1 },
      };
    });
    await selectCodexProvider(page); await openDialogue(page);
    await page.locator('.prompt-input').fill('Measure the highlighted shoulder.');
    await page.getByRole('button', { name: 'STEER', exact: true }).click();
    const message = page.locator('.trail-user').filter({ hasText: 'Measure the highlighted shoulder.' });
    await expect(message.getByLabel('Jev classification')).toContainText(/ANSWER 2%.*PLAN 1%.*CLARIFY 2%.*INSPECT 85%.*MODIFY 10%/);
    await expect(message.getByText('INSPECT 85%')).toHaveClass(/jev-classification__badge--selected/);
    await expect(page.locator('.trail-user').filter({ hasText: 'Keep wall thickness at 3 mm.' }).getByLabel('Jev classification')).toHaveCount(0);
  });

  test('Given Jev accepts a route after a message appears When provider state refreshes Then its classification appears below that message and survives reload', async ({ page }) => {
    await installProviderMocks(page, 'happy', true);
    await bootProviderDialogue(page);
    const request = page.locator('.trail-user').filter({ hasText: 'Keep wall thickness at 3 mm.' });
    await expect(request).toBeVisible();
    await expect(request.getByLabel('Jev classification')).toHaveCount(0);
    await page.evaluate(() => {
      const w = window as any;
      w.__JEV_CLASSIFICATIONS__ = [{
        threadId: 'ecky-thread-1', provider: 'codex', requestId: 'queue-1',
        messageId: 'codex:user-1', intent: 'modify',
        actionProbabilities: { answer: 0.02, plan: 0.01, clarify: 0.03, inspect: 0.01, modify: 0.93 },
        acceptedAt: 1787263000,
      }];
      sessionStorage.setItem('e2e-jev-classifications', JSON.stringify(w.__JEV_CLASSIFICATIONS__));
      w.__EVENT_HANDLERS__['jev-classification-accepted']?.({
        event: 'jev-classification-accepted', id: 1, payload: { threadId: 'ecky-thread-1' },
      });
    });
    await expect(request.getByLabel('Jev classification')).toContainText(/ANSWER 2%.*PLAN 1%.*CLARIFY 3%.*INSPECT 1%.*MODIFY 93%/);
    await expect(request.getByText('MODIFY 93%')).toHaveClass(/jev-classification__badge--selected/);
    await page.evaluate(() => {
      const w = window as any;
      w.__CODEX_SNAPSHOT__.queue = [{
        id: 'queue-next', eckyThreadId: 'ecky-thread-1', promptText: 'Inspect fit.',
        status: 'queued', error: null, createdAt: 1787263300, updatedAt: 1787263300,
      }];
      w.__JEV_CLASSIFICATIONS__.push({
        threadId: 'ecky-thread-1', provider: 'codex', requestId: 'queue-next',
        messageId: null, intent: 'inspect',
        actionProbabilities: { answer: 0.04, plan: 0.06, clarify: 0.1, inspect: 0.7, modify: 0.1 },
        acceptedAt: 1787263300,
      });
      w.__EMIT_CODEX_EVENT__('queue/updated');
      w.__EVENT_HANDLERS__['jev-classification-accepted']?.({
        event: 'jev-classification-accepted', id: 2, payload: { threadId: 'ecky-thread-1' },
      });
    });
    await expect(page.getByRole('region', { name: 'Codex prompt queue' }).getByLabel('Jev classification')).toContainText('INSPECT 70%');
    await page.reload();
    await selectCodexProvider(page);
    await openDialogue(page);
    await expect(page.locator('.trail-user').filter({ hasText: 'Keep wall thickness at 3 mm.' }).getByLabel('Jev classification')).toContainText('MODIFY 93%');
  });

  test('Given Codex thread creation fails When first message is sent Then raw error remains and retry succeeds', async ({ page }) => {
    await installProviderMocks(page, 'startFailure'); await bootProviderDialogue(page);
    const input = page.getByPlaceholder(/Type a question or design change/i);
    await input.fill('Cut the bearing seat.'); await page.getByRole('button', { name: 'SEND TO CODEX' }).click();
    await expect(page.locator('.provider-conversation-error')).toContainText('thread/start failed: Codex login expired (401 raw body)');
    await expect(input).toHaveValue('Cut the bearing seat.');
    await page.getByRole('button', { name: 'SEND TO CODEX' }).click();
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Four constrained ribs added and previewed.' })).toBeVisible();
  });

  test('Given owned conversation When dialogue opens Then cursor history resumes without discovery UI', async ({ page }) => {
    await installProviderMocks(page, 'happy', true); await bootProviderDialogue(page);
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Wall thickness locked.' })).toBeVisible();
    await page.getByRole('button', { name: 'SHOW OLDER MESSAGES' }).click();
    await expect(page.locator('.trail-user').first()).toContainText('Original gearbox envelope');
    const calls = await page.evaluate(() => (window as any).__CODEX_CALLS__);
    expect(calls.filter((call: any) => call.cmd === 'get_codex_takeover_messages')).toEqual([{ cmd: 'get_codex_takeover_messages', args: { input: { eckyThreadId: 'ecky-thread-1', cursor: 'older-cursor-1', direction: 'older' } } }]);
  });

  test('Given local provider history initially fits one page When background backfill persists older turns Then older-page control appears', async ({ page }) => {
    await installProviderMocks(page, 'happy', true);
    await page.goto('/');
    await page.evaluate(() => { (window as any).__CODEX_SNAPSHOT__.nextCursor = null; });
    await selectCodexProvider(page);
    await openDialogue(page);
    await expect(page.getByRole('button', { name: 'SHOW OLDER MESSAGES' })).toHaveCount(0);

    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.nextCursor = 'older-cursor-1';
      (window as any).__EMIT_CODEX_EVENT__('history/persisted');
    });

    await expect(page.getByRole('button', { name: 'SHOW OLDER MESSAGES' })).toBeVisible();
  });

  test('Given provider answer references current model source When user opens that reference Then Code shows the exact line and debug ids stay hidden', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', error => errors.push(error.message));
    await installProviderMocks(page, 'happy', true);
    await page.goto('/');
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.messages[1].content = [
        'Высота секции: 18 → 80 мм.',
        '',
        'Параметр: [model.ecky](/Users/bogdan/Library/Application%20Support/com.alcoholics-audacious.ecky-cad/projects/c-dc939cfd/model.ecky:110)',
        '',
        '`messageId: dc1fd5aa-a024-4d4e-97fe-a261845806d9`\\',
        '`modelId: generated-direct-occt-58b8b28e2cc2`',
      ].join('\n');
    });
    await selectCodexProvider(page);
    await openDialogue(page);

    const answer = page.locator('.trail-assistant').filter({ hasText: 'Высота секции' });
    await expect(answer).toBeVisible();
    await expect(answer).not.toContainText('messageId');
    await expect(answer).not.toContainText('modelId');
    await answer.getByRole('button', { name: 'Open model.ecky at line 110' }).click();

    const codeWindow = page.locator('[data-window-id="code"]');
    await expect(codeWindow).toBeVisible();
    await expect(codeWindow.locator('.cm-activeLine')).toContainText('(param dryer_section_height 80mm)');
    expect(new URL(page.url()).pathname).toBe('/');
    await expect(page.getByTestId('workbench-bottom-dock')).toBeVisible();
    expect(errors).toEqual([]);
  });

  test('Given a Codex answer contains an external source link When opened Then native opener handles it and dialogue stays mounted', async ({ page, context }) => {
    await installProviderMocks(page, 'happy', true);
    await page.goto('/');
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.messages[1].content = 'Исходник: [source.ecky](https://example.test/source.ecky)';
      (window as any).__WORKBENCH_SENTINEL__ = 'still-mounted';
    });
    await selectCodexProvider(page);
    await openDialogue(page);
    await page.getByRole('link', { name: 'source.ecky', exact: true }).click();
    await expect.poll(() => page.evaluate(() => (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'open_external_url'))).toEqual([
      { cmd: 'open_external_url', args: { url: 'https://example.test/source.ecky' } },
    ]);
    expect(context.pages()).toHaveLength(1);
    expect(await page.evaluate(() => (window as any).__WORKBENCH_SENTINEL__)).toBe('still-mounted');
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Исходник:' })).toBeVisible();
    await page.evaluate(() => { (window as any).__EXTERNAL_LINK_ERROR__ = 'system browser unavailable (raw opener error)'; });
    await page.getByRole('link', { name: 'source.ecky', exact: true }).click();
    await expect(page.locator('.agent-card').filter({ hasText: 'system browser unavailable (raw opener error)' })).toBeVisible();
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Исходник:' })).toBeVisible();
  });

  test('Given referenced model source cannot load When user opens the reference Then raw source error stays with the answer and Code remains closed', async ({ page }) => {
    await installProviderMocks(page, 'happy', true);
    await page.goto('/');
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.messages[1].content =
        'Параметр: [model.ecky](/Users/bogdan/Library/Application%20Support/com.alcoholics-audacious.ecky-cad/projects/c-dc939cfd/model.ecky:110)';
      (window as any).__PROJECT_SOURCE_ERROR__ = 'project source missing (raw backend body)';
    });
    await selectCodexProvider(page);
    await openDialogue(page);

    const answer = page.locator('.trail-assistant').filter({ hasText: 'Параметр' });
    await answer.getByRole('button', { name: 'Open model.ecky at line 110' }).click();

    await expect(answer.getByRole('alert')).toContainText('project source missing (raw backend body)');
    await expect(page.locator('[data-window-id="code"]')).not.toBeVisible();
  });

  test('Given an active Codex turn When stream deltas arrive Then live work renders without reloading transcript pages', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await bootProviderDialogue(page);
    const readsBefore = await page.evaluate(() =>
      (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'get_codex_takeover').length,
    );
    await page.evaluate(() => {
      const runtime = { phase: 'active', activeTurnId: 'turn-live-10', error: null };
      const thinking = {
        id: 'codex:codex-owned-by-ecky-7:reasoning-10', role: 'assistant',
        content: 'THINKING · Проверяю доступную глубину резьбы.', status: 'working', timestamp: 1787263400,
        providerEventKind: 'activity',
      };
      const tool = {
        id: 'codex:codex-owned-by-ecky-7:tool-10', role: 'assistant',
        content: 'USING TOOL · ecky_provider_mcp/ecky_ast_inspect', status: 'working', timestamp: 1787263401,
        providerEventKind: 'activity',
      };
      const answer = {
        id: 'codex:codex-owned-by-ecky-7:answer-10', role: 'assistant',
        content: 'Сейчас сверяю радиус и глубину посадки.', status: 'working', timestamp: 1787263402,
        providerEventKind: 'assistant',
      };
      (window as any).__CODEX_TRACE_MESSAGES__ = [thinking, tool, answer];
      (window as any).__CODEX_SNAPSHOT__.liveMessages = [thinking];
      (window as any).__EMIT_CODEX_EVENT__('item/reasoning/summaryTextDelta', [thinking], runtime);
    });

    const activity = page.getByRole('region', { name: 'Codex working activity' });
    await expect(activity).toHaveCount(1);
    await expect(activity.locator('.provider-working__summary')).toHaveText('THINKING · Проверяю доступную глубину резьбы.');
    await activity.getByLabel('Show Codex working details').click();
    await expect(activity.getByRole('listitem').filter({ hasText: 'Проверяю доступную глубину резьбы.' })).toBeVisible();
    await page.evaluate(() => {
      const messages = (window as any).__CODEX_TRACE_MESSAGES__;
      const runtime = { phase: 'active', activeTurnId: 'turn-live-10', error: null };
      (window as any).__CODEX_SNAPSHOT__.liveMessages = messages.slice(0, 2);
      (window as any).__EMIT_CODEX_EVENT__('item/started', messages.slice(0, 2), runtime);
    });
    await expect(activity.locator('.provider-working__summary')).toContainText('ecky_ast_inspect');
    await expect(activity.getByRole('listitem').filter({ hasText: 'Проверяю доступную глубину резьбы.' })).toBeVisible();
    await page.evaluate(() => {
      const messages = (window as any).__CODEX_TRACE_MESSAGES__;
      const runtime = { phase: 'active', activeTurnId: 'turn-live-10', error: null };
      (window as any).__CODEX_SNAPSHOT__.liveMessages = messages;
      (window as any).__EMIT_CODEX_EVENT__('item/agentMessage/delta', messages, runtime);
    });
    await expect(activity.getByText('2 EVENTS')).toBeVisible();
    await expect(activity.locator('.provider-working__summary')).toContainText('ecky_ast_inspect');
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Сейчас сверяю радиус и глубину посадки.' })).toBeVisible();
    await expect(activity.getByRole('listitem').filter({ hasText: 'Проверяю доступную глубину резьбы.' })).toBeVisible();
    expect(await page.evaluate(() =>
      (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'get_codex_takeover').length,
    )).toBe(readsBefore);
    await page.evaluate(() => {
      const snapshot = (window as any).__CODEX_SNAPSHOT__;
      const trace = {
        turnId: 'turn-live-10', status: 'interrupted', completedAt: 1787263403,
        messages: snapshot.liveMessages.map((message: any) => ({ ...message, status: 'discarded' })),
      };
      snapshot.liveMessages = [];
      snapshot.turnTraces = [trace];
      snapshot.runtime = { phase: 'idle', activeTurnId: null, error: null };
      (window as any).__EMIT_CODEX_EVENT__('turn/completed', [], snapshot.runtime, snapshot.turnTraces);
    });
    await expect(activity.getByText('STOPPED')).toBeVisible();
    await expect(activity.getByRole('listitem').filter({ hasText: 'Проверяю доступную глубину резьбы.' })).toBeVisible();
    await expect(activity.locator('.provider-working__summary')).toContainText('ecky_ast_inspect');
    await expect(activity.getByRole('listitem').allTextContents()).resolves.toEqual([
      'THINKING · Проверяю доступную глубину резьбы.',
      'USING TOOL · ecky_provider_mcp/ecky_ast_inspect',
    ]);
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Сейчас сверяю радиус и глубину посадки.' })).toBeVisible();
    await page.waitForTimeout(350);
    expect(await page.evaluate(() =>
      (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'get_codex_takeover').length,
    )).toBe(readsBefore + 1);
  });

  test('Given a provider turn starts before activity arrives When thinking or failure follows Then Ecky confirms receipt and yields to exact provider state', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await bootProviderDialogue(page);
    await page.evaluate(() => {
      const snapshot = (window as any).__CODEX_SNAPSHOT__;
      snapshot.liveMessages = [];
      snapshot.runtime = { phase: 'active', activeTurnId: 'turn-starting-12', error: null };
      (window as any).__EMIT_CODEX_EVENT__('turn/started', [], snapshot.runtime);
    });

    const activity = page.getByRole('region', { name: 'Codex working activity' });
    await expect(activity.locator('.provider-working__summary')).toHaveText(
      'THINKING · Message received. Starting work.',
    );

    await page.evaluate(() => {
      const snapshot = (window as any).__CODEX_SNAPSHOT__;
      const thinking = {
        id: 'codex:codex-owned-by-ecky-7:reasoning-12',
        role: 'assistant',
        content: 'THINKING · Inspecting current constraints.',
        status: 'working',
        timestamp: 1787263600,
        providerEventKind: 'activity',
      };
      snapshot.liveMessages = [thinking];
      (window as any).__EMIT_CODEX_EVENT__(
        'item/reasoning/summaryTextDelta',
        snapshot.liveMessages,
        snapshot.runtime,
      );
    });
    await expect(activity.locator('.provider-working__summary')).toHaveText(
      'THINKING · Inspecting current constraints.',
    );

    await page.evaluate(() => {
      const snapshot = (window as any).__CODEX_SNAPSHOT__;
      snapshot.liveMessages = [];
      snapshot.runtime = {
        phase: 'error',
        activeTurnId: null,
        error: 'provider rejected turn: raw upstream body',
      };
      (window as any).__EMIT_CODEX_EVENT__(
        'thread/status/changed',
        snapshot.liveMessages,
        snapshot.runtime,
      );
    });
    await expect(activity).toHaveCount(0);
    await expect(page.locator('.provider-conversation-error')).toContainText(
      'provider rejected turn: raw upstream body',
    );
  });

  test('Given a successful provider turn When final answer arrives Then trace collapses before the answer', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await bootProviderDialogue(page);
    await page.evaluate(() => {
      const snapshot = (window as any).__CODEX_SNAPSHOT__;
      snapshot.messages = [
        ...snapshot.messages,
        { id: 'codex:final-11', role: 'assistant', content: 'Готово: посадка проверена.', status: 'success', timestamp: 1787263501 },
      ];
      snapshot.liveMessages = [];
      snapshot.turnTraces = [{
        turnId: 'turn-live-11', status: 'success', completedAt: 1787263500,
        messages: [
          { id: 'trace-1', role: 'assistant', content: 'THINKING · Проверяю посадку.', status: 'success', timestamp: 1787263498 },
          { id: 'trace-2', role: 'assistant', content: 'USING TOOL · ecky_ast_inspect', status: 'success', timestamp: 1787263499 },
        ],
      }];
      snapshot.runtime = { phase: 'idle', activeTurnId: null, error: null };
      (window as any).__EMIT_CODEX_EVENT__('turn/completed', [], snapshot.runtime, snapshot.turnTraces);
    });

    const activity = page.getByRole('region', { name: 'Codex working activity' });
    await expect(activity.getByText('WORKED')).toBeVisible();
    await expect(activity.getByText('Проверяю посадку.')).not.toBeVisible();
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Готово: посадка проверена.' })).toBeVisible();
    const timeline = await page.locator('.trail-list > .trail-item').allTextContents();
    expect(timeline.findIndex((item) => item.includes('WORKED')))
      .toBeLessThan(timeline.findIndex((item) => item.includes('Готово: посадка проверена.')));
  });

  test('Given active work When user steers, stops, and submits Then FIFO survives compaction', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await page.goto('/'); await selectCodexProvider(page);
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.runtime = { phase: 'active', activeTurnId: 'turn-live-9', error: null };
      (window as any).__CODEX_SNAPSHOT__.queue = [{ id: 'queue-1', eckyThreadId: 'ecky-thread-1', promptText: 'Polish bearing bore.', status: 'queued', error: null, createdAt: 1, updatedAt: 1 }];
    });
    await openDialogue(page); await page.evaluate(() => (window as any).__EMIT_CODEX_EVENT__('thread/compacted')); await page.waitForTimeout(350);
    await expect(page.getByRole('button', { name: 'STOP' })).toBeEnabled();
    await expect(page.getByRole('button', { name: 'STOP' })).toHaveClass(/provider-control--stop/);
    await expect(page.getByRole('button', { name: 'STEER' })).toHaveClass(/provider-control--steer/);
    expect(await page.evaluate(() => (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'dispatch_codex_prompt_queue').length)).toBe(0);
    const input = page.getByPlaceholder(/Type a question or design change/i);
    await input.fill('Keep ribs symmetric.'); await page.getByRole('button', { name: 'STEER' }).click(); await page.getByRole('button', { name: 'STOP' }).click();
    await input.fill('Then add inspection fillets.'); await page.getByRole('button', { name: 'QUEUE' }).click();
    await expect(page.getByRole('region', { name: 'Codex prompt queue' })).toContainText('Then add inspection fillets.');
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.runtime = { phase: 'idle', activeTurnId: null, error: null };
      (window as any).__EMIT_CODEX_EVENT__('thread/status/changed');
    });
    await expect(page.getByRole('button', { name: 'STOP' })).toBeDisabled();
    const queueRows = page.getByRole('region', { name: 'Codex prompt queue' }).locator('.codex-queue__item');
    await expect(queueRows).toHaveCount(2);
    await expect(queueRows.nth(0)).toContainText('Polish bearing bore.');
    await expect(queueRows.nth(1)).toContainText('Then add inspection fillets.');
    expect(await page.evaluate(() =>
      (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'dispatch_codex_prompt_queue').length,
    )).toBe(0);
  });

  test('Given an active Codex turn When Cmd+Enter is pressed Then input steers visibly instead of entering FIFO', async ({ page }) => {
    await installProviderMocks(page, 'controls', true);
    await page.goto('/');
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.runtime = { phase: 'active', activeTurnId: 'turn-steer', error: null };
    });
    await selectCodexProvider(page);
    await openDialogue(page);

    const input = page.getByPlaceholder(/Type a question or design change/i);
    await expect(input).toHaveAttribute('placeholder', /Cmd\+Enter steer · Cmd\+Shift\+Enter queue/);
    await input.fill('ж?');
    await input.press('Meta+Enter');
    await expect(input).toHaveValue('');
    await expect(page.locator('.trail-user').filter({ hasText: 'ж?' })).toHaveCount(1);

    const calls = await page.evaluate(() => (window as any).__CODEX_CALLS__);
    expect(calls.filter((call: any) => call.cmd === 'steer_codex_takeover')).toHaveLength(1);
    expect(calls.filter((call: any) => call.cmd === 'send_codex_takeover_prompt')).toHaveLength(0);

    await input.fill('Queue this next.');
    await input.press('Meta+Shift+Enter');
    await expect(page.getByRole('region', { name: 'Codex prompt queue' })).toContainText('Queue this next.');
  });

  test('Given several queued prompts When Dialogue is compact Then rows stay readable and REMOVE exposes pending state', async ({ page }) => {
    await installProviderMocks(page, 'controls', true);
    await page.goto('/');
    await page.evaluate(() => {
      (window as any).__DELAY_QUEUE_REMOVE__ = true;
      (window as any).__CODEX_SNAPSHOT__.runtime = { phase: 'active', activeTurnId: 'turn-layout', error: null };
      (window as any).__CODEX_SNAPSHOT__.queue = [
        { id: 'queue-a', eckyThreadId: 'ecky-thread-1', promptText: 'First queued prompt.', status: 'queued', error: null, createdAt: 1, updatedAt: 1 },
        { id: 'queue-b', eckyThreadId: 'ecky-thread-1', promptText: 'Second queued prompt.', status: 'queued', error: null, createdAt: 2, updatedAt: 2 },
        { id: 'queue-c', eckyThreadId: 'ecky-thread-1', promptText: 'Third queued prompt.', status: 'queued', error: null, createdAt: 3, updatedAt: 3 },
        { id: 'queue-d', eckyThreadId: 'ecky-thread-1', promptText: 'Fourth queued prompt.', status: 'queued', error: null, createdAt: 4, updatedAt: 4 },
        { id: 'queue-e', eckyThreadId: 'ecky-thread-1', promptText: 'Fifth queued prompt.', status: 'queued', error: null, createdAt: 5, updatedAt: 5 },
      ];
    });
    await selectCodexProvider(page);
    await openDialogue(page);

    const queue = page.getByRole('region', { name: 'Codex prompt queue' });
    const rows = queue.locator('.codex-queue__item');
    await expect(rows).toHaveCount(5);
    const rowHeights = await rows.evaluateAll((items) => items.map((item) => item.getBoundingClientRect().height));
    expect(rowHeights.every((height) => height >= 28)).toBe(true);
    await expect.poll(() => queue.evaluate((element) => element.scrollHeight > element.clientHeight)).toBe(true);
    const queueBox = await queue.boundingBox();
    const inputBox = await page.getByPlaceholder(/Type a question or design change/i).boundingBox();
    expect(queueBox && inputBox && queueBox.y + queueBox.height <= inputBox.y).toBe(true);

    await rows.first().getByRole('button', { name: 'REMOVE' }).click();
    const removing = rows.first().getByRole('button', { name: 'REMOVING…' });
    await expect(removing).toBeDisabled();
    await page.evaluate(() => (window as any).__RESOLVE_QUEUE_REMOVE__());
    await expect(queue).not.toContainText('First queued prompt.');
    await expect(queue).toContainText('Second queued prompt.');
  });

  test('Given Jev classification pending When user removes request Then cancellation stays pending until Rust confirms', async ({ page }) => {
    await installProviderMocks(page, 'controls', true);
    await page.goto('/');
    await page.evaluate(() => {
      (window as any).__DELAY_QUEUE_REMOVE__ = true;
      (window as any).__CODEX_SNAPSHOT__.queue = [{
        id: 'queue-routing', eckyThreadId: 'ecky-thread-1', promptText: 'Explain then change the ribs.',
        status: 'sending', canCancel: true, error: null, createdAt: 1, updatedAt: 1,
      }];
    });
    await selectCodexProvider(page);
    await openDialogue(page);
    const queue = page.getByRole('region', { name: 'Codex prompt queue' });
    await expect(queue).toContainText('Explain then change the ribs.');
    await expect(queue.getByLabel('Jev classification')).toHaveCount(0);
    await queue.getByRole('button', { name: 'REMOVE', exact: true }).click();
    await expect(queue.getByRole('button', { name: 'REMOVING…' })).toBeDisabled();
    await expect(queue).toContainText('Explain then change the ribs.');
    await page.evaluate(() => (window as any).__RESOLVE_QUEUE_REMOVE__());
    await expect(queue).toHaveCount(0);
    const calls = await page.evaluate(() => (window as any).__CODEX_CALLS__);
    expect(calls.filter((call: any) => call.cmd === 'remove_codex_queued_prompt')).toHaveLength(1);
    expect(calls.filter((call: any) => call.cmd === 'stop_codex_takeover')).toHaveLength(0);
  });

  test('Given Jev cancellation loses dispatch race When Rust rejects removal Then request and diagnostic remain', async ({ page }) => {
    await installProviderMocks(page, 'controls', true);
    await page.goto('/');
    await page.evaluate(() => {
      (window as any).__QUEUE_REMOVE_ERROR__ = 'Codex queue item already dispatched. Use STOP for active work.';
      (window as any).__CODEX_SNAPSHOT__.queue = [{
        id: 'queue-routing', eckyThreadId: 'ecky-thread-1', promptText: 'Explain then change the ribs.',
        status: 'sending', canCancel: true, error: null, createdAt: 1, updatedAt: 1,
      }];
    });
    await selectCodexProvider(page);
    await openDialogue(page);
    const queue = page.getByRole('region', { name: 'Codex prompt queue' });
    await queue.getByRole('button', { name: 'REMOVE', exact: true }).click();
    await expect(page.getByText('Codex queue item already dispatched. Use STOP for active work.', { exact: true })).toBeVisible();
    await expect(queue).toContainText('Explain then change the ribs.');
    await expect(queue.getByRole('button', { name: 'REMOVE', exact: true })).toBeEnabled();
  });

  test('Given owned conversation When turn start fails Then transcript and retryable FIFO remain', async ({ page }) => {
    await installProviderMocks(page, 'turnFailure', true); await bootProviderDialogue(page);
    const input = page.getByPlaceholder(/Type a question or design change/i);
    await input.fill('Cut the bearing seat.'); await page.getByRole('button', { name: 'SEND TO CODEX' }).click();
    await expect(page.getByText('turn/start failed: workspace sandbox denied write')).toBeVisible();
    await expect(page.locator('.trail-assistant').filter({ hasText: 'Wall thickness locked.' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'RETRY' })).toBeVisible();
  });

  test('Given an owned provider queue When Codex desktop has no open task Then Dialogue never requires opening Codex', async ({ page }) => {
    await installProviderMocks(page, 'controls', true); await page.goto('/'); await selectCodexProvider(page);
    await openDialogue(page);
    await page.evaluate(() => {
      (window as any).__CODEX_SNAPSHOT__.queue = [{
        id: 'queue-waiting',
        eckyThreadId: 'ecky-thread-1',
        promptText: 'Deliver after task opens.',
        status: 'queued',
        error: 'Codex desktop task is not open. Open it to deliver queued messages.',
        createdAt: 1,
        updatedAt: 1,
      }];
      (window as any).__EMIT_CODEX_EVENT__('queue/dispatched');
    });

    const queue = page.getByRole('region', { name: 'Codex prompt queue' });
    await expect(queue).toContainText('QUEUED');
    await expect(queue).toContainText('Codex desktop task is not open.');
    await expect(page.getByRole('button', { name: 'OPEN CODEX TASK' })).toHaveCount(0);
  });

  test('Given an active Ecky thread When Provider config save fails Then error is global, raw, and absent from thread dialogue', async ({ page }) => {
    await installProviderMocks(page, 'happy');
    await page.goto('/');
    await page.evaluate(() => { (window as any).__CONFIG_SAVE_ERROR__ = true; });

    await page.getByRole('button', { name: 'Settings' }).click();
    const settings = page.locator('[data-window-id="settings"]');
    await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
    await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();

    await expect(settings.locator('.status-msg')).toContainText('invalid config field connection-type');
    const globalError = page.locator('.agent-card').filter({ hasText: 'invalid config field connection-type' });
    await expect(globalError.locator('.agent-card__thread')).toHaveText('ECKY APP');
    await expect(globalError).not.toHaveAttribute('data-thread-id');
    await expect(page.locator('.genie-bubble').filter({ hasText: 'Config Save Error' })).toHaveCount(0);
    await expect(page.locator('.genie-bubble').filter({ hasText: 'invalid config field connection-type' })).toHaveCount(0);
  });
});

async function installRealtimeMediaMocks(page: Page) {
  await page.addInitScript(() => {
    const w = window as any;
    w.__VOICE_MEDIA__ = [];
    Object.defineProperty(navigator, 'mediaDevices', { configurable: true, value: { getUserMedia: async () => {
      w.__VOICE_MEDIA__.push('microphone');
      const stream = new MediaStream();
      (stream as any).getTracks = () => [{ stop: () => w.__VOICE_MEDIA__.push('microphone-stop') }];
      return stream;
    } } });
    w.RTCPeerConnection = class {
      localDescription: any;
      connectionState = 'new';
      ontrack: any;
      onconnectionstatechange: any;
      addTrack() { w.__VOICE_MEDIA__.push('send-audio'); }
      createDataChannel() { return { close() {} }; }
      async createOffer() { return { type: 'offer', sdp: 'offer-sdp' }; }
      async setLocalDescription(offer: any) { this.localDescription = offer; }
      async setRemoteDescription(answer: any) {
        w.__VOICE_MEDIA__.push(answer.sdp);
        this.ontrack?.({ streams: [new MediaStream()] });
        this.connectionState = 'connected';
        this.onconnectionstatechange?.();
      }
      close() { w.__VOICE_MEDIA__.push('peer-close'); }
    };
    HTMLMediaElement.prototype.play = async function () { w.__VOICE_MEDIA__.push('play-reply'); };
  });
}

test('Given first conversation starts with voice When speech completes Then dialogue updates without any text submission', async ({ page }) => {
  await installProviderMocks(page, 'happy');
  await installRealtimeMediaMocks(page);
  await bootProviderDialogue(page);
  await page.getByRole('button', { name: 'Start Codex voice conversation' }).click();
  await expect(page.locator('.voice-status')).toContainText('LISTENING');
  await page.evaluate(() => {
    const w = window as any;
    w.__CODEX_SNAPSHOT__.messages = [
      { id: 'spoken-user', role: 'user', content: 'Сделай червяка.', status: 'success', timestamp: 1787263400 },
      { id: 'spoken-answer', role: 'assistant', content: 'Какой длины?', status: 'success', timestamp: 1787263401 },
    ];
    w.__EMIT_CODEX_OWNED_EVENT__('history/persisted');
  });
  await expect(page.locator('.trail-user').filter({ hasText: 'Сделай червяка.' })).toBeVisible();
  await expect(page.locator('.trail-assistant').filter({ hasText: 'Какой длины?' })).toBeVisible();
  expect(await page.evaluate(() => (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'send_codex_takeover_prompt'))).toHaveLength(0);
});

test('Given no Codex binding When another project emits history Then current dialogue stays unbound', async ({ page }) => {
  await installProviderMocks(page, 'happy');
  await bootProviderDialogue(page);
  const reads = await page.evaluate(() => (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'get_codex_takeover').length);
  await page.evaluate(() => (window as any).__EMIT_CODEX_OWNED_EVENT__('binding/created', 'other-project', 'other-codex-thread'));
  await page.waitForTimeout(350);
  expect(await page.evaluate(() => (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'get_codex_takeover').length)).toBe(reads);
});

test('Given first voice creates a binding When local history read fails Then raw error remains visible without sending text', async ({ page }) => {
  await installProviderMocks(page, 'happy');
  await installRealtimeMediaMocks(page);
  await bootProviderDialogue(page);
  await page.evaluate(() => { (window as any).__CODEX_READ_ERROR__ = 'local provider history unavailable (raw database detail)'; });
  await page.getByRole('button', { name: 'Start Codex voice conversation' }).click();
  await expect(page.getByText('local provider history unavailable (raw database detail)', { exact: true })).toBeVisible();
  await expect(page.locator('.voice-status')).toContainText('LISTENING');
  await expect(page.getByPlaceholder(/Type a question or design change/i)).toBeVisible();
});

for (const outcome of ['saved', 'cancelled', 'failed'] as const) {
  test(`Given bundled book source When download is ${outcome} Then workbench stays mounted`, async ({ page }) => {
    await installProviderMocks(page, 'happy');
    await page.goto('/');
    await page.evaluate((outcome) => {
      (window as any).__CANCEL_DOC_SAVE__ = outcome === 'cancelled';
      (window as any).__DOC_EXPORT_ERROR__ = outcome === 'failed' ? 'destination denied (raw filesystem error)' : null;
      (window as any).__WORKBENCH_SENTINEL__ = 'still-mounted';
    }, outcome);
    await page.getByTestId('workbench-bottom-dock').getByRole('button', { name: 'Ecky IR docs', exact: true }).click();
    const docs = page.locator('[data-window-id="docs"]');
    const link = docs.getByRole('link', { name: 'Download the complete worm', exact: true });
    const assetPath = await link.getAttribute('href');
    await link.click();
    if (outcome === 'failed') await expect(docs.getByRole('alert')).toContainText('destination denied (raw filesystem error)');
    else await expect.poll(() => page.evaluate(() => (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'safe_save_dialog').length)).toBe(1);
    expect(new URL(page.url()).pathname).toBe('/');
    expect(await page.evaluate(() => (window as any).__WORKBENCH_SENTINEL__)).toBe('still-mounted');
    await expect(page.getByTestId('workbench-bottom-dock')).toBeVisible();
    const exports = await page.evaluate(() => (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'export_docs_asset'));
    expect(exports).toHaveLength(outcome === 'cancelled' ? 0 : 1);
    if (exports.length) expect(exports[0].args).toMatchObject({ assetPath, targetPath: '/tmp/worm.ecky' });
  });
}

test('Given Codex Provider When voice starts Then microphone and spoken replies share its native session', async ({ page }) => {
  await installProviderMocks(page, 'happy', true);
  await installRealtimeMediaMocks(page);
  await bootProviderDialogue(page);
  await page.getByRole('button', { name: 'Start Codex voice conversation' }).click();
  await expect(page.getByRole('button', { name: 'Stop Codex voice conversation' })).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as any).__VOICE_MEDIA__)).toContain('play-reply');
  await expect(page.getByRole('button', { name: /dictate locally/i })).toBeDisabled();
  const calls = await page.evaluate(() => (window as any).__CODEX_CALLS__);
  expect(calls.find((call: any) => call.cmd === 'start_codex_voice').args.input).toMatchObject({ eckyThreadId: eckyThread.id, sdp: 'offer-sdp' });
  expect(calls.some((call: any) => /^(start|push|finish)_prompt_dictation$/.test(call.cmd))).toBe(false);
  await page.getByRole('button', { name: 'Stop Codex voice conversation' }).click();
  await expect(page.getByRole('button', { name: 'Start Codex voice conversation' })).toBeVisible();
  await expect(page.getByRole('button', { name: /dictate locally/i })).toBeEnabled();
  await expect.poll(() => page.evaluate(() => (window as any).__VOICE_MEDIA__)).toContain('microphone-stop');
  await expect.poll(() => page.evaluate(() => (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'stop_codex_voice').length)).toBe(1);
});

test('Given Codex voice startup fails When provider rejects Then raw error appears and microphone stops', async ({ page }) => {
  await installProviderMocks(page, 'happy', true);
  await installRealtimeMediaMocks(page);
  await bootProviderDialogue(page);
  await page.evaluate(() => { (window as any).__VOICE_ERROR__ = '403 realtime access denied by provider'; });
  await page.getByRole('button', { name: 'Start Codex voice conversation' }).click();
  await expect(page.locator('.voice-status')).toContainText('403 realtime access denied by provider');
  await expect.poll(() => page.evaluate(() => (window as any).__VOICE_MEDIA__)).toContain('microphone-stop');
});

test('Given Codex voice negotiation is pending When provider changes Then microphone stops and late session closes', async ({ page }) => {
  await installProviderMocks(page, 'happy', true);
  await installRealtimeMediaMocks(page);
  await bootProviderDialogue(page);
  await page.evaluate(() => { (window as any).__VOICE_PENDING__ = true; });
  await page.getByRole('button', { name: 'Start Codex voice conversation' }).click();
  await expect(page.locator('.voice-status')).toContainText('CONNECTING');
  await expect(page.getByRole('button', { name: /dictate locally/i })).toBeDisabled();
  await expect.poll(() => page.evaluate(() => typeof (window as any).__VOICE_RESOLVE__)).toBe('function');
  await page.getByRole('button', { name: 'Settings' }).click();
  const settings = page.locator('[data-window-id="settings"]');
  await settings.getByRole('button', { name: 'PROVIDER', exact: true }).click();
  await settings.getByRole('button', { name: 'AGY', exact: true }).click();
  await settings.getByRole('button', { name: 'SAVE REGISTRY' }).click();
  await expect(page.getByRole('button', { name: 'Start Codex voice conversation' })).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => (window as any).__VOICE_MEDIA__)).toContain('microphone-stop');
  await page.evaluate(() => (window as any).__VOICE_RESOLVE__());
  await expect.poll(() => page.evaluate(() => (window as any).__CODEX_CALLS__.filter((call: any) => call.cmd === 'stop_codex_voice').length)).toBe(1);
  expect(await page.evaluate(() => (window as any).__VOICE_MEDIA__)).not.toContain('play-reply');
});

test('Given native Codex voice error arrives before SDP acknowledgement When negotiation is pending Then raw failure stops microphone', async ({ page }) => {
  await installProviderMocks(page, 'happy', true);
  await installRealtimeMediaMocks(page);
  await bootProviderDialogue(page);
  await page.evaluate(() => { (window as any).__VOICE_PENDING__ = true; });
  await page.getByRole('button', { name: 'Start Codex voice conversation' }).click();
  await expect.poll(() => page.evaluate(() => typeof (window as any).__VOICE_RESOLVE__)).toBe('function');
  await page.evaluate(() => {
    const w = window as any;
    const sessionId = w.__CODEX_CALLS__.findLast((call: any) => call.cmd === 'start_codex_voice').args.input.sessionId;
    w.__EVENT_HANDLERS__['codex-voice-event']({ payload: {
      threadId: 'codex-owned-by-ecky-7', sessionId,
      method: 'thread/realtime/error', params: { message: '503 native voice sideband rejected (raw)' },
    } });
  });
  await expect(page.locator('.voice-status')).toContainText('503 native voice sideband rejected (raw)');
  await expect.poll(() => page.evaluate(() => (window as any).__VOICE_MEDIA__)).toContain('microphone-stop');
  await page.evaluate(() => (window as any).__VOICE_RESOLVE__());
  expect(await page.evaluate(() => (window as any).__VOICE_MEDIA__)).not.toContain('play-reply');
});

test('Given Active MCP, When an agent starts, Then its terminal streams output and accepts input', async ({ page }) => {
  await installProviderMocks(page, 'activeMcp');
  await page.goto('/');
  await expect(page.locator('.boot-overlay')).toHaveCount(0);
  const dock = page.getByRole('toolbar', { name: 'Workbench tools' });
  const button = dock.getByRole('button', { name: 'Agent terminal', exact: true });
  await expect(button).toHaveCount(0);
  await expect(dock.getByRole('button', { name: 'Terminal', exact: true })).toHaveCount(0);

  const emit = async (delta: string) => {
    await page.evaluate((vtDelta) => {
      (window as any).__EVENT_HANDLERS__['agent-terminal-updated']?.({ payload: {
        agentId: 'gemini', agentLabel: 'Gemini', sessionId: 'mcp-session', providerKind: 'gemini',
        sessionNonce: 1, screenText: '', vtStream: '', vtDelta, attentionRequired: false,
        summary: null, active: true, updatedAt: Date.now() / 1000,
      } });
    }, delta);
  };

  await emit('Agent ready');
  await button.click();
  const panel = page.locator('[data-window-id="terminal"]');
  await expect(panel).toContainText('Agent ready');
  await page.keyboard.press('y');
  await expect.poll(() => page.evaluate(() => (window as any).__CODEX_CALLS__.find(
    (call: { cmd: string }) => call.cmd === 'send_agent_terminal_input',
  )?.args.input)).toMatchObject({ agentId: 'gemini', text: 'y', submit: false });

  const composer = panel.locator('.agent-terminal-window__input');
  await composer.fill('Draft input');
  await emit(' for input');
  await expect(panel).toContainText('Agent ready for input');
  await expect(composer).toBeFocused();
});
