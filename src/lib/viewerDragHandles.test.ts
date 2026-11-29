import test from 'node:test';
import assert from 'node:assert/strict';
import {
  computeDraggedParameterValue,
  projectRayOntoAxis,
  selectVisibleDragHandles,
} from './viewerDragHandles';
import type { ParameterDragHandle } from './tauri/contracts';

test('projectRayOntoAxis projects orthogonal camera rays accurately onto 3D handle axis', () => {
  // Axis along +X from (45, 0, 0); ray straight down -Z from (49, 0, 100) hits t = +4
  const t = projectRayOntoAxis([49, 0, 100], [0, 0, -1], [45, 0, 0], [1, 0, 0]);
  assert.ok(t !== null);
  assert.ok(Math.abs(t - 4) < 1e-6);

  // Ray parallel to axis returns null
  const parallel = projectRayOntoAxis([0, 0, 0], [1, 0, 0], [45, 0, 0], [1, 0, 0]);
  assert.equal(parallel, null);
});

test('computeDraggedParameterValue applies valuePerMm, step snapping, and [min, max] clamping', () => {
  const centeredWidth = { valuePerMm: 2, min: 4, max: 30, step: 0.5 };
  assert.equal(computeDraggedParameterValue(centeredWidth, 10, 1.3), 12.5);
  assert.equal(computeDraggedParameterValue(centeredWidth, 10, 50), 30);
  assert.equal(computeDraggedParameterValue(centeredWidth, 10, -50), 4);

  const radial = { valuePerMm: 1, min: 1, max: 20, step: 1 };
  assert.equal(computeDraggedParameterValue(radial, 5, 2.4), 7);
});

test('selectVisibleDragHandles filters to selected part and respects hide/solo visibility', () => {
  const handles: ParameterDragHandle[] = [
    {
      handleId: 'drag:left:radius',
      partId: 'left',
      parameterKey: 'radius',
      label: 'radius',
      origin: [45, 0, 0],
      axis: [1, 0, 0],
      valuePerMm: 1,
      min: 1,
      max: 20,
      step: null,
    },
    {
      handleId: 'drag:right:radius',
      partId: 'right',
      parameterKey: 'radius',
      label: 'radius',
      origin: [85, 0, 0],
      axis: [1, 0, 0],
      valuePerMm: 1,
      min: 1,
      max: 20,
      step: null,
    },
  ];

  assert.deepEqual(
    selectVisibleDragHandles(handles, 'left', 3, [], null).map((h) => h.handleId),
    ['drag:left:radius'],
  );
  assert.deepEqual(selectVisibleDragHandles(handles, 'left', 3, ['left'], null), []);
  assert.deepEqual(selectVisibleDragHandles(handles, 'left', 3, [], 'right'), []);
  assert.deepEqual(selectVisibleDragHandles(handles, null, 3, [], null), []);
  assert.deepEqual(
    selectVisibleDragHandles([handles[0]], null, 1, [], null).map((h) => h.handleId),
    ['drag:left:radius'],
  );
});
