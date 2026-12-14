import assert from 'node:assert/strict';
import test from 'node:test';
import { de, en, es, fr } from '../src/i18n/catalogs.ts';
import {
  normalizeUiLocale,
  resolveInitialUiLocale,
} from '../src/i18n/locale.ts';
import { openAiAccountCopy } from '../src/settings/statusCopy.ts';

const catalogs = { en, de, fr, es };

test('keeps the empty workspace label identical in every language', () => {
  for (const catalog of Object.values(catalogs)) {
    assert.equal(catalog['editor.emptyTitle'], 'Kenon');
  }
});

test('keeps model picker labels short without explicit-choice placeholder copy', () => {
  assert.deepEqual(
    Object.fromEntries(Object.entries(catalogs).map(([locale, catalog]) => [
      locale, catalog['settings.openaiModel'],
    ])),
    { en: 'Model', de: 'Modell', fr: 'Modèle', es: 'Modelo' },
  );
  for (const catalog of Object.values(catalogs)) {
    assert.equal('settings.chooseReasoning' in catalog, false);
  }
});

function translatedStatus(locale, copy) {
  return catalogs[locale][copy.key].replace(/{{(\w+)}}/g, (_, name) => {
    assert.ok(copy.values && name in copy.values, `${locale}.${copy.key}.${name}`);
    return String(copy.values[name]);
  });
}

test('normalizes supported regional locale identifiers', () => {
  assert.equal(normalizeUiLocale('de-DE'), 'de');
  assert.equal(normalizeUiLocale('FR_fr'), 'fr');
  assert.equal(normalizeUiLocale('es'), 'es');
});

test('rejects unsupported and invalid stored locales', () => {
  assert.equal(normalizeUiLocale('it-IT'), null);
  assert.equal(normalizeUiLocale(''), null);
  assert.equal(normalizeUiLocale(null), null);
});

test('uses the first supported browser locale and otherwise English', () => {
  assert.equal(resolveInitialUiLocale(['pt-BR', 'de-DE', 'en-US']), 'de');
  assert.equal(resolveInitialUiLocale(['it-IT']), 'en');
});

test('keeps translation keys and interpolation variables aligned', () => {
  const sourceKeys = Object.keys(en).sort();
  const variables = (value) => [...value.matchAll(/{{(\w+)}}/g)]
    .map((match) => match[1])
    .sort();

  for (const [locale, catalog] of Object.entries(catalogs)) {
    assert.deepEqual(Object.keys(catalog).sort(), sourceKeys, `${locale} keys`);
    for (const key of sourceKeys) {
      assert.deepEqual(variables(catalog[key]), variables(en[key]), `${locale}.${key} variables`);
    }
  }
});

test('uses compact idiomatic creation and sidebar controls', () => {
  assert.deepEqual(
    Object.fromEntries(Object.entries(catalogs).map(([locale, catalog]) => [
      locale,
      {
        submit: catalog['create.submit'],
        starting: catalog['create.starting'],
        showSidebar: catalog['sidebar.show'],
        hideSidebar: catalog['sidebar.hide'],
      },
    ])),
    {
      en: {
        submit: 'Create document',
        starting: 'Creating...',
        showSidebar: 'Show sidebar',
        hideSidebar: 'Hide sidebar',
      },
      de: {
        submit: 'Dokument erstellen',
        starting: 'Wird erstellt...',
        showSidebar: 'Sidebar einblenden',
        hideSidebar: 'Sidebar ausblenden',
      },
      fr: {
        submit: 'Créer le document',
        starting: 'Création...',
        showSidebar: 'Afficher la barre latérale',
        hideSidebar: 'Masquer la barre latérale',
      },
      es: {
        submit: 'Crear documento',
        starting: 'Creando...',
        showSidebar: 'Mostrar la barra lateral',
        hideSidebar: 'Ocultar la barra lateral',
      },
    },
  );
});

test('uses document language on user-facing controls', () => {
  const documentSurfaceKeys = [
    'editor.nameDocument',
    'editor.editTitle',
    'create.titleLabel',
    'delete.title',
    'delete.description',
    'delete.descriptionUntitled',
    'delete.submit',
    'export.title',
    'analysis.unavailable',
    'errors.loadDrafts',
    'errors.createDocument',
    'errors.saveBeforeDelete',
    'errors.deleteDocument',
    'errors.openAfterDelete',
    'errors.exportDocument',
    'errors.copyDocument',
  ];
  const staleTerms = {
    en: /\b(?:ideas?|drafts?)\b/i,
    de: /\b(?:Ideen?|Entwurf|Entwürfe|Entwürfen)\b/i,
    fr: /(?:idées?|brouillons?)/i,
    es: /\b(?:ideas?|borradores?)\b/i,
  };

  for (const [locale, catalog] of Object.entries(catalogs)) {
    for (const key of documentSurfaceKeys) {
      assert.doesNotMatch(catalog[key], staleTerms[locale], `${locale}.${key}`);
    }
  }

});

test('localizes every routine inference explanation', () => {
  const statusKeys = Object.keys(en).filter((key) =>
    key.startsWith('settings.openaiState.') || key.startsWith('settings.analysisRequirement.'));

  for (const locale of ['de', 'fr', 'es']) {
    for (const key of statusKeys) {
      assert.notEqual(catalogs[locale][key], en[key], `${locale}.${key}`);
    }
  }
});

test('resolves account state from structured values', () => {
  const provider = {
    label: 'OpenAI',
    readiness: 'ready',
    accountEmail: 'writer@example.com',
    model: 'gpt-test',
    error: null,
    lastCheckedAt: '',
  };
  const openAiCopy = openAiAccountCopy(provider);
  assert.equal(openAiCopy.key, 'settings.openaiState.readyWithEmail');
  assert.equal(openAiAccountCopy({ ...provider, accountEmail: null }).key, 'settings.openaiState.ready');

  for (const locale of Object.keys(catalogs)) {
    const accountMessage = translatedStatus(locale, openAiCopy);
    assert.match(accountMessage, /writer@example\.com/);
    assert.doesNotMatch(accountMessage, /gpt-test/);
  }
});
