'use strict';
/* Nova Host Studio frontend: auth, projects, files, domains and the drag-and-drop editor. */
const $ = (s, r = document) => r.querySelector(s);
function el(tag, attrs, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (k === 'class') e.className = v;
    else if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (v === true) e.setAttribute(k, '');
    else if (v !== false && v != null) e.setAttribute(k, v);
  }
  for (const kid of kids.flat()) {
    if (kid == null || kid === false) continue;
    e.append(kid.nodeType ? kid : document.createTextNode(String(kid)));
  }
  return e;
}

let token = localStorage.getItem('nhs_token');
let userName = localStorage.getItem('nhs_user') || '';
let cleanup = null;

function toast(msg, kind = 'danger') {
  const t = $('#toast');
  t.className = 'alert alert-' + kind + ' position-fixed top-0 start-50 translate-middle-x mt-3';
  t.style.zIndex = 2000;
  t.textContent = msg;
  clearTimeout(toast.t);
  toast.t = setTimeout(() => t.classList.add('d-none'), 4500);
}
const guard = fn => async (...a) => { try { return await fn(...a); } catch (e) { toast(e.message); } };

async function api(method, path, body, query) {
  const headers = {};
  if (token) headers.Authorization = 'Bearer ' + token;
  let payload;
  if (body instanceof ArrayBuffer) payload = body;
  else if (body !== undefined) { headers['Content-Type'] = 'application/json'; payload = JSON.stringify(body); }
  const res = await fetch(path + (query || ''), { method, headers, body: payload });
  if (res.status === 204) return null;
  let data = null;
  try { data = await res.json(); } catch (_) { /* no body */ }
  if (res.status === 401 && token) { logout(); throw new Error('Session expired, please sign in again'); }
  if (!res.ok) throw new Error((data && data.error && data.error.message) || 'Request failed (' + res.status + ')');
  return data;
}

function logout() {
  token = null; userName = '';
  localStorage.removeItem('nhs_token'); localStorage.removeItem('nhs_user');
  location.hash = '#/'; route();
}

