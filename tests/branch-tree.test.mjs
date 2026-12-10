import test from 'node:test';
import assert from 'node:assert/strict';
import { branchSubtreeIds, canCreateBranch, directBranches } from '../src/draft/branchTree.ts';

const branch = (id, parentId, branchNumber) => ({
  id, parentId, branchNumber, label: id, title: 'Idea', workingMode: 'feedback',
});
const tree = [branch('root', null, 0), branch('a', 'root', 1), branch('b', 'root', 2), branch('c', 'root', 3),
  branch('a1', 'a', 1), branch('a2', 'a', 2), branch('a11', 'a1', 1)];

test('only the main item can offer branch creation', () => {
  assert.equal(canCreateBranch(tree, 'root'), true);
  assert.equal(canCreateBranch(tree, 'a'), false);
  assert.equal(canCreateBranch(tree, 'a1'), false);
  assert.equal(canCreateBranch(tree, 'missing'), false);
});

test('the sidebar displays only one level of branches, in backend order', () => {
  assert.deepEqual(directBranches([...tree].reverse(), 'root').map(branch => branch.id), ['c', 'b', 'a']);
  assert.deepEqual(directBranches(tree, 'missing'), []);
});

test('subtree removal identifies exactly the selected branch and descendants', () => {
  assert.deepEqual(branchSubtreeIds(tree, 'a').sort(), ['a', 'a1', 'a11', 'a2']);
  assert.deepEqual(branchSubtreeIds(tree, 'a1').sort(), ['a1', 'a11']);
  assert.deepEqual(branchSubtreeIds(tree, 'b'), ['b']);
  assert.deepEqual(branchSubtreeIds(tree, 'missing'), []);
});
