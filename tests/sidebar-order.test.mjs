import test from 'node:test';
import assert from 'node:assert/strict';
import { applySidebarOrder, movedOrder, scopeIds, sidebarStructure } from '../src/draft/sidebarOrder.ts';

const branch = (id, parentId, branchNumber) => ({ id, parentId, branchNumber, label: id, title: 'Idea', workingMode: 'feedback' });
const documents = [
  { id: 'a', title: 'Alpha', draftNumber: 7, activeBranchId: 'a2', branches: [branch('a', null, 0), branch('a1', 'a', 1), branch('a2', 'a', 2)] },
  { id: 'b', title: 'Beta', draftNumber: 9, activeBranchId: 'b', branches: [branch('b', null, 0), branch('b1', 'b', 1)] },
];

test('idea moves carry the whole group and preserve selection and stable numbers', () => {
  const order = movedOrder(documents, 'a', null, 1);
  assert.deepEqual(order, { ids: ['b', 'a'], parentId: null });
  const next = applySidebarOrder(documents, order);
  assert.equal(next[1], documents[0]);
  assert.deepEqual(next.map(idea => idea.draftNumber), [9, 7]);
  assert.equal(next[1].activeBranchId, 'a2');
});

test('branch moves change only that parent order, not branch numbers or root placement', () => {
  const order = movedOrder(documents, 'a1', 'a', 1);
  const next = applySidebarOrder(documents, order);
  assert.deepEqual(next[0].branches.map(branch => branch.id), ['a', 'a2', 'a1']);
  assert.deepEqual(next[0].branches.map(branch => branch.branchNumber), [0, 2, 1]);
  assert.equal(next[1], documents[1]);
});

test('no-op, unknown, root, foreign-parent, and out-of-range moves are ignored', () => {
  for (const [id, parent, index] of [['a', null, 0], ['a1', null, 1], ['a', 'a', 1], ['a1', 'b', 0], ['a1', 'missing', 0], ['a1', 'a', -1], ['a1', 'a', 2]]) {
    assert.equal(movedOrder(documents, id, parent, index), null);
  }
});

test('rejects stale, duplicate and mixed-scope lists without partial application', () => {
  for (const order of [{ ids: ['a'], parentId: null }, { ids: ['a', 'a'], parentId: null },
    { ids: ['a1', 'b1'], parentId: 'a' }, { ids: ['a', 'a1'], parentId: 'a' },
    { ids: [], parentId: 'missing' }, { ids: [], parentId: 'a1' }]) {
    assert.equal(applySidebarOrder(documents, order), documents);
  }
});

test('reconciliation restores only order and retains newer labels and active state', () => {
  const moved = applySidebarOrder(documents, { ids: ['a2', 'a1'], parentId: 'a' });
  moved[0] = { ...moved[0], title: 'Edited title', activeBranchId: 'a1',
    branches: moved[0].branches.map(branch => ({ ...branch, label: 'Edited label' })) };
  const restored = applySidebarOrder(moved, { ids: ['a1', 'a2'], parentId: 'a' });
  assert.deepEqual(scopeIds(restored, 'a'), ['a1', 'a2']);
  assert.equal(restored[0].title, 'Edited title');
  assert.equal(restored[0].activeBranchId, 'a1');
  assert.ok(restored[0].branches.every(branch => branch.label === 'Edited label'));
});

test('structure invalidates membership/parent/order changes but not metadata', () => {
  assert.equal(sidebarStructure(documents), sidebarStructure(documents.map(idea => ({ ...idea, title: 'Edited', activeBranchId: 'different' }))));
  assert.notEqual(sidebarStructure(documents), sidebarStructure([...documents].reverse()));
  assert.notEqual(sidebarStructure(documents), sidebarStructure(documents.slice(1)));
});
