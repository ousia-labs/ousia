(() => {
  const reply = window.__TAURI_INTERNALS__.invoke.bind(window.__TAURI_INTERNALS__);
  const ticket = __CAPTURE_TICKET__;
  try {
    // The native receiver separately enforces UTF-8 size and session ownership.
    if (document.getElementsByTagName('*').length > 50000) throw new Error('import.resourceLimit');
    const html = document.documentElement.outerHTML;
    if (html.length > 4000000) throw new Error('import.resourceLimit');
    void reply('plugin:article-capture|article_capture_result', { ticket, html, error: null });
  } catch (_) {
    void reply('plugin:article-capture|article_capture_result', { ticket, html: '', error: 'import.resourceLimit' });
  }
})();
