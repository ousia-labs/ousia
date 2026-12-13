import { useEffect, useRef, useCallback, useState, useMemo, type CSSProperties, type ReactNode } from 'react';
import { useEditor, EditorContent } from '@tiptap/react';
import type { Editor as TiptapEditor } from '@tiptap/core';
import StarterKit from '@tiptap/starter-kit';
import Placeholder from '@tiptap/extension-placeholder';
import { DOMParser as ProseMirrorDOMParser } from '@tiptap/pm/model';
import TextareaAutosize from 'react-textarea-autosize';
import { useTranslation } from 'react-i18next';
import i18n from '../i18n';
import { useDocumentStore } from '../stores/documentStore';
import { documentService } from '../services/documentService';
import { ScrollArea } from '../components/ui/scroll-area';
import { Button } from '../components/ui/button';
import { editorHtmlToMarkdown, markdownToEditorHtml, normalizeMarkdownBlocks } from './markdown';
import { FeedbackMarkerRail } from './FeedbackMarkerRail';
import { FeedbackSpacingExtension } from './feedbackSpacing';
import {
  FeedbackAnchorsExtension,
  setFeedbackAnchors,
  type FeedbackAnchorState,
} from './feedbackAnchors';
import { referencedParagraphIndices } from './paragraphReferences';
import { ParagraphHighlightExtension, revealParagraphs } from './paragraphHighlight';
import { useAnalysisStore } from '../stores/analysisStore';
import { DraftSaveQueue } from './saveQueue';
import type { AnalysisSnapshot, ParagraphReference } from '../types';
import type { DocumentRevision, GuidedProposal } from '../types/guided';
import { useGuidedStore } from '../stores/guidedStore';
import {
  RevisionPreviewExtension,
  setRevisionPreview,
  type RevisionDisplay,
} from './revisionPreview';
import { RevisionTitlePreview } from './RevisionTitlePreview';
import { paragraphTransitionPositions } from './revisionMoves';
import { reviewBatch } from './revisionReview';
import { allowedEditorUri, handleDocumentLink, type DocumentAction } from './documentLinks';
import { SelectionToolbar } from './SelectionToolbar';
import { DocumentOutline, isOutlineOnlyUpdate, useDocumentOutline } from './DocumentOutline';
import { useWorkspaceStore } from '../stores/workspaceStore';
import './listStyles.css';

type PersistableEditor = {
  getHTML: () => string;
  getText: () => string;
};

function parsedDocument(editor: TiptapEditor, text: string) {
  return ProseMirrorDOMParser.fromSchema(editor.schema).parse(
    new DOMParser().parseFromString(markdownToEditorHtml(text), 'text/html').body,
  );
}

function renderedParagraphText(editor: TiptapEditor, markdown: string): string {
  const document = parsedDocument(editor, markdown);
  const paragraphs: string[] = [];
  document.forEach((node) => {
    paragraphs.push(node.textBetween(0, node.content.size, '\n', '\n'));
  });
  return paragraphs.join('\n');
}

function feedbackAnchorConfig(
  editor: TiptapEditor,
  documentId: string,
  snapshot: AnalysisSnapshot | null | undefined,
  proposals: GuidedProposal[],
): Omit<FeedbackAnchorState, 'ranges'> | null {
  if (!snapshot || snapshot.documentId !== documentId) return null;
  const kept = proposals.filter((proposal) => (
    proposal.snapshotId === snapshot.id && proposal.status === 'kept'
  ));
  return {
    key: `${documentId}:${snapshot.id}:${kept.map((proposal) => proposal.id).join(',')}`,
    documentId,
    snapshotId: snapshot.id,
    source: parsedDocument(editor, snapshot.sourceText),
    anchors: snapshot.feedbackItems.flatMap((item) => {
      if (item.layer === 'cause' || !item.anchor) return [];
      const quote = parsedDocument(editor, item.anchor.quote);
      return [{
        id: item.id,
        paragraphIndex: item.anchor.paragraphIndex,
        quote: quote.textBetween(0, quote.content.size, '\n', '\n'),
      }];
    }),
    transitions: kept.map((proposal) => ({
      before: parsedDocument(editor, proposal.before.content),
      after: parsedDocument(editor, proposal.after.content),
      paragraphs: paragraphTransitionPositions(proposal),
    })),
  };
}

