const tabs = Array.from(document.querySelectorAll('.showcase-tab'));
const imgEl = document.getElementById('showcase-img');
const captionEl = document.getElementById('showcase-caption');

for (const tab of tabs) {
  tab.addEventListener('click', () => {
    const src = tab.getAttribute('data-src');
    const alt = tab.getAttribute('data-alt');
    const caption = tab.getAttribute('data-caption');
    for (const item of tabs) {
      const isActive = item === tab;
      item.classList.toggle('active', isActive);
      item.setAttribute('aria-selected', String(isActive));
    }
    if (imgEl && src) {
      imgEl.setAttribute('src', src);
    }
    if (imgEl && alt) {
      imgEl.setAttribute('alt', alt);
    }
    if (captionEl && caption) {
      captionEl.textContent = caption;
    }
  });
}

const copyButtons = Array.from(document.querySelectorAll('.copy-btn'));
for (const btn of copyButtons) {
  btn.addEventListener('click', async () => {
    const targetId = btn.getAttribute('data-copy-target');
    const target = targetId ? document.getElementById(targetId) : null;
    if (!target) {
      return;
    }
    try {
      await navigator.clipboard.writeText(target.textContent ?? '');
      const prev = btn.textContent;
      btn.textContent = 'Copied';
      window.setTimeout(() => {
        btn.textContent = prev ?? 'Copy';
      }, 1600);
    } catch {
      btn.textContent = 'Copy';
    }
  });
}
