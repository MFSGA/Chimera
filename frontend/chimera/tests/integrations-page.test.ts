/**
 * Component fixtures, not desktop or registry tests. English labels and the
 * button callbacks are observed at the UI boundary for each reported state.
 * Unexpected writes, stale retries and missing conflict guards must fail.
 */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { createElement, type ComponentType } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { createServer } from 'vite';

const modules =
  '/src/pages/(main)/main/settings/chimera/integrations/_modules/';
const hooks = `
  export const calls = [];
  export const actions = [];
  export const install = {mutate: (input) => calls.push(input)};
  export const useInstallAgentSkill = () => install;
  export const useSetCliUserPath = () => install;
  export const appImage = {data:false};
  export const useIsAppImage = () => appImage;
  export const isTauri = () => false;
`;

test('integrations show only applicable actions for agent folders and Windows PATH', async (t) => {
  const english = JSON.parse(
    readFileSync(new URL('../messages/en.json', import.meta.url), 'utf8'),
  );
  const vite = await createServer({
    root: fileURLToPath(new URL('../', import.meta.url)),
    configFile: false,
    optimizeDeps: { noDiscovery: true },
    plugins: [
      {
        name: 'integrations-fixtures',
        enforce: 'pre',
        resolveId(id) {
          if (id.startsWith('~icons/')) return '\0icon';
          if (
            [
              '@/consts',
              '@/utils',
              '@chimera/interface',
              '@chimera/ui/button',
              '@/paraglide/messages',
            ].includes(id)
          ) {
            return '\0' + id;
          }
        },
        load(id) {
          switch (id) {
            case '\0icon':
              return 'export default () => null;';
            case '\0@/consts':
              return "export const isMacOS=false, OS='windows';";
            case '\0@/utils':
              return 'export const formatError=String;';
            case '\0@chimera/interface':
              return hooks;
            case '\0@chimera/ui/button':
              return `
            import {createElement} from 'react';
            import {actions} from '@chimera/interface';
            export function Button({disabled, onClick, children}) {
              if (!disabled && onClick) actions.push(onClick);
              return createElement('button',{disabled},children);
            }`;
            case '\0@/paraglide/messages':
              return Object.keys(english)
                .filter(
                  (k) =>
                    k.startsWith('settings_integrations_') ||
                    k === 'common_copy',
                )
                .map(
                  (k) =>
                    `export {${k}} from '/src/paraglide/messages/${k}.js';`,
                )
                .join('\n');
          }
        },
      },
    ],
    oxc: { jsx: { runtime: 'automatic' } },
    server: { middlewareMode: true, ws: false },
    appType: 'custom',
    logLevel: 'error',
  });
  t.after(() => vite.close());
  const runtime = await vite.ssrLoadModule('/src/paraglide/runtime.js');
  runtime.overwriteGetLocale(() => 'en');
  const { calls, actions, install, appImage } =
    await vite.ssrLoadModule('@chimera/interface');
  async function load(name: string) {
    const { default: Component } = await vite.ssrLoadModule(
      modules + name + '.tsx',
    );
    return (props: Record<string, unknown> = {}) => {
      actions.length = 0;
      calls.length = 0;
      return renderToStaticMarkup(
        createElement(
          Component as ComponentType<Record<string, unknown>>,
          props,
        ),
      );
    };
  }
  const agent = await load('agent-skill-item');
  for (const [state, label, force] of [
    ['not_installed', 'Install', false],
    ['copy_stale', 'Refresh', false],
    ['dangling', 'Repair', false],
    ['linked_elsewhere', 'Repair', true],
    ['linked', 'updates with the app', null],
    ['copy_current', 'matches this version', null],
    ['conflict', 'left unchanged', null],
  ] as const) {
    const html = agent({
      report: { agent: 'codex', state, directory: '/kept', target: '/other' },
    });
    assert.match(html, /Codex/);
    assert.ok(html.includes(label), state);
    assert.deepEqual(calls, []);
    assert.equal(actions.length, force === null ? 0 : 1, state);
    if (force !== null) {
      actions[0]();
      assert.deepEqual(calls, [{ agent: 'codex', force }]);
    }
  }
  install.error = 'permission denied';
  install.variables = { agent: 'claude', force: false };
  assert.match(
    agent({ report: { agent: 'claude', state: 'not_installed' } }),
    /permission denied.*Retry/,
  );
  assert.match(
    agent({
      report: { agent: 'claude', state: 'conflict', directory: '/kept' },
    }),
    /\/kept/,
  );
  assert.equal(actions.length, 0);
  delete install.error;
  const cli = await load('cli-tool-item');
  for (const [state, label, enabled] of [
    ['user_path', 'Remove from PATH', false],
    ['not_installed', 'Add to PATH', true],
    ['on_path', 'On PATH', null],
    ['conflict', 'left unchanged', null],
  ] as const) {
    const html = cli({
      install,
      integration: { data: { cli: { state, executable: 'tool.exe' } } },
    });
    assert.ok(html.includes(label), state);
    assert.equal(actions.length, enabled === null ? 0 : 1, state);
    if (enabled !== null) {
      actions[0]();
      assert.deepEqual(calls, [enabled]);
    }
  }
  install.error = 'lost reply';
  const conflict = cli({
    install,
    integration: { data: { cli: { state: 'conflict', link: '/kept' } } },
  });
  assert.match(conflict, /left unchanged/);
  assert.equal(actions.length, 0);
  delete install.error;
  const other = agent({ report: { agent: 'agents', state: 'not_installed' } });
  assert.match(other, /~\/\.agents\/skills/);
  actions[0]();
  assert.deepEqual(calls, [{ agent: 'agents', force: false }]);
  const promptCard = await load('agent-prompt-card');
  assert.match(
    promptCard({ skill: '/test/skill' }),
    /Install the skill in \/test\/skill.*SKILL.md/,
  );
  appImage.data = undefined;
  assert.equal(promptCard({ skill: '/not-ready' }), '');
  appImage.data = true;
  const appImagePrompt = promptCard({ skill: '/not-ready' });
  assert.match(appImagePrompt, /install the CLI.*chimera-cli skill path/);
  assert.doesNotMatch(appImagePrompt, /not-ready/);
  appImage.data = false;
  const { remoteConnectCommand } = await vite.ssrLoadModule(
    modules + 'remote-connect-section.tsx',
  );
  const pin = Array(32).fill('BA').join(':');
  const context = remoteConnectCommand('https://app.example', pin);
  assert.ok(context.includes('--url https://app.example'));
  assert.ok(context.includes('--fingerprint ' + pin));
  assert.ok(context.endsWith('--token-stdin'));
  assert.doesNotMatch(
    remoteConnectCommand('http://app.example', null),
    /--fingerprint/,
  );
  assert.equal(
    remoteConnectCommand('https://app.example', 'invalid pin'),
    null,
  );
  assert.equal(remoteConnectCommand('https://app.example', null), null);
  assert.equal(remoteConnectCommand('http://app.example', pin), null);
  assert.equal(remoteConnectCommand('https://app.example;echo', pin), null);
  assert.equal(remoteConnectCommand('file://app.example', null), null);
  assert.match(
    remoteConnectCommand('https://[::1]:8080', pin),
    /--fingerprint/,
  );
  const web = await load('manual-skill-section');
  const html = web();
  assert.match(html, /chimera-cli skill install --agent claude/);
  assert.match(html, /MCP.*Planned/);
  assert.doesNotMatch(html, /integrations-agent-skill|integrations-cli-tool/);
  assert.deepEqual(calls, []);
  const core = await load('core-agent-skill-card');
  const prompt = core({
    skill: { name: 'test-core', installed: true, dir: '/fixture/skill' },
    serviceMode: true,
  });
  assert.match(prompt, /\/fixture\/skill/);
  assert.match(prompt, /Service mode is on/);
});
