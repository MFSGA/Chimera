import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  edgePath,
  layoutGraph,
  NODE_HEIGHT,
  traceOf,
} from '../src/pages/(main)/main/profiles/inspect/_modules/inspect-graph';
import {
  layoutLanes,
  stepEdges,
} from '../src/pages/(main)/main/profiles/inspect/_modules/inspect-lanes';
import type {
  Stage,
  Step,
} from '../src/pages/(main)/main/profiles/inspect/_modules/inspect-steps';

// Synthetic graphs: the expected edges and coordinates follow the explicit
// chain/fork fixtures, independent of the layout implementation.
const step = (id: number, stage: Stage, next: number[] = []): Step =>
  ({
    key: `s${id}`,
    node: { id, next },
    stage,
    depth: 0,
    status: 'unchanged',
    changedCount: 0,
  }) as unknown as Step;

test('a chain stays in one lane and its nodes stay within their stage bands', () => {
  const steps = [
    step(0, 'source', [1]),
    step(1, 'source', [2]),
    step(2, 'result'),
  ];
  const geometry = layoutGraph(steps, layoutLanes(steps, steps));
  assert.equal(new Set(geometry.nodes.map((node) => node.x)).size, 1);
  assert.deepEqual(
    geometry.bands.map((band) => band.stage),
    ['source', 'result'],
  );
  for (const band of geometry.bands) {
    const nodes = geometry.nodes.filter(
      (_, i) => steps[i].stage === band.stage,
    );
    for (const node of nodes) {
      assert.ok(node.y > band.y);
      assert.ok(node.y + NODE_HEIGHT < band.y + band.height);
    }
  }
});

test('a fork opens a second lane and a merge returns to the first', () => {
  const steps = [
    step(0, 'source', [1, 2]),
    step(1, 'source', [3]),
    step(2, 'source', [3]),
    step(3, 'result'),
  ];
  const lanes = layoutLanes(steps, steps);
  assert.deepEqual(
    lanes.rows.map((row) => row.lane),
    [0, 0, 1, 0],
  );
  assert.deepEqual(lanes.rows[0].forks, [1]);
  assert.deepEqual(lanes.rows[3].merges, [1]);
  const graph = layoutGraph(steps, lanes);
  assert.ok(graph.nodes[2].x > graph.nodes[1].x);
  assert.equal(graph.nodes[0].x, graph.nodes[3].x);
});

test('a filtered node is bypassed without introducing a backward edge', () => {
  const steps = [
    step(0, 'source', [1]),
    step(1, 'source', [2]),
    step(2, 'result', [0]),
  ];
  assert.deepEqual(stepEdges(steps, [steps[0], steps[2]]), [
    { from: 's0', to: 's2' },
  ]);
  assert.deepEqual(stepEdges(steps, steps), [
    { from: 's0', to: 's1' },
    { from: 's1', to: 's2' },
  ]);
});

test('the selected trace follows predecessors and successors but excludes siblings', () => {
  const edges = [
    { from: 'a', to: 'b' },
    { from: 'a', to: 'c' },
    { from: 'b', to: 'd' },
    { from: 'c', to: 'd' },
    { from: 'd', to: 'e' },
  ];
  assert.deepEqual([...traceOf(edges, 'b')].sort(), ['a', 'b', 'd', 'e']);
  assert.deepEqual([...traceOf(edges, 'e')].sort(), ['a', 'b', 'c', 'd', 'e']);
});

test('a same-column edge is straight and a cross-column edge reaches its destination', () => {
  assert.equal(
    edgePath({ x: 10, y: 0 }, { x: 10, y: 80 }, 10),
    'M 10 0 V 60 V 80',
  );
  const path = edgePath({ x: 10, y: 0 }, { x: 10, y: 200 }, 266);
  assert.ok(path.includes('H 258'));
  assert.ok(path.includes('H 18'));
  assert.ok(path.endsWith('V 200'));
});