/* ---------- routing ---------- */
function route() {
  if (cleanup) { cleanup(); cleanup = null; }
  const app = $('#app'); app.replaceChildren();
  if (!token) return authView(app);
  const h = location.hash;
  let m;
  if ((m = h.match(/^#\/project\/([\w-]+)$/))) return guard(projectView)(app, m[1]);
  if ((m = h.match(/^#\/editor\/([\w-]+)$/))) return guard(editorView)(app, m[1]);
  return guard(dashboardView)(app);
}
window.addEventListener('hashchange', route);

function navbar(...extra) {
  return el('nav', { class: 'navbar navbar-dark bg-dark px-3', style: 'height:56px' },
    el('a', { class: 'navbar-brand', href: '#/' }, 'Nova Host Studio'),
    el('div', { class: 'd-flex align-items-center gap-2' }, extra,
      el('span', { class: 'text-light small' }, userName),
      el('button', { class: 'btn btn-sm btn-outline-light', onclick: logout }, 'Log out')));
}

/* ---------- auth ---------- */
function authView(app) {
  let mode = 'login';
  const box = el('div', { class: 'container', style: 'max-width:420px' });
  const draw = () => {
    box.replaceChildren();
    const email = el('input', { class: 'form-control mb-2', type: 'email', placeholder: 'Email', autocomplete: 'email' });
    const pass = el('input', { class: 'form-control mb-2', type: 'password', placeholder: 'Password (8+ characters)' });
    const name = el('input', { class: 'form-control mb-2', placeholder: 'Your name' });
    const go = guard(async () => {
      const body = mode === 'login'
        ? { email: email.value, password: pass.value }
        : { email: email.value, password: pass.value, display_name: name.value };
      const r = await api('POST', '/api/auth/' + mode, body);
      token = r.token; userName = r.user.display_name;
      localStorage.setItem('nhs_token', token); localStorage.setItem('nhs_user', userName);
      location.hash = '#/'; route();
    });
    box.append(
      el('h3', { class: 'text-center mb-3' }, mode === 'login' ? 'Sign in' : 'Create account'),
      mode === 'register' ? name : null, email, pass,
      el('button', { class: 'btn btn-primary w-100 mb-2', onclick: go }, mode === 'login' ? 'Sign in' : 'Register'),
      el('button', { class: 'btn btn-link w-100', onclick: () => { mode = mode === 'login' ? 'register' : 'login'; draw(); } },
        mode === 'login' ? 'Need an account? Register' : 'Have an account? Sign in'));
  };
  draw();
  app.append(el('div', { class: 'py-5' }, el('h1', { class: 'text-center mb-4' }, 'Nova Host Studio'), box));
}

/* ---------- dashboard ---------- */
async function dashboardView(app) {
  const list = el('div', { class: 'row g-3' });
  const name = el('input', { class: 'form-control', placeholder: 'New project name' });
  const load = async () => {
    const projects = await api('GET', '/api/projects');
    list.replaceChildren(...(projects.length ? projects.map(p =>
      el('div', { class: 'col-md-4' }, el('div', { class: 'card h-100' }, el('div', { class: 'card-body' },
        el('h5', { class: 'card-title' }, p.name),
        el('p', { class: 'card-text text-muted small' }, p.description || 'No description'),
        el('a', { class: 'btn btn-sm btn-primary me-2', href: '#/project/' + p.id }, 'Open'),
        el('button', { class: 'btn btn-sm btn-outline-danger', onclick: guard(async () => {
          if (!confirm('Delete project "' + p.name + '" and everything in it?')) return;
          await api('DELETE', '/api/projects/' + p.id); load();
        }) }, 'Delete'))))) : [el('p', { class: 'text-muted' }, 'No projects yet. Create your first one above.')]));
  };
  app.append(navbar(), el('div', { class: 'container py-4' },
    el('h3', {}, 'Your projects'),
    el('div', { class: 'input-group my-3', style: 'max-width:480px' }, name,
      el('button', { class: 'btn btn-success', onclick: guard(async () => {
        if (!name.value.trim()) return;
        await api('POST', '/api/projects', { name: name.value }); name.value = ''; load();
      }) }, 'Create')),
    list));
  await load();
}

/* ---------- project page ---------- */
async function projectView(app, pid) {
  const [project, templates] = await Promise.all([api('GET', '/api/projects/' + pid), api('GET', '/api/templates')]);
  const sitesBox = el('div'), filesBox = el('div', { class: 'row g-2' }), domainsBox = el('div');

  const loadSites = async () => {
    const sites = await api('GET', `/api/projects/${pid}/websites`);
    sitesBox.replaceChildren(...(sites.length ? sites.map(w => el('div', { class: 'd-flex align-items-center border-bottom py-2' },
      el('span', { class: 'flex-grow-1' }, w.title),
      el('a', { class: 'btn btn-sm btn-primary me-2', href: '#/editor/' + w.id }, 'Edit'),
      el('button', { class: 'btn btn-sm btn-outline-danger', onclick: guard(async () => {
        if (!confirm('Delete "' + w.title + '"?')) return;
        await api('DELETE', '/api/websites/' + w.id); loadSites();
      }) }, 'Delete'))) : [el('p', { class: 'text-muted' }, 'No websites yet.')]));
  };
  const loadFiles = async () => {
    const files = await api('GET', `/api/projects/${pid}/files`);
    filesBox.replaceChildren(...files.map(f => el('div', { class: 'col-6 col-md-3' }, el('div', { class: 'card' },
      el('img', { src: '/files/' + f.id, class: 'card-img-top', style: 'height:100px;object-fit:cover', alt: f.original_name }),
      el('div', { class: 'card-body p-2 small' }, el('div', { class: 'text-truncate' }, f.original_name),
        el('code', {}, '/files/' + f.id.slice(0, 8) + '…'),
        el('div', {}, el('button', { class: 'btn btn-sm btn-outline-danger mt-1', onclick: guard(async () => {
          await api('DELETE', '/api/files/' + f.id); loadFiles();
        }) }, 'Delete')))))));
  };
  const loadDomains = async () => {
    const ds = await api('GET', `/api/projects/${pid}/domains`);
    domainsBox.replaceChildren(...ds.map(d => el('div', { class: 'border rounded p-2 mb-2 bg-white' },
      el('div', { class: 'd-flex align-items-center' },
        el('strong', { class: 'flex-grow-1' }, d.domain),
        el('span', { class: 'badge me-2 ' + (d.verified ? 'bg-success' : 'bg-warning text-dark') }, d.verified ? 'verified' : 'pending'),
        !d.verified ? el('button', { class: 'btn btn-sm btn-primary me-2', onclick: guard(async () => {
          await api('POST', `/api/domains/${d.id}/verify`); toast('Domain verified', 'success'); loadDomains();
        }) }, 'Verify') : null,
        el('button', { class: 'btn btn-sm btn-outline-danger', onclick: guard(async () => {
          await api('DELETE', '/api/domains/' + d.id); loadDomains();
        }) }, 'Remove')),
      !d.verified ? el('div', { class: 'small text-muted mt-1' }, 'Add a DNS TXT record: name ',
        el('code', {}, '_novahost-verify.' + d.domain), ' value ', el('code', {}, d.verify_token),
        ', then press Verify. Also point the domain (A/CNAME) at this server.') : null)));
  };

  const title = el('input', { class: 'form-control', placeholder: 'Website title', value: 'My website' });
  const tplSel = el('select', { class: 'form-select' }, templates.map(t => el('option', { value: t.id }, t.name)));
  const prompt = el('input', { class: 'form-control', placeholder: 'Describe the site, e.g. a landing page for a bakery' });
  const domainIn = el('input', { class: 'form-control', placeholder: 'example.com' });
  const fileIn = el('input', { type: 'file', class: 'form-control', accept: 'image/png,image/jpeg,image/gif,image/webp' });

  const create = guard(async body => {
    const w = await api('POST', `/api/projects/${pid}/websites`, body);
    location.hash = '#/editor/' + w.id;
  });
  app.append(navbar(), el('div', { class: 'container py-4' },
    el('a', { href: '#/' }, '← Projects'),
    el('h3', { class: 'mt-2' }, project.name),
    el('h5', { class: 'mt-4' }, 'Websites'), sitesBox,
    el('div', { class: 'card card-body my-3' },
      el('div', { class: 'row g-2' },
        el('div', { class: 'col-md-4' }, title),
        el('div', { class: 'col-md-8 d-flex gap-2 flex-wrap' },
          el('button', { class: 'btn btn-outline-primary', onclick: () => create({ title: title.value || 'My website' }) }, 'Blank site'),
          tplSel,
          el('button', { class: 'btn btn-outline-primary', onclick: guard(async () => {
            const w = await api('POST', `/api/templates/${tplSel.value}/use`, { project_id: pid, title: title.value });
            location.hash = '#/editor/' + w.id;
          }) }, 'From template'))),
      el('div', { class: 'input-group mt-3' }, prompt,
        el('button', { class: 'btn btn-primary', onclick: guard(async ev => {
          if (!prompt.value.trim()) return;
          ev.target.disabled = true; ev.target.textContent = 'Generating…';
          try {
            const r = await api('POST', '/api/ai/generate', { prompt: prompt.value });
            await create({ title: prompt.value.slice(0, 60), structure: r.structure });
          } finally { ev.target.disabled = false; ev.target.textContent = 'Generate with AI'; }
        }) }, 'Generate with AI'))),
    el('h5', { class: 'mt-4' }, 'Images'),
    el('div', { class: 'input-group mb-2', style: 'max-width:480px' }, fileIn,
      el('button', { class: 'btn btn-success', onclick: guard(async () => {
        const f = fileIn.files[0]; if (!f) return;
        await api('POST', `/api/projects/${pid}/files`, await f.arrayBuffer(), '?name=' + encodeURIComponent(f.name));
        fileIn.value = ''; loadFiles();
      }) }, 'Upload')),
    filesBox,
    el('h5', { class: 'mt-4' }, 'Custom domains'),
    el('div', { class: 'input-group mb-3', style: 'max-width:480px' }, domainIn,
      el('button', { class: 'btn btn-success', onclick: guard(async () => {
        await api('POST', `/api/projects/${pid}/domains`, { domain: domainIn.value }); domainIn.value = ''; loadDomains();
      }) }, 'Add')),
    domainsBox));
  await Promise.all([loadSites(), loadFiles(), loadDomains()]);
}

/* ---------- editor ---------- */
const TYPES = {
  header: { label: 'Header', props: () => ({ text: 'Your headline', subtitle: 'A short subtitle' }) },
  navigation: { label: 'Navigation', props: () => ({ brand: 'Brand', links: [{ label: 'Home', href: '#' }] }) },
  text: { label: 'Text', props: () => ({ text: 'Write something here.', tag: 'p' }) },
  image: { label: 'Image', props: () => ({ src: '', alt: '' }) },
  button: { label: 'Button', props: () => ({ label: 'Click me', href: '#' }) },
  footer: { label: 'Footer', props: () => ({ text: 'Copyright' }) },
  section: { label: 'Section', container: true, props: () => ({ anchor: '' }) },
  container: { label: 'Container', container: true, props: () => ({ anchor: '' }) },
};
const FIELDS = {
  header: [['text', 'Headline'], ['subtitle', 'Subtitle']],
  navigation: [['brand', 'Brand'], ['links', 'Links (one per line: Label | link)', 'links']],
  text: [['text', 'Text', 'textarea'], ['tag', 'Tag', 'select', ['p', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6']]],
  image: [['src', 'Image', 'image'], ['alt', 'Alt text']],
  button: [['label', 'Label'], ['href', 'Link (https://, mailto:, #anchor or /path)']],
  footer: [['text', 'Text']],
  section: [['anchor', 'Anchor id (target for #links)']],
  container: [['anchor', 'Anchor id (target for #links)']],
};
const uid = () => 'c' + Math.random().toString(36).slice(2, 10);
const safeSrc = u => /^(https?:\/\/|\/(?!\/))/i.test((u || '').trim());

async function editorView(app, wid) {
  const site = await api('GET', '/api/websites/' + wid);
  let files = await api('GET', `/api/projects/${site.project_id}/files`);
  let doc = site.structure && Array.isArray(site.structure.components) ? site.structure : { version: 1, components: [] };
  let sel = null, dirty = false, drag = null, history = [];
  const titleIn = el('input', { class: 'form-control form-control-sm', style: 'max-width:260px', value: site.title });
  const status = el('span', { class: 'text-light small ms-2' });
  const canvas = el('div', { class: 'canvas' });
  const props = el('aside', { class: 'right' });
  const jsonBox = el('textarea', { id: 'json-editor', class: 'form-control' });
  const visual = el('div', { class: 'editor' });
  const jsonView = el('div', { class: 'container py-3 d-none' });

  const markDirty = () => { dirty = true; status.textContent = 'Unsaved changes'; };
  const snapshot = () => { history.push(JSON.stringify(doc)); if (history.length > 60) history.shift(); };
  const undo = () => { const s = history.pop(); if (!s) return; doc = JSON.parse(s); sel = null; renderAll(); markDirty(); };

  function find(id, arr = doc.components, parentId = null) {
    for (let i = 0; i < arr.length; i++) {
      if (arr[i].id === id) return { node: arr[i], arr, idx: i, parentId };
      if (arr[i].children) { const r = find(id, arr[i].children, arr[i].id); if (r) return r; }
    }
    return null;
  }
  const inSubtree = (rootId, targetId) => { const r = find(rootId); return !!r && (r.node.id === targetId || !!find(targetId, r.node.children || [], rootId)); };
  const newNode = type => { const n = { id: uid(), type, props: TYPES[type].props() }; if (TYPES[type].container) n.children = []; return n; };

  function buildNode(n) {
    const p = n.props || {}; let inner;
    switch (n.type) {
      case 'header': inner = el('header', { class: 'py-5 text-center bg-light' }, el('div', { class: 'container' }, el('h1', { class: 'display-5' }, p.text || ''), el('p', { class: 'lead' }, p.subtitle || ''))); break;
      case 'navigation': inner = el('nav', { class: 'navbar navbar-expand navbar-light bg-light' }, el('div', { class: 'container' }, el('a', { class: 'navbar-brand', href: '#' }, p.brand || ''), el('ul', { class: 'navbar-nav ms-auto' }, (p.links || []).map(l => el('li', { class: 'nav-item' }, el('a', { class: 'nav-link', href: '#' }, l.label || '')))))); break;
      case 'text': { const tag = ['p', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6'].includes(p.tag) ? p.tag : 'p'; inner = el('div', { class: 'container my-3' }, el(tag, {}, p.text || '')); break; }
      case 'image': inner = el('div', { class: 'container my-3 text-center' }, safeSrc(p.src) ? el('img', { class: 'img-fluid', src: p.src, alt: p.alt || '' }) : el('div', { class: 'img-placeholder' }, 'Image: choose or upload in the panel')); break;
      case 'button': inner = el('div', { class: 'container my-3 text-center' }, el('a', { class: 'btn btn-primary', href: '#' }, p.label || '')); break;
      case 'footer': inner = el('footer', { class: 'py-4 text-center text-muted border-top' }, el('div', { class: 'container' }, p.text || '')); break;
      default: {
        const zone = el('div', { class: 'nh-children container', 'data-owner': n.id });
        (n.children || []).forEach(c => zone.append(buildNode(c)));
        if (!(n.children || []).length) zone.append(el('div', { class: 'text-muted small text-center py-3' }, 'Drop components here'));
        inner = el('section', { class: 'py-4' }, zone);
      }
    }
    const w = el('div', { class: 'nh-node' + (n.id === sel ? ' selected' : ''), draggable: 'true', 'data-id': n.id }, el('span', { class: 'nh-tag' }, TYPES[n.type].label), inner);
    w.addEventListener('click', e => { e.stopPropagation(); select(n.id); });
    w.addEventListener('dragstart', e => { e.stopPropagation(); drag = { kind: 'move', id: n.id }; e.dataTransfer.setData('text/plain', n.id); e.dataTransfer.effectAllowed = 'move'; });
    return w;
  }
  function renderCanvas() {
    canvas.replaceChildren(...doc.components.map(buildNode));
    if (!doc.components.length) canvas.append(el('div', { class: 'text-center text-muted p-5' }, 'Drag components from the left, or click one to add it.'));
  }
  function select(id) { sel = id; renderCanvas(); renderProps(); }
  const renderAll = () => { renderCanvas(); renderProps(); };

  function renderProps() {
    props.replaceChildren();
    const loc = sel && find(sel);
    if (!loc) { props.append(el('p', { class: 'text-muted' }, 'Select a component to edit it.')); return; }
    const n = loc.node; n.props = n.props || {};
    props.append(el('h6', {}, TYPES[n.type].label));
    for (const [key, label, kind, opts] of FIELDS[n.type]) {
      const wrap = el('div', { class: 'mb-3' }, el('label', { class: 'form-label small mb-1' }, label));
      const set = v => { n.props[key] = v; markDirty(); renderCanvas(); };
      let input;
      if (kind === 'textarea') { input = el('textarea', { class: 'form-control', rows: 4 }, n.props[key] || ''); input.addEventListener('input', () => set(input.value)); }
      else if (kind === 'select') { input = el('select', { class: 'form-select' }, opts.map(o => el('option', { value: o, selected: (n.props[key] || 'p') === o }, o))); input.addEventListener('change', () => set(input.value)); }
      else if (kind === 'links') {
        input = el('textarea', { class: 'form-control', rows: 5 }, (n.props.links || []).map(l => (l.label || '') + ' | ' + (l.href || '')).join('\n'));
        input.addEventListener('input', () => set(input.value.split('\n').filter(s => s.trim()).map(s => { const [a, ...b] = s.split('|'); return { label: a.trim(), href: (b.join('|') || '#').trim() }; })));
      } else if (kind === 'image') {
        input = el('input', { class: 'form-control mb-2', value: n.props[key] || '', placeholder: 'https://… or /files/…' });
        input.addEventListener('input', () => set(input.value));
        const pick = el('select', { class: 'form-select mb-2' }, el('option', { value: '' }, 'Choose an uploaded image…'), files.map(f => el('option', { value: '/files/' + f.id }, f.original_name)));
        pick.addEventListener('change', () => { if (pick.value) { snapshot(); input.value = pick.value; set(pick.value); } });
        const up = el('input', { type: 'file', class: 'form-control', accept: 'image/png,image/jpeg,image/gif,image/webp' });
        up.addEventListener('change', guard(async () => {
          const f = up.files[0]; if (!f) return;
          const r = await api('POST', `/api/projects/${site.project_id}/files`, await f.arrayBuffer(), '?name=' + encodeURIComponent(f.name));
          files.unshift(r); snapshot(); set('/files/' + r.id); renderProps(); toast('Image uploaded', 'success');
        }));
        wrap.append(input, pick, up); props.append(wrap); continue;
      } else input = el('input', { class: 'form-control', value: n.props[key] || '' }), input.addEventListener('input', () => set(input.value));
      input.addEventListener('focus', snapshot);
      wrap.append(input); props.append(wrap);
    }
    props.append(el('div', { class: 'd-flex flex-wrap gap-1' },
      el('button', { class: 'btn btn-sm btn-outline-secondary', onclick: () => move(-1) }, '↑'),
      el('button', { class: 'btn btn-sm btn-outline-secondary', onclick: () => move(1) }, '↓'),
      el('button', { class: 'btn btn-sm btn-outline-secondary', onclick: duplicate }, 'Duplicate'),
      el('button', { class: 'btn btn-sm btn-outline-danger', onclick: remove }, 'Delete')));
  }
  function move(d) { const l = find(sel); if (!l) return; const j = l.idx + d; if (j < 0 || j >= l.arr.length) return; snapshot(); [l.arr[l.idx], l.arr[j]] = [l.arr[j], l.arr[l.idx]]; markDirty(); renderCanvas(); }
  function remove() { const l = find(sel); if (!l) return; snapshot(); l.arr.splice(l.idx, 1); sel = null; markDirty(); renderAll(); }
  function duplicate() {
    const l = find(sel); if (!l) return; snapshot();
    const clone = JSON.parse(JSON.stringify(l.node));
    (function reid(n) { n.id = uid(); (n.children || []).forEach(reid); })(clone);
    l.arr.splice(l.idx + 1, 0, clone); sel = clone.id; markDirty(); renderAll();
  }
  function addFromPalette(type) {
    snapshot(); const n = newNode(type); const s = sel && find(sel);
    if (s && TYPES[s.node.type].container) (s.node.children = s.node.children || []).push(n); else doc.components.push(n);
    sel = n.id; markDirty(); renderAll();
  }

  /* drag and drop */
  const clearInd = () => { document.querySelectorAll('.drop-before,.drop-after,.drop-into,.drop-end').forEach(x => x.classList.remove('drop-before', 'drop-after', 'drop-into', 'drop-end')); };
  function target(e) {
    const zone = e.target.closest('.nh-children'), node = e.target.closest('.nh-node');
    if (node && (!zone || zone.contains(node))) {
      const r = node.getBoundingClientRect();
      return { kind: e.clientY < r.top + r.height / 2 ? 'before' : 'after', id: node.dataset.id, elm: node };
    }
    if (zone) return { kind: 'into', id: zone.dataset.owner, elm: zone };
    return { kind: 'end', elm: canvas };
  }
  canvas.addEventListener('dragover', e => {
    if (!drag) return; e.preventDefault(); clearInd();
    const t = target(e); t.elm.classList.add(t.kind === 'before' ? 'drop-before' : t.kind === 'after' ? 'drop-after' : t.kind === 'into' ? 'drop-into' : 'drop-end');
  });
  canvas.addEventListener('dragleave', e => { if (e.target === canvas) clearInd(); });
  canvas.addEventListener('drop', e => {
    e.preventDefault(); const t = target(e); clearInd(); const d = drag; drag = null; if (!d) return;
    if (d.kind === 'move' && t.id && inSubtree(d.id, t.id)) return;
    let destArr, destIdx;
    if (t.kind === 'end') { destArr = doc.components; destIdx = destArr.length; }
    else if (t.kind === 'into') { const o = find(t.id); o.node.children = o.node.children || []; destArr = o.node.children; destIdx = destArr.length; }
    else { const l = find(t.id); destArr = l.arr; destIdx = l.idx + (t.kind === 'after' ? 1 : 0); }
    snapshot();
    if (d.kind === 'new') { const n = newNode(d.type); destArr.splice(destIdx, 0, n); sel = n.id; }
    else { const l = find(d.id); l.arr.splice(l.idx, 1); if (l.arr === destArr && l.idx < destIdx) destIdx--; destArr.splice(destIdx, 0, l.node); }
    markDirty(); renderAll();
  });
  canvas.addEventListener('click', () => { sel = null; renderAll(); });
  const onDragEnd = () => { drag = null; clearInd(); };
  document.addEventListener('dragend', onDragEnd);

  /* save / publish / json */
  const save = guard(async () => {
    if (!jsonView.classList.contains('d-none')) applyJson();
    await api('PUT', '/api/websites/' + wid, { title: titleIn.value, structure: doc });
    dirty = false; status.textContent = 'Saved'; setTimeout(() => { if (!dirty) status.textContent = ''; }, 2000);
  });
  const publish = guard(async () => {
    await save();
    const r = await api('POST', `/api/websites/${wid}/publish`);
    const url = location.origin + r.url;
    status.replaceChildren('Published: ', el('a', { href: url, target: '_blank', class: 'text-info' }, url));
  });
  function applyJson() { const d = JSON.parse(jsonBox.value); if (!d || !Array.isArray(d.components)) throw new Error('JSON needs a "components" array'); snapshot(); doc = d; sel = null; renderAll(); markDirty(); }
  const tabVisual = el('button', { class: 'btn btn-sm btn-light', onclick: guard(() => { if (!jsonView.classList.contains('d-none')) applyJson(); jsonView.classList.add('d-none'); visual.classList.remove('d-none'); }) }, 'Visual');
  const tabJson = el('button', { class: 'btn btn-sm btn-outline-light', onclick: () => { jsonBox.value = JSON.stringify(doc, null, 2); visual.classList.add('d-none'); jsonView.classList.remove('d-none'); } }, 'JSON');

  const palette = el('aside', { class: 'left' }, el('h6', {}, 'Components'),
    Object.entries(TYPES).map(([type, t]) => {
      const item = el('div', { class: 'palette-item border rounded p-2 mb-2 bg-light', draggable: 'true', title: 'Drag onto the page, or click to add' }, t.label);
      item.addEventListener('dragstart', e => { drag = { kind: 'new', type }; e.dataTransfer.setData('text/plain', type); e.dataTransfer.effectAllowed = 'copy'; });
      item.addEventListener('click', () => addFromPalette(type));
      return item;
    }),
    el('p', { class: 'small text-muted mt-3' }, 'Ctrl+S save, Ctrl+Z undo, Delete removes the selected item.'));

  visual.append(palette, el('div', { class: 'canvas-wrap' }, canvas), props);
  jsonView.append(el('p', { class: 'small text-muted' }, 'Edit the saved structure directly. Switch back to Visual to apply it.'), jsonBox);
  app.append(navbar(
    el('a', { class: 'btn btn-sm btn-outline-light', href: '#/project/' + site.project_id }, '← Project'), titleIn,
    tabVisual, tabJson,
    el('button', { class: 'btn btn-sm btn-success', onclick: save }, 'Save'),
    el('button', { class: 'btn btn-sm btn-warning', onclick: publish }, 'Publish'), status), visual, jsonView);
  renderAll();

  const onKey = e => {
    const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement.tagName);
    if ((e.ctrlKey || e.metaKey) && e.key === 's') { e.preventDefault(); save(); }
    else if ((e.ctrlKey || e.metaKey) && e.key === 'z' && !typing) { e.preventDefault(); undo(); }
    else if ((e.key === 'Delete' || e.key === 'Backspace') && !typing && sel) { e.preventDefault(); remove(); }
  };
  const onUnload = e => { if (dirty) { e.preventDefault(); e.returnValue = ''; } };
  document.addEventListener('keydown', onKey); window.addEventListener('beforeunload', onUnload);
  cleanup = () => { document.removeEventListener('keydown', onKey); document.removeEventListener('dragend', onDragEnd); window.removeEventListener('beforeunload', onUnload); };
}

route();
