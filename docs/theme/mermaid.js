(() => {
  const MERMAID_CDN = 'https://cdn.jsdelivr.net/npm/mermaid@11/dist/mermaid.esm.min.mjs';
  const DARK_THEMES = ['coal', 'navy', 'ayu'];

  const isDark = () =>
    DARK_THEMES.some((cls) => document.documentElement.classList.contains(cls));

  async function renderAll(mermaid, containers) {
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: 'loose',
      theme: isDark() ? 'dark' : 'default',
    });
    for (const el of containers) {
      el.removeAttribute('data-processed');
      el.textContent = el.dataset.mermaidSrc || '';
    }
    await mermaid.run({ nodes: containers });
  }

  async function init() {
    const blocks = Array.from(document.querySelectorAll('pre > code.language-mermaid'));
    if (blocks.length === 0) return;

    const containers = blocks.map((code) => {
      const pre = code.parentElement;
      const div = document.createElement('div');
      div.className = 'mermaid';
      div.dataset.mermaidSrc = code.textContent || '';
      div.textContent = div.dataset.mermaidSrc;
      pre.replaceWith(div);
      return div;
    });

    const { default: mermaid } = await import(MERMAID_CDN);
    await renderAll(mermaid, containers);

    let lastDark = isDark();
    const observer = new MutationObserver(() => {
      const nowDark = isDark();
      if (nowDark !== lastDark) {
        lastDark = nowDark;
        void renderAll(mermaid, containers);
      }
    });
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['class'],
    });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => void init());
  } else {
    void init();
  }
})();
