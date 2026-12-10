import type { AppLanguage, InferenceProvenance } from './settings';
import type { ParagraphReference } from './document';

export type CauseLens = 'why' | 'what' | 'needs' | 'how';

export interface RecommendedLens {
  lens: CauseLens;
  reason: string;
}

export type AssumptionVerificationMode = 'web_checkable' | 'build_test' | 'reasoning_only';

export type FeedbackScope = 'document' | 'section' | 'text';
export type AnalysisLayer = 'document' | 'argument' | 'cause' | 'expression';
export type DocumentFeedbackKind = 'coherence' | 'cohesion';
export type ExpressionFeedbackKind =
  | 'buried_point'
  | 'overloaded_paragraph'
  | 'overloaded_sentence'
  | 'abstract_language'
  | 'repetition'
  | 'unclear_reference'
  | 'weak_ordering';
export type AnalysisPerspective = DocumentFeedbackKind | CauseLens;
export type DocumentViewKind = DocumentFeedbackKind;
export type ArgumentFeedbackKind =
  | 'missing_premise'
  | 'unsupported_claim'
  | 'scope_leap'
  | 'contradiction'
  | 'circular_support'
  | 'unanswered_objection'
  | 'meaning_shift'
  | 'irrelevant_support'
  | 'restricted_alternatives';
export type FeedbackStatus = 'active' | 'outdated' | 'resolved' | 'dismissed';
export type FeedbackRisk = 'low' | 'medium' | 'high';
export type PropositionOrigin = 'stated' | 'synthesized' | 'missing';
export type AtomRole = 'claim' | 'premise' | 'assumption' | 'question';
export type SchemeKind = 'support' | 'attack' | 'depends_on';
export interface SourceSpan {
  start: number;
  end: number;
}

export interface ArgumentAtom {
  type: 'atom';
  id: string;
  role: AtomRole;
  origin: PropositionOrigin;
  text: string;
  sourceSpans: SourceSpan[];
}

export interface ArgumentScheme {
  type: 'scheme';
  id: string;
  kind: SchemeKind;
  label: string | null;
}

export type ArgumentNode = ArgumentAtom | ArgumentScheme;

export interface ArgumentEdge {
  id: string;
  from: string;
  to: string;
}

export interface ArgumentGraph {
  nodes: ArgumentNode[];
  edges: ArgumentEdge[];
  majorClaimId: string | null;
}

export interface ArgumentMissingPremise {
  propositionId: string;
  whyNeeded: string;
  risk: FeedbackRisk;
  verificationMode: AssumptionVerificationMode;
}

export interface ArgumentInference {
  schemeId: string;
  premiseIds: string[];
  conclusionId: string;
  missingPremises: ArgumentMissingPremise[];
}

export interface ArgumentFinding {
  kind: ArgumentFeedbackKind;
  opening: string;
  risk: FeedbackRisk;
  anchorPropositionId: string;
  propositionIds: string[];
  schemeIds: string[];
  verificationMode?: AssumptionVerificationMode;
}

export interface ArgumentDocumentView {
  kind: DocumentViewKind;
  causeSources: CauseLens[];
}

export interface ArgumentCauseView {
  cause: CauseLens;
  propositionIds: string[];
  schemeIds: string[];
  relatedMissingPropositionIds: string[];
}

export interface DocumentArgumentAnalysis {
  graph: ArgumentGraph;
  inferences: ArgumentInference[];
  documentViews: ArgumentDocumentView[];
  argumentFindings: ArgumentFinding[];
  causeViews: ArgumentCauseView[];
}

export interface FeedbackAnchor {
  start: number;
  end: number;
  quote: string;
  prefix: string;
  suffix: string;
  paragraphIndex: number;
}

export interface FeedbackDependencies {
  anchorNodeId?: string;
  causeLenses: CauseLens[];
  propositionIds: string[];
  schemeIds: string[];
}

export interface FeedbackItem {
  id: string;
  snapshotId: string;
  scope: FeedbackScope;
  layer: AnalysisLayer;
  documentKind?: DocumentFeedbackKind;
  argumentKind?: ArgumentFeedbackKind;
  expressionKind?: ExpressionFeedbackKind;
  cause?: CauseLens;
  finding: string;
  explanation: string;
  question?: string;
  risk?: FeedbackRisk;
  verificationMode?: AssumptionVerificationMode;
  rank: number;
  status: FeedbackStatus;
  anchor?: FeedbackAnchor;
  dependencies: FeedbackDependencies;
  createdAt: string;
  updatedAt: string;
}

export interface DocumentAnalysis {
  summary: string;
  coherence: string;
  cohesion: string;
  tensions: string[];
  recommendedCause?: RecommendedLens;
}

export interface AnalysisSnapshot {
  id: string;
  documentId: string;
  draftHash: string;
  sourceText: string;
  sourceTitle: string;
  assessmentRunId: string;
  analysisVersion: number;
  provenance: InferenceProvenance;
  language: AppLanguage;
  documentAnalysis: DocumentAnalysis;
  argumentAnalysis?: DocumentArgumentAnalysis;
  overview?: string;
  overviewReferences?: ParagraphReference[];
  overviewRevealed?: boolean;
  feedbackItems: FeedbackItem[];
  createdAt: string;
  isCurrent: boolean;
}

export type AnalysisProgressStage =
  | 'assessing_perspectives'
  | 'mapping_argument'
  | 'checking_findings'
  | 'reviewing_expression'
  | 'comparing_analyses'
  | 'creating_overview';

export type AnalysisProgressState = 'running' | 'completed' | 'failed';

export interface AnalysisProgress {
  runId: string;
  documentId: string;
  stage: AnalysisProgressStage;
  stageIndex: number;
  stageCount: number;
  state: AnalysisProgressState;
  headline: string;
  detail?: string;
}

export type AnalysisConversationContext =
  | { kind: 'perspective'; perspective: AnalysisPerspective }
  | { kind: 'feedback'; feedbackId: string };

export interface AnalysisConversationMessage {
  id: string;
  role: 'user' | 'assistant';
  origin: 'analysis_feedback' | 'analysis_update' | 'analysis_unchanged' | 'conversation_turn';
  text: string;
  references: ParagraphReference[];
  sourceExcerpt?: string;
  timestamp: string;
  snapshotId: string;
  draftHash?: string;
  provenance?: InferenceProvenance;
  language?: AppLanguage;
}

export interface AnalysisConversationState {
  id: string;
  documentId: string;
  snapshotId: string;
  context: AnalysisConversationContext;
  messages: AnalysisConversationMessage[];
  revealedMessageIds: string[];
  createdAt: string;
  updatedAt: string;
}
