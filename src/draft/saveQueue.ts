import type { DocumentRevision } from '../types/guided';

// Every save uses the revision returned by the preceding save, including saves
// already in flight when the composer or revision controls request a flush.
export class DraftSaveQueue {
  private saved: DocumentRevision;
  private tail: Promise<void> = Promise.resolve();
  private persist: (content: string, title: string, expected: string) => Promise<string>;

  constructor(document: DocumentRevision, persist: (content: string, title: string, expected: string) => Promise<string>) {
    this.saved = document;
    this.persist = persist;
  }

  save(content: string, title: string): Promise<void> {
    const task = this.tail.catch(() => {}).then(async () => {
      if (content === this.saved.content && title === this.saved.title) return;
      const revision = await this.persist(content, title, this.saved.revision);
      this.saved = { content, title, revision };
    });
    this.tail = task;
    return task;
  }

  flush(): Promise<void> { return this.tail; }
}
