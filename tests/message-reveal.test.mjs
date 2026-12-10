import assert from 'node:assert/strict';
import test from 'node:test';
import { conversationRevealPlan } from '../src/analysis/messageReveal.ts';

const assistant = (id) => ({ id, role: 'assistant' });
const user = (id) => ({ id, role: 'user' });

test('only the latest unseen assistant message animates', () => {
  assert.deepEqual(
    conversationRevealPlan(
      [assistant('opening'), user('question'), assistant('reply'), assistant('update')],
      [],
    ),
    {
      animatedMessageId: 'update',
      supersededMessageIds: ['opening', 'reply'],
    },
  );
});

test('the active reveal remains owner after persistence marks it revealed', () => {
  assert.deepEqual(
    conversationRevealPlan(
      [assistant('opening'), assistant('current')],
      ['current'],
      'current',
    ),
    {
      animatedMessageId: 'current',
      supersededMessageIds: ['opening'],
    },
  );
});

test('a newer unseen response replaces the active reveal', () => {
  assert.deepEqual(
    conversationRevealPlan(
      [assistant('opening'), user('question'), assistant('response')],
      ['opening'],
      'opening',
    ),
    {
      animatedMessageId: 'response',
      supersededMessageIds: [],
    },
  );
});

test('revealed history and user messages never animate', () => {
  assert.deepEqual(
    conversationRevealPlan(
      [assistant('opening'), user('question')],
      ['opening'],
    ),
    {
      animatedMessageId: undefined,
      supersededMessageIds: [],
    },
  );
});
