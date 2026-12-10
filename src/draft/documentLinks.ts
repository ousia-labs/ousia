const DOCUMENT_LINKS = {
  'ousia:overview': 'overview',
  'ousia:feedback': 'feedback',
  'ousia:guided': 'guided',
  'ousia:new-document': 'new-document',
  'ousia:settings': 'settings',
  'ousia:new-branch': 'new-branch',
  'ousia:feedback:why': 'why',
  'ousia:feedback:what': 'what',
  'ousia:feedback:needs': 'needs',
  'ousia:feedback:how': 'how',
  'ousia:feedback:coherence': 'coherence',
  'ousia:feedback:cohesion': 'cohesion',
} as const;

export type DocumentAction = typeof DOCUMENT_LINKS[keyof typeof DOCUMENT_LINKS];

export function documentAction(href: string): DocumentAction | null {
  return Object.prototype.hasOwnProperty.call(DOCUMENT_LINKS, href)
    ? DOCUMENT_LINKS[href as keyof typeof DOCUMENT_LINKS] : null;
}

export function allowedEditorUri(href: string, defaultValidate: (href: string) => boolean): boolean {
  return /^ousia:/i.test(href) ? documentAction(href) !== null : defaultValidate(href);
}

export function handleDocumentLink(
  event: MouseEvent,
  root: HTMLElement,
  activate?: (action: DocumentAction) => void,
): boolean {
  const link = event.target instanceof Element ? event.target.closest('a') : null;
  if (!link || !root.contains(link)) return false;
  const href = link.getAttribute('href') ?? '';
  if (!/^ousia:/i.test(href)) return false;
  event.preventDefault();
  const action = documentAction(href);
  // Selecting link text is still editing, not navigation.
  if (action && event.button === 0 && !event.altKey
    && (root.ownerDocument.getSelection()?.isCollapsed ?? true)) activate?.(action);
  return true;
}
