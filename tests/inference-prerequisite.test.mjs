import assert from 'node:assert/strict';
import test from 'node:test';
import {
  analysisSettingsInstructionKey,
  isAnalysisSettingsTargetActive,
  resolveAnalysisSettingsTarget,
} from '../src/settings/analysisPrerequisite.ts';

function inferenceState(readiness) {
  return { label: 'OpenAI', readiness, accountEmail: null, model: null, error: null, lastCheckedAt: '' };
}

test('requires a ready account before analysis can start', () => {
  for (const readiness of ['signed_out', 'signing_in', 'error', 'unavailable']) {
    const state = inferenceState(readiness);
    assert.equal(resolveAnalysisSettingsTarget(state), 'openai_account', readiness);
    assert.equal(isAnalysisSettingsTargetActive('openai_account', state), true, readiness);
  }
  const ready = inferenceState('ready');
  assert.equal(resolveAnalysisSettingsTarget(ready), null);
  assert.equal(isAnalysisSettingsTargetActive('openai_account', ready), false);
});

test('keeps guidance active through failed sign-in, then clears it on success', () => {
  for (const readiness of ['signed_out', 'signing_in', 'error', 'signing_in']) {
    assert.equal(isAnalysisSettingsTargetActive('openai_account', inferenceState(readiness)), true);
  }
  assert.equal(isAnalysisSettingsTargetActive('openai_account', inferenceState('ready')), false);
});

test('distinguishes starting sign-in from completing browser sign-in', () => {
  assert.equal(analysisSettingsInstructionKey('openai_account', inferenceState('signed_out')),
    'settings.analysisRequirement.openaiSignIn');
  assert.equal(analysisSettingsInstructionKey('openai_account', inferenceState('signing_in')),
    'settings.analysisRequirement.openaiSigningIn');
});
