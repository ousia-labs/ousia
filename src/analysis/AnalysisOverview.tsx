import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { TypingText } from '../components/ai/typing-text';
import { useAnalysisStore } from '../stores/analysisStore';
import { useDocumentStore } from '../stores/documentStore';
import type { AnalysisSnapshot } from '../types';
import { AnalysisSourceNotice } from './AnalysisSourceNotice';
import { analysisSourceChanged } from './analysisSource';

export function AnalysisOverview({ snapshot }: { snapshot: AnalysisSnapshot }) {
  const [animate] = useState(() => !snapshot.overviewRevealed);
  const { t } = useTranslation();
  const markRevealed = useAnalysisStore((state) => state.markOverviewRevealed);
  // Subscribe to edits as well as saves: the live source includes pending text.
  const documents = useDocumentStore();
  const current = documents.editorBridge?.documentId === snapshot.documentId
    ? documents.editorBridge.readSource() : null;
  const changed = current ? analysisSourceChanged(
    { title: snapshot.sourceTitle, content: snapshot.sourceText }, current,
  ) : !snapshot.isCurrent;

  return (
    <>
      <AnalysisSourceNotice changed={changed} text={t('analysis.sourceChanged')} />
      <TypingText
        text={snapshot.overview ?? ''}
        animate={animate}
        paragraphReferences={snapshot.overviewReferences}
        onStart={() => { void markRevealed(snapshot.documentId, snapshot.id); }}
        onParagraphReference={(reference) => { documents.revealParagraphReference(snapshot.documentId, reference); }}
      />
    </>
  );
}
