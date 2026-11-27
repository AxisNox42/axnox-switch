// Outline icons in the Axnox-Focus style (24px grid, 1.6 stroke). `fill` icons are solid shapes.
const ICONS = {
  plus: '<path d="M12 5v14M5 12h14"/>',
  x: '<path d="M6 6l12 12M18 6L6 18"/>',
  min: '<path d="M6 12h12"/>',
  max: '<rect x="6" y="6" width="12" height="12" rx="2"/>',
  play: ['fill', '<path d="M8 5.5v13a1 1 0 0 0 1.5.86l10.5-6.5a1 1 0 0 0 0-1.72L9.5 4.64A1 1 0 0 0 8 5.5z"/>'],
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  trash: '<path d="M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13"/>',
  link: '<path d="M10 14a4 4 0 0 0 5.66 0l3-3a4 4 0 0 0-5.66-5.66l-1 1"/><path d="M14 10a4 4 0 0 0-5.66 0l-3 3a4 4 0 0 0 5.66 5.66l1-1"/>',
  users: '<circle cx="9" cy="8" r="3.2"/><path d="M3 19c0-3.3 2.7-5.5 6-5.5s6 2.2 6 5.5"/><path d="M16 5.2a3.2 3.2 0 0 1 0 6M18 14c2 .7 3 2.4 3 5"/>',
  help: '<circle cx="12" cy="12" r="9"/><path d="M9.6 9.5a2.5 2.5 0 1 1 3.6 2.2c-.8.4-1.2 1-1.2 1.8M12 17h.01"/>',
  image: '<rect x="3" y="5" width="18" height="14" rx="2"/><circle cx="9" cy="10" r="1.6"/><path d="M4 17l5-4 4 3 3-2 4 3"/>',
  refresh: '<path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 5v6h-6"/>',
  broom: '<path d="M14 4l6 6M12.5 8.5l3 3M11 10l-7 7 3 3 7-7"/><path d="M6 15l3 3"/>',
  stop: ['fill', '<rect x="6" y="6" width="12" height="12" rx="2"/>'],
  send: '<path d="M4 12l16-8-6 16-3-7z"/><path d="M11 13l9-9"/>',
};

function ic(name, extra = '') {
  const def = ICONS[name];
  if (!def) return '';
  const [cls, body] = Array.isArray(def) ? def : ['', def];
  return `<svg class="i ${cls} ${extra}" viewBox="0 0 24 24" aria-hidden="true">${body}</svg>`;
}

/** Replace every <i data-ic="name"></i> placeholder under `root` with its SVG. */
function hydrateIcons(root = document) {
  root.querySelectorAll('i[data-ic]').forEach((el) => {
    el.outerHTML = ic(el.dataset.ic);
  });
}
