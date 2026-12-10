import { invoke } from '@tauri-apps/api/core';
import { extractArticle, type CapturedArticle } from './article';

// This entry point has no React/editor/app state and a restrictive document CSP.
Object.defineProperty(window, '__ousiaProcessArticle', { value: (input: CapturedArticle) => {
  try {
    const article = extractArticle(input);
    void invoke('article_process_result', { ticket: input.ticket, article, error: null });
  } catch (error) {
    const message = error instanceof Error ? error.message : '';
    void invoke('article_process_result', { ticket: input.ticket, article: null,
      error: ['import.noArticle', 'import.resourceLimit'].includes(message) ? message : 'import.failed' });
  }
} });
void invoke('article_processor_ready');