function DraftTitle({
  title,
  editing,
  value,
  onStartEdit,
  onChange,
  onSubmit,
  onCancel,
  disabled,
}: {
  title: string;
  editing: boolean;
  value: string;
  onStartEdit: () => void;
  onChange: (value: string) => void;
  onSubmit: () => void;
  onCancel: () => void;
  disabled: boolean;
}) {
  const { t } = useTranslation();
  const displayTitle = title.trim();
  const empty = !displayTitle;

  return (
    <div className="flex justify-center">
      {editing ? (
        <TextareaAutosize
          disabled={disabled}
          maxLength={80}
          autoFocus
          value={value}
          minRows={1}
          cacheMeasurements
          placeholder={t('editor.titlePlaceholder')}
          onChange={(event) => onChange(event.target.value.replace(/[\r\n]+/g, ' '))}
          onBlur={onSubmit}
          onKeyDown={(event) => {
            if (event.nativeEvent.isComposing) return;
            if (event.key === 'Enter') {
              event.preventDefault();
              onSubmit();
            } else if (event.key === 'Escape') {
              event.preventDefault();
              onCancel();
            }
          }}
          className="block w-full max-w-[36rem] resize-none overflow-hidden border-0 bg-transparent px-4 py-1 text-center text-[1.875rem] font-semibold leading-[1.18] tracking-normal outline-none placeholder:text-neutral-400"
          style={{ color: 'var(--color-text-primary)' }}
        />
      ) : (
        <button
          disabled={disabled}
          type="button"
          onClick={onStartEdit}
          aria-label={empty
            ? t('editor.nameDocument')
            : t('editor.editTitle', { title: displayTitle })}
          className="max-w-[36rem] px-4 py-1 text-center text-[1.875rem] font-semibold leading-[1.18] tracking-normal transition-colors"
          style={{ color: empty ? 'var(--color-text-muted)' : 'var(--color-text-primary)' }}
        >
          <span className="draft-title-text block">{empty ? t('editor.titlePlaceholder') : displayTitle}</span>
        </button>
      )}
    </div>
  );
}

