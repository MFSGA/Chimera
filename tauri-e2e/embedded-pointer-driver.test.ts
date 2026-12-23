import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { runInNewContext } from 'node:vm';

// Extract the real JS embedded in Rust, not a reimplementation of the driver.
// Git for Windows may have converted the vendored source to CRLF.
const source = readFileSync(
  path.resolve(
    path.dirname(fileURLToPath(import.meta.url)),
    '../backend/tauri/vendor/tauri-plugin-wdio-webdriver/src/platform/executor.rs',
  ),
  'utf8',
).replace(
  new RegExp(String.fromCharCode(13) + String.fromCharCode(10), 'g'),
  String.fromCharCode(10),
);
const method = source.indexOf('async fn dispatch_pointer_event(');
assert.ok(method >= 0, 'Embedded pointer executor is missing');

function rawRustScript(arm: string) {
  const armStart = source.indexOf(arm, method);
  assert.ok(armStart > method, 'Pointer arm missing: ' + arm);
  const start = source.indexOf('r#"', armStart) + 3;
  const end = source.indexOf('"#', start);
  assert.ok(start > armStart && end > start, 'Pointer arm format changed');
  return source
    .slice(start, end)
    .replaceAll('{{', '{')
    .replaceAll('}}', '}')
    .replaceAll('{x}', '35')
    .replaceAll('{y}', '42')
    .replaceAll('{button}', '0')
    .replaceAll('{buttons}', '0');
}

const moveScript = rawRustScript('PointerEventType::Move => format!(');
const buttonScript = rawRustScript(
  'PointerEventType::Down | PointerEventType::Up => {',
);

class FakeEvent {
  readonly isTrusted = false;
  readonly type: string;
  readonly pointerType: string | undefined;
  readonly relatedTarget: FakeElement | null;

  constructor(type: string, init: Record<string, unknown> = {}) {
    this.type = type;
    this.pointerType = init.pointerType as string | undefined;
    this.relatedTarget =
      (init.relatedTarget as FakeElement | undefined) ?? null;
  }
}

class FakeElement {
  isConnected = true;
  parentElement: FakeElement | null = null;

  contains(target: FakeElement): boolean {
    return (
      this === target ||
      (target.parentElement !== null && this.contains(target.parentElement))
    );
  }
  events: FakeEvent[] = [];

  dispatchEvent(event: FakeEvent) {
    this.events.push(event);
    return true;
  }
}

function createHarness() {
  const first = new FakeElement();
  const second = new FakeElement();
  let selected = first;
  const browserWindow = {} as { __chimeraE2eHoveredElement?: FakeElement };
  const context = {
    document: {
      body: new FakeElement(),
      elementFromPoint: () => selected,
    },
    window: browserWindow,
    PointerEvent: FakeEvent,
    MouseEvent: FakeEvent,
  };
  const runScript = (code: string) =>
    runInNewContext(
      '(function(){ var el = document.elementFromPoint(35, 42); ' +
        'if (!el) el = document.body; ' +
        code +
        ' return true; })()',
      context,
    );
  return {
    first,
    second,
    browserWindow,
    select: (target: FakeElement) => {
      selected = target;
    },
    move: () => runScript(moveScript),
    press: (name: 'pointerdown' | 'pointerup') =>
      runScript(buttonScript.replaceAll('{pointer_name}', name)),
  };
}

test('embedded mouse move delivers a PointerEvent to Radix and a legacy mousemove', () => {
  const harness = createHarness();
  assert.equal(harness.move(), true);
  assert.deepEqual(
    harness.first.events.map((event) => event.type),
    ['pointerover', 'mouseover', 'pointermove'],
  );
  assert.equal(harness.first.events[2]?.pointerType, 'mouse');
  assert.equal(harness.first.events[2]?.isTrusted, false);
  assert.equal(harness.browserWindow.__chimeraE2eHoveredElement, harness.first);
});

test('embedded pointer transitions emit an exit and new pointerover, with related targets', () => {
  const harness = createHarness();
  harness.move();
  harness.select(harness.second);
  harness.move();
  assert.deepEqual(
    harness.first.events.map((event) => event.type),
    [
      'pointerover',
      'mouseover',
      'pointermove',
      'pointerout',
      'mouseout',
      'pointerleave',
    ],
  );
  assert.deepEqual(
    harness.second.events.map((event) => event.type),
    ['pointerover', 'mouseover', 'pointermove'],
  );
  assert.equal(harness.first.events[3]?.relatedTarget, harness.second);
  assert.equal(harness.second.events[0]?.relatedTarget, harness.first);
});

test('pointerleave reaches the exited trigger but not its shared parent', () => {
  const harness = createHarness();
  const trigger = new FakeElement();
  const shared = new FakeElement();
  harness.first.parentElement = trigger;
  trigger.parentElement = shared;
  harness.second.parentElement = shared;
  harness.move();
  harness.select(harness.second);
  harness.move();
  assert.deepEqual(
    trigger.events.map((event) => event.type),
    ['pointerleave'],
  );
  assert.equal(trigger.events[0]?.relatedTarget, harness.second);
  assert.equal(shared.events.length, 0);
});

test('repeated moves on the same target do not emit duplicate pointerover', () => {
  const harness = createHarness();
  harness.move();
  harness.move();
  assert.deepEqual(
    harness.first.events.map((event) => event.type),
    ['pointerover', 'mouseover', 'pointermove', 'pointermove'],
  );
});

test('replaced route DOM targets do not receive stale pointerout events', () => {
  const harness = createHarness();
  harness.move();
  harness.first.isConnected = false;
  harness.select(harness.second);
  harness.move();
  assert.equal(harness.first.events.length, 3);
  assert.equal(harness.second.events[0]?.type, 'pointerover');
  assert.equal(harness.second.events[0]?.relatedTarget, null);
});

test('embedded pointer down/up reach PointerEvent handlers before mouse compatibility events', () => {
  const harness = createHarness();
  harness.press('pointerdown');
  harness.press('pointerup');
  assert.deepEqual(
    harness.first.events.map((event) => event.type),
    ['pointerdown', 'pointerup'],
  );
  assert.equal(harness.first.events[0]?.pointerType, 'mouse');
});

test('embedded element input replaces the EditContext selection and reports its new caret', () => {
  const methodStart = source.indexOf('async fn send_keys_to_element(');
  const start = source.indexOf('r"(function()', methodStart);
  const end = source.indexOf('})()"', start);
  assert.ok(methodStart >= 0 && start > methodStart && end > start);
  const script = source
    .slice(start + 2, end + 4)
    .replaceAll('{{', '{')
    .replaceAll('}}', '}')
    .replaceAll('{js_var}', 'editor')
    .replaceAll('{escaped}', 'rules: 42');
  const changes: unknown[] = [];
  const editContext = {
    selectionStart: 2,
    selectionEnd: 6,
    updateText: (...args: unknown[]) => changes.push(args),
    updateSelection: (...args: unknown[]) => changes.push(args),
    dispatchEvent: (event: unknown) => changes.push(event),
  };
  class TextUpdateEvent {
    type: string;
    constructor(type: string, init: object) {
      this.type = type;
      Object.assign(this, init);
    }
  }
  runInNewContext(script, {
    window: { editor: { isConnected: true, focus() {}, editContext } },
    TextUpdateEvent,
  });
  assert.deepEqual(changes, [
    [2, 6, 'rules: 42'],
    [11, 11],
    new TextUpdateEvent('textupdate', {
      updateRangeStart: 2,
      updateRangeEnd: 6,
      text: 'rules: 42',
      selectionStart: 11,
      selectionEnd: 11,
    }),
  ]);
});