function BranchSubtitle({
  label,
  editing,
  value,
  disabled,
  error,
  onStartEdit,
  onChange,
  onSubmit,
  onCancel,
}: {
  label: string;
  editing: boolean;
  value: string;
  disabled: boolean;
  error: string | null;
  onStartEdit: () => void;
  onChange: (value: string) => void;
  onSubmit: () => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation();

  return (
    <div className="flex min-h-6 flex-col items-center justify-start px-4">
      {editing ? (
        <input
          autoFocus
          disabled={disabled}
          maxLength={80}
          value={value}
          aria-label={t('branch.editLabel', { label })}
          aria-invalid={Boolean(error)}
          onChange={(event) => onChange(event.target.value)}
          onBlur={onSubmit}
          onKeyDown={(event) => {
            if (event.nativeEvent.isComposing) return;
            if (event.key === 'Enter') {
              event.preventDefault();
              event.currentTarget.blur();
            } else if (event.key === 'Escape') {
              event.preventDefault();
              onCancel();
            }
          }}
          className="h-6 w-full max-w-[28rem] border-0 bg-transparent px-1 text-center text-sm leading-5 outline-none"
          style={{ color: 'var(--color-text-secondary)' }}
        />
      ) : (
        <button
          type="button"
          disabled={disabled}
          onClick={onStartEdit}
          aria-label={t('branch.editLabel', { label })}
          className="min-h-6 max-w-[28rem] truncate px-2 text-center text-sm leading-5 transition-colors hover:text-neutral-800 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-neutral-300"
          style={{ color: 'var(--color-text-muted)' }}
        >
          {label}
        </button>
      )}
      {error ? (
        <p aria-live="polite" className="mt-1 text-xs leading-4" style={{ color: '#b42318' }}>
          {error}
        </p>
      ) : null}
    </div>
  );
}

export function Editor({
  showFeedbackMarkers = true,
  onDocumentAction,
  onNewDocument,
  onImportArticle,
  header,
}: {
  showFeedbackMarkers?: boolean;
  onDocumentAction?: (action: DocumentAction) => void;
  onNewDocument?: () => void;
  onImportArticle?: () => void;
  header?: ReactNode;
}) {
  const { t } = useTranslation();
  const {
    currentDocumentId,
    currentTitle,
    setCurrentTitle,
    draftVersion,
    savedDraftVersion,
    documentList,
    unsavedDocumentId,
    registerPendingSave,
    markDraftSaved,
    upsertDocument,
    updateBranchLabel,
    mutatingDocumentId,
    registerEditorBridge,
  } = useDocumentStore();
  const snapshot = useAnalysisStore((state) => currentDocumentId
    ? state.byDocumentId[currentDocumentId]?.snapshot : null);
  const analysisRefreshing = useAnalysisStore((state) => currentDocumentId
    ? state.byDocumentId[currentDocumentId]?.refreshing ?? false : false);
  const loadSnapshot = useAnalysisStore((state) => state.loadSnapshot);
  const guidedEntry = useGuidedStore((state) => currentDocumentId
    ? state.byDocumentId[currentDocumentId] : undefined);
  const loadGuided = useGuidedStore((state) => state.load);
  const saveTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const queueRef = useRef<{ id: string; queue: DraftSaveQueue } | null>(null);
  const savedBodyRef = useRef('');
  const savedTitleRef = useRef('');
  const savedSourceTitleRef = useRef('');
  const bodyDirtyRef = useRef(false);
  const editVersionRef = useRef(0);
  const loadVersionRef = useRef(0);
  const titleDraftRef = useRef('');
  const titleEditingRef = useRef(false);
  const isLoadingRef = useRef(false);
  const [isReady, setIsReady] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [isTitleEditing, setIsTitleEditing] = useState(false);
  const [titleDraft, setTitleDraft] = useState('');
  const [isBranchLabelEditing, setIsBranchLabelEditing] = useState(false);
  const [branchLabelDraft, setBranchLabelDraft] = useState('');
  const [branchLabelSaving, setBranchLabelSaving] = useState(false);
  const [branchLabelError, setBranchLabelError] = useState<string | null>(null);
  const branchLabelCancelledRef = useRef(false);
  const [bodyCanvasElement, setBodyCanvasElement] = useState<HTMLDivElement | null>(null);
  const [revisionDisplays, setRevisionDisplays] = useState<Record<string, RevisionDisplay>>({});
  const setRevisionDisplay = useCallback((id: string, display: RevisionDisplay) => {
    setRevisionDisplays((current) => ({ ...current, [id]: display }));
  }, []);
  const scrolledProposalRef = useRef<string | null>(null);
  const reviewProposals = useMemo(() => reviewBatch(guidedEntry?.state, guidedEntry?.reviewId),
    [guidedEntry?.state, guidedEntry?.reviewId]);
  const reviewMessageId = reviewProposals[0]?.messageId;
  const titleProposal = reviewProposals.find((proposal) => proposal.edits.some((edit) => edit.paragraphId === 'title'));
  const titleProposalEdit = titleProposal?.edits.find((edit) => edit.paragraphId === 'title');
  const anchorProposalKey = (guidedEntry?.state?.conversation?.proposals ?? [])
    .filter((proposal) => proposal.status === 'kept' && proposal.snapshotId === snapshot?.id)
    .map((proposal) => proposal.id)
    .join(',');
  const canKeepProposal = useCallback((proposal: GuidedProposal) => Boolean(
    proposal.status === 'pending'
    && currentDocumentId
    && unsavedDocumentId !== currentDocumentId
    && guidedEntry?.state?.document.revision === proposal.before.revision
    && mutatingDocumentId !== currentDocumentId
    && !analysisRefreshing
  ), [currentDocumentId, unsavedDocumentId, guidedEntry?.state?.document.revision,
    mutatingDocumentId, analysisRefreshing]);
  const activeIdea = currentDocumentId
    ? documentList.find((idea) => idea.branches.some((branch) => branch.id === currentDocumentId))
    : undefined;
  const activeBranch = activeIdea?.branches.find((branch) => branch.id === currentDocumentId);
  const persistedBranchLabel = activeBranch?.label?.trim() ?? '';
  const branchLabel = persistedBranchLabel
    || t('sidebar.branchNumber', { number: activeBranch?.branchNumber ?? 1 });
  const showBranchSubtitle = Boolean(activeBranch && activeBranch.parentId !== null);

  const persistDraft = useCallback(async (editorInstance: PersistableEditor) => {
    const entry = queueRef.current;
    if (!currentDocumentId || isLoadingRef.current || entry?.id !== currentDocumentId) return;
    const version = editVersionRef.current;
    const markdown = bodyDirtyRef.current
      ? normalizeMarkdownBlocks(editorHtmlToMarkdown(editorInstance.getHTML())) : savedBodyRef.current;
    const title = (titleEditingRef.current ? titleDraftRef.current : useDocumentStore.getState().currentTitle).trim();
    if (!bodyDirtyRef.current && title === savedTitleRef.current) {
      await entry.queue.flush();
      return;
    }
    try {
      await entry.queue.save(markdown, title);
    } catch (error) {
      if (useDocumentStore.getState().currentDocumentId === currentDocumentId) setSaveError(String(error));
      throw error;
    }
    if (queueRef.current !== entry) return;
    savedBodyRef.current = markdown;
    savedTitleRef.current = title;
    savedSourceTitleRef.current = title;
    if (version === editVersionRef.current) {
      bodyDirtyRef.current = false;
      setCurrentTitle(title);
      useDocumentStore.setState({ unsavedDocumentId: null });
    }
    setSaveError(null);
    markDraftSaved(currentDocumentId);
    upsertDocument({ id: currentDocumentId, title });
  }, [currentDocumentId, markDraftSaved, setCurrentTitle, upsertDocument]);

  const outline = useDocumentOutline();
  const outlineCollapsed = useWorkspaceStore((state) => currentDocumentId
    ? state.outlineCollapsedById[currentDocumentId] ?? false : false);
  const editor = useEditor({
    extensions: [
      StarterKit.configure({
        heading: { levels: [2] },
        link: {
          isAllowedUri: (href, { defaultValidate }) => allowedEditorUri(href, defaultValidate),
        },
      }),
      Placeholder.configure({
        placeholder: () => i18n.t('editor.bodyPlaceholder'),
      }),
      outline.extension,
      FeedbackSpacingExtension,
      FeedbackAnchorsExtension,
      ParagraphHighlightExtension,
      RevisionPreviewExtension,
    ],
    editorProps: {
      handleDOMEvents: {
        click: (view, event) => handleDocumentLink(event, view.dom, onDocumentAction),
        auxclick: (view, event) => handleDocumentLink(event, view.dom),
      },
      attributes: {
        class: 'prose prose-neutral max-w-none focus:outline-none',
      },
    },
    onUpdate: ({ editor, transaction }) => {
      // TableOfContents assigns navigation IDs, which are not draft edits.
      if (isLoadingRef.current || isOutlineOnlyUpdate(transaction)) return;
      bodyDirtyRef.current = true;
      editVersionRef.current += 1;
      if (currentDocumentId) useDocumentStore.getState().markUnsaved(currentDocumentId);

      if (saveTimeoutRef.current) {
        clearTimeout(saveTimeoutRef.current);
      }

      saveTimeoutRef.current = setTimeout(() => {
        saveTimeoutRef.current = null;
        void persistDraft(editor).catch((err) => {
          console.error('Failed to save draft:', err);
        });
      }, 3000);
    },
  });
  outline.editorRef.current = editor;

  const flushPendingSave = useCallback(async () => {
    if (currentDocumentId && queueRef.current?.id !== currentDocumentId) throw new Error('guided.saveError');
    if (saveTimeoutRef.current) {
      clearTimeout(saveTimeoutRef.current);
      saveTimeoutRef.current = null;
    }
    if (editor) {
      await persistDraft(editor);
    }
    await queueRef.current?.queue.flush();
  }, [currentDocumentId, editor, persistDraft]);

  const applyDocument = useCallback((document: DocumentRevision) => {
    if (!editor || !currentDocumentId) return;
    if (saveTimeoutRef.current) clearTimeout(saveTimeoutRef.current);
    saveTimeoutRef.current = null;
    isLoadingRef.current = true;
    queueRef.current = { id: currentDocumentId, queue: new DraftSaveQueue(document,
      (content, title, expected) => documentService.saveDraft(currentDocumentId, content, title, expected)) };
    savedBodyRef.current = document.content;
    const displayTitle = document.title === 'Untitled' ? '' : document.title;
    savedTitleRef.current = displayTitle;
    savedSourceTitleRef.current = document.title;
    bodyDirtyRef.current = false;
    editVersionRef.current += 1;
    editor.chain().setContent(markdownToEditorHtml(normalizeMarkdownBlocks(document.content)))
      .setMeta('addToHistory', false).run();
    const currentSnapshot = useAnalysisStore.getState().byDocumentId[currentDocumentId]?.snapshot;
    const proposals = useGuidedStore.getState().byDocumentId[currentDocumentId]
      ?.state?.conversation?.proposals ?? [];
    setFeedbackAnchors(
      editor,
      feedbackAnchorConfig(editor, currentDocumentId, currentSnapshot, proposals),
    );
    setCurrentTitle(displayTitle);
    setTitleDraft(displayTitle);
    titleDraftRef.current = displayTitle;
    titleEditingRef.current = false;
    setIsTitleEditing(false);
    setSaveError(null);
    isLoadingRef.current = false;
    setIsReady(true);
  }, [currentDocumentId, editor, setCurrentTitle]);

  const revealParagraphReference = useCallback((reference: ParagraphReference) => {
    if (!editor) return false;
    const paragraphs: string[] = [];
    editor.state.doc.forEach((node) => {
      paragraphs.push(node.textBetween(0, node.content.size, '\n', '\n'));
    });
    const indices = referencedParagraphIndices(
      paragraphs,
      reference,
      (text) => renderedParagraphText(editor, text),
    );
    return indices ? revealParagraphs(editor, indices) : false;
  }, [editor]);

  const loadContent = useCallback(async () => {
    if (!editor) return;

    setIsReady(false);
    const version = ++loadVersionRef.current;
    queueRef.current = null;
    isLoadingRef.current = true;
    editor.chain().clearContent().setMeta('addToHistory', false).run();
    if (saveTimeoutRef.current) clearTimeout(saveTimeoutRef.current);
    saveTimeoutRef.current = null;
    titleEditingRef.current = false;
    setFeedbackAnchors(editor, null);
    setRevisionPreview(editor, null);
    setIsTitleEditing(false);
    setTitleDraft('');

    if (!currentDocumentId) {
      if (saveTimeoutRef.current) {
        clearTimeout(saveTimeoutRef.current);
        saveTimeoutRef.current = null;
      }
      isLoadingRef.current = false;
      editor.chain().clearContent().setMeta('addToHistory', false).run();
      setCurrentTitle('');
      setIsReady(true);
      return;
    }

    isLoadingRef.current = true;
    editor.setEditable(false);
    try {
      const document = await documentService.loadRevision(currentDocumentId);
      if (version !== loadVersionRef.current || useDocumentStore.getState().currentDocumentId !== currentDocumentId) return;
      applyDocument(document);
      editor.setEditable(useDocumentStore.getState().mutatingDocumentId !== currentDocumentId);
    } catch (error) {
      if (version !== loadVersionRef.current) return;
      setSaveError(String(error));
      setIsReady(true);
    }
  }, [applyDocument, editor, currentDocumentId, setCurrentTitle]);

  useEffect(() => {
    setTitleDraft(currentTitle);
    titleDraftRef.current = currentTitle;
  }, [currentDocumentId, currentTitle]);

  useEffect(() => {
    void loadContent();
    return () => { loadVersionRef.current += 1; };
  }, [loadContent, draftVersion]);

  useEffect(() => {
    if (currentDocumentId) void loadSnapshot(currentDocumentId);
  }, [currentDocumentId, loadSnapshot, savedDraftVersion]);

  useEffect(() => {
    setIsBranchLabelEditing(false);
    setBranchLabelDraft(persistedBranchLabel);
    setBranchLabelError(null);
    branchLabelCancelledRef.current = false;
  }, [currentDocumentId]);

  useEffect(() => {
    if (currentDocumentId && isReady) void loadGuided(currentDocumentId);
  }, [currentDocumentId, isReady, loadGuided, savedDraftVersion, snapshot?.id]);

  useEffect(() => {
    setRevisionDisplays({});
  }, [currentDocumentId, reviewMessageId]);

  useEffect(() => {
    if (!editor || !isReady || !currentDocumentId || !reviewProposals.length) {
      if (editor) setRevisionPreview(editor, null);
      if (!reviewProposals.length) scrolledProposalRef.current = null;
      return;
    }
    const previews = reviewProposals.map((proposal) => {
      const display = revisionDisplays[proposal.id] ?? 'proposed';
      const canKeep = canKeepProposal(proposal);
      const firstBodyEdit = proposal.edits.find((edit) => edit.paragraphId !== 'title');
      return {
        key: `${proposal.id}:${proposal.before.revision}:${proposal.status}:${canKeep}:${analysisRefreshing}:${display}:${i18n.resolvedLanguage}`,
        documentId: currentDocumentId, proposal, canKeep,
        readOnly: analysisRefreshing,
        firstBodyOperationId: proposal.moves[0] ? `move:${proposal.moves[0].paragraphId}`
          : firstBodyEdit ? `edit:${firstBodyEdit.paragraphId}` : null,
        display,
        onDisplayChange: (next: RevisionDisplay) => setRevisionDisplay(proposal.id, next),
      };
    });
    setRevisionPreview(editor, { key: previews.map((preview) => preview.key).join('|'), previews });
    if (scrolledProposalRef.current !== reviewMessageId) {
      scrolledProposalRef.current = reviewMessageId ?? null;
      requestAnimationFrame(() => {
        const target = document.querySelector<HTMLElement>(`[data-revision-proposal="${reviewProposals[0].id}"]`);
        target?.scrollIntoView({ behavior: 'smooth', block: 'center' });
      });
    }
  }, [
    canKeepProposal,
    analysisRefreshing,
    currentDocumentId,
    editor,
    isReady,
    reviewProposals,
    reviewMessageId,
    revisionDisplays,
    setRevisionDisplay,
  ]);

  useEffect(() => {
    if (!editor || !isReady || isLoadingRef.current) return;
    if (!currentDocumentId) {
      setFeedbackAnchors(editor, null);
      return;
    }
    setFeedbackAnchors(
      editor,
      feedbackAnchorConfig(
        editor,
        currentDocumentId,
        snapshot,
        guidedEntry?.state?.conversation?.proposals ?? [],
      ),
    );
  }, [anchorProposalKey, currentDocumentId, editor, guidedEntry, isReady, snapshot]);

  useEffect(() => {
    if (editor && !editor.isDestroyed) {
      editor.view.dispatch(editor.state.tr);
    }
  }, [editor, i18n.resolvedLanguage]);

  useEffect(() => {
    registerPendingSave(currentDocumentId ? flushPendingSave : null);
    return () => {
      registerPendingSave(null);
    };
  }, [currentDocumentId, flushPendingSave, registerPendingSave]);

  useEffect(() => {
    registerEditorBridge(currentDocumentId && editor ? {
      documentId: currentDocumentId,
      apply: applyDocument,
      lock: (locked) => editor.setEditable(!locked && !isLoadingRef.current),
      readSource: () => {
        if (isLoadingRef.current || editor.isDestroyed) return null;
        const title = (titleEditingRef.current ? titleDraftRef.current : useDocumentStore.getState().currentTitle).trim();
        return {
          title: title === savedTitleRef.current ? savedSourceTitleRef.current : title,
          content: bodyDirtyRef.current ? normalizeMarkdownBlocks(editorHtmlToMarkdown(editor.getHTML())) : savedBodyRef.current,
        };
      },
      revealParagraphReference,
    } : null);
    return () => registerEditorBridge(null);
  }, [applyDocument, currentDocumentId, editor, registerEditorBridge, revealParagraphReference]);

  useEffect(() => () => {
    if (saveTimeoutRef.current) {
      clearTimeout(saveTimeoutRef.current);
    }
  }, []);

  if (!editor) return null;

  if (!currentDocumentId) {
    return (
      <div className="flex flex-1 items-center justify-center px-8">
        <div className="max-w-md text-center">
          <h2 className="text-2xl font-semibold" style={{ color: 'var(--color-text-primary)' }}>
            {t('editor.emptyTitle')}
          </h2>
          <div className="mt-6 flex flex-wrap justify-center gap-3">
            {onNewDocument && <Button onClick={onNewDocument} className="h-9 px-4">
              {t('create.write')}
            </Button>}
            {onImportArticle && <Button onClick={onImportArticle} variant="outline" className="h-9 px-4">
              {t('import.action')}
            </Button>}
          </div>
        </div>
      </div>
    );
  }

  const commitTitle = async () => {
    if (!currentDocumentId) {
      setIsTitleEditing(false);
      return;
    }

    const nextTitle = titleDraftRef.current.trim();
    setIsTitleEditing(false);
    titleEditingRef.current = false;
    setTitleDraft(nextTitle);
    setCurrentTitle(nextTitle);
    upsertDocument({ id: currentDocumentId, title: nextTitle });
    await flushPendingSave().catch(() => {});
  };

  const cancelTitleEdit = () => {
    setIsTitleEditing(false);
    titleEditingRef.current = false;
    titleDraftRef.current = currentTitle;
    setTitleDraft(currentTitle);
    useDocumentStore.setState({ unsavedDocumentId: bodyDirtyRef.current ? currentDocumentId : null });
  };

  const commitBranchLabel = async () => {
    if (!currentDocumentId || !activeBranch || branchLabelSaving) return;
    if (branchLabelCancelledRef.current) {
      branchLabelCancelledRef.current = false;
      return;
    }
    const nextLabel = branchLabelDraft.trim();
    if (!nextLabel) {
      setBranchLabelError(t('branch.required'));
      return;
    }
    if ([...nextLabel].length > 80) {
      setBranchLabelError(t('branch.tooLong', { count: 80 }));
      return;
    }
    if (nextLabel === persistedBranchLabel) {
      setIsBranchLabelEditing(false);
      setBranchLabelError(null);
      return;
    }

    const documentId = currentDocumentId;
    const previousLabel = activeBranch.label;
    setBranchLabelSaving(true);
    setBranchLabelError(null);
    setBranchLabelDraft(nextLabel);
    setIsBranchLabelEditing(false);
    updateBranchLabel(documentId, nextLabel);
    try {
      const savedLabel = await documentService.renameBranch(documentId, nextLabel);
      updateBranchLabel(documentId, savedLabel);
      if (useDocumentStore.getState().currentDocumentId === documentId) {
        setBranchLabelDraft(savedLabel);
      }
    } catch (error) {
      updateBranchLabel(documentId, previousLabel);
      if (useDocumentStore.getState().currentDocumentId === documentId) {
        const message = error instanceof Error ? error.message : String(error);
        setBranchLabelDraft(previousLabel?.trim() ?? '');
        setBranchLabelError(t('errors.renameBranch', { message }));
      }
    } finally {
      setBranchLabelSaving(false);
    }
  };

  const cancelBranchLabelEdit = () => {
    branchLabelCancelledRef.current = true;
    setBranchLabelDraft(persistedBranchLabel);
    setBranchLabelError(null);
    setIsBranchLabelEditing(false);
  };

  return (
    <div
      id="editor-scroll-container"
      data-outline-collapsed={outlineCollapsed}
      style={{ '--outline-width-scale': outline.widthScale } as CSSProperties}
      className={`draft-editor-surface flex h-full min-h-0 min-w-0 flex-1 overflow-hidden transition-[opacity,transform] ease-out ${
        isReady ? 'translate-y-0 opacity-100 duration-200' : 'translate-y-1 opacity-0 duration-150'
      }`}
    >
      {isReady ? <DocumentOutline editor={editor} anchors={outline.anchors}
        widthScale={outline.widthScale} onWidthScaleChange={outline.setWidthScale}
        collapsed={outlineCollapsed}
        onToggle={() => useWorkspaceStore.getState().setOutlineCollapsed(currentDocumentId, !outlineCollapsed)}
        showLabel={t('editor.showOutline')} hideLabel={t('editor.hideOutline')}
        label={t('editor.outline')} /> : null}
      <div className="draft-editor-main flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
        <div className="draft-editor-header shrink-0" style={{ minHeight: 'var(--panel-scroll-top-inset)' }}>
          {header}
        </div>
        <div className="shrink-0">
          <div
            className="draft-title-frame relative mx-auto w-full max-w-[62rem] pl-6 pb-8 pr-14 pt-7 xl:pr-16"
          >
            <div className="draft-title-content px-20 sm:px-24">
              {titleProposal && titleProposalEdit ? (
                <RevisionTitlePreview
                  documentId={currentDocumentId}
                  proposalId={titleProposal.id}
                  edit={titleProposalEdit}
                  canKeep={canKeepProposal(titleProposal)}
                  readOnly={analysisRefreshing}
                  display={revisionDisplays[titleProposal.id] ?? 'proposed'}
                  onDisplayChange={(display) => setRevisionDisplay(titleProposal.id, display)}
                />
              ) : (
                <DraftTitle
                  disabled={mutatingDocumentId === currentDocumentId || isLoadingRef.current}
                  title={currentTitle}
                  editing={isTitleEditing}
                  value={titleDraft}
                  onStartEdit={() => {
                    setTitleDraft(currentTitle);
                    titleDraftRef.current = currentTitle;
                    titleEditingRef.current = true;
                    setIsTitleEditing(true);
                  }}
                  onChange={(value) => {
                    if (useDocumentStore.getState().mutatingDocumentId === currentDocumentId) return;
                    setTitleDraft(value);
                    titleDraftRef.current = value;
                    editVersionRef.current += 1;
                    useDocumentStore.getState().markUnsaved(currentDocumentId);
                  }}
                  onSubmit={() => {
                    void commitTitle();
                  }}
                  onCancel={cancelTitleEdit}
                />
              )}
              {showBranchSubtitle ? (
                <BranchSubtitle
                  label={branchLabel}
                  editing={isBranchLabelEditing}
                  value={branchLabelDraft}
                  disabled={branchLabelSaving || mutatingDocumentId === currentDocumentId || isLoadingRef.current}
                  error={branchLabelError}
                  onStartEdit={() => {
                    branchLabelCancelledRef.current = false;
                    setBranchLabelDraft(persistedBranchLabel || branchLabel);
                    setBranchLabelError(null);
                    setIsBranchLabelEditing(true);
                  }}
                  onChange={(value) => {
                    setBranchLabelDraft(value);
                    setBranchLabelError(null);
                  }}
                  onSubmit={() => { void commitBranchLabel(); }}
                  onCancel={cancelBranchLabelEdit}
                />
              ) : null}
              {isReady && showFeedbackMarkers ? (
                <FeedbackMarkerRail
                  scope="document"
                  documentId={currentDocumentId}
                  editor={editor}
                />
              ) : null}
            </div>
          </div>
        </div>

        {saveError ? <div role="alert" className="shrink-0 px-8 py-2 text-sm text-red-700">
          <p>{t('guided.saveError')}</p>
          <button type="button" className="mt-1 underline" onClick={() => {
            void (queueRef.current ? flushPendingSave() : loadContent()).catch(() => {});
          }}>{t('common.retry')}</button>
        </div> : null}
        <div className="draft-editor-fade relative min-h-0 flex-1 overflow-hidden">
          <ScrollArea className="draft-editor-scroll-area h-full min-h-0">
            <div
              ref={setBodyCanvasElement}
              className="draft-body-frame relative mx-auto flex w-full max-w-[62rem] flex-1 flex-col pl-6 pr-14 pb-8 pt-1 xl:pr-16"
            >
              <EditorContent editor={editor} className="draft-editor-content flex w-full flex-1 flex-col" />
              {isReady && mutatingDocumentId !== currentDocumentId ? (
                <SelectionToolbar editor={editor} labels={{ bold: t('editor.bold'), italic: t('editor.italic'),
                  underline: t('editor.underline'), subtitle: t('editor.subtitle'),
                  bulletList: t('editor.bulletList'), orderedList: t('editor.orderedList') }} toolbarLabel={t('editor.formatting')} />
              ) : null}
              {isReady && showFeedbackMarkers ? (
                <FeedbackMarkerRail
                  scope="body"
                  documentId={currentDocumentId}
                  editor={editor}
                  canvasElement={bodyCanvasElement}
                />
              ) : null}
            </div>
          </ScrollArea>
        </div>
      </div>
    </div>
  );
}
