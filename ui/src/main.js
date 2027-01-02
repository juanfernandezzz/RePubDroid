import { addPluginListener, invoke } from '@tauri-apps/api/core';

const state = {
  session: null,
  chapterIndex: 0,
  chapterPath: null,
  // Clave compuesta `${chapterPath}\0${blockId}` -> { chapterPath, blockId, innerHtml }
  pendingPatches: new Map(),
  flushTimer: null,
  activeFlush: null,
  isBusy: false,
  toastTimer: null,
};

const el = (id) => document.getElementById(id);

function setControlsDisabled(disabled) {
  state.isBusy = disabled;
  for (const id of ['btn-open-top', 'btn-save', 'btn-back', 'btn-prev', 'btn-next', 'chapter-select']) {
    const node = el(id);
    if (node) node.disabled = disabled;
  }
  if (!disabled && state.session) {
    el('btn-prev').disabled = state.chapterIndex <= 0;
    el('btn-next').disabled = state.chapterIndex >= state.session.chapter_count - 1;
  }
}

function showScreen(name) {
  el('view-home').classList.toggle('hidden', name !== 'home');
  el('view-editor').classList.toggle('hidden', name !== 'editor');
}

function setHomeError(msg) {
  const box = el('home-error');
  if (!msg) {
    box.classList.add('hidden');
    box.textContent = '';
    return;
  }
  box.textContent = msg;
  box.classList.remove('hidden');
}

function showToast(msg, kind = 'info') {
  const t = el('editor-alert');
  t.textContent = msg;
  t.className = `toast ${kind === 'error' ? 'error' : kind === 'ok' ? 'ok' : ''}`;
  t.classList.remove('hidden');
  clearTimeout(state.toastTimer);
  state.toastTimer = setTimeout(() => t.classList.add('hidden'), 5000);
}

function setSaveStatus(text, mode = 'idle') {
  const s = el('save-status');
  s.textContent = text;
  s.className = `save-status ${mode === 'dirty' ? 'dirty' : mode === 'ok' ? 'ok' : ''}`;
}

function setMetric(text) {
  el('metric-text').textContent = text;
}

function formatError(err) {
  if (typeof err === 'string') return err;
  if (err && typeof err.message === 'string') return err.message;
  return String(err);
}

async function checkPendingRecovery() {
  try {
    const pending = await invoke('check_pending_recovery');
    const banner = el('recovery-banner');
    if (pending) {
      el('recovery-text').textContent =
        `${pending.display_name} (${pending.edit_count} ediciones guardadas localmente).`;
      banner.dataset.sessionId = pending.session_id;
      banner.classList.remove('hidden');
    } else {
      banner.classList.add('hidden');
    }
  } catch (err) {
    console.warn('Error comprobando recuperación:', err);
  }
}

async function openEpub() {
  if (state.isBusy) return;
  setHomeError('');
  try {
    await flushPendingPatches();
    setControlsDisabled(true);
    const summary = await invoke('open_epub_dialog');
    if (!summary) return;
    activateSession(summary);
    await loadChapter(0);
    setMetric(`Abierto en ${summary.open_ms.toFixed(1)} ms · ${summary.chapter_count} cap.`);
  } catch (err) {
    const msg = formatError(err);
    if (el('view-home').classList.contains('hidden')) {
      showToast(msg, 'error');
    } else {
      setHomeError(msg);
    }
  } finally {
    setControlsDisabled(false);
  }
}

async function recoverSession() {
  const sessionId = el('recovery-banner').dataset.sessionId;
  if (!sessionId || state.isBusy) return;
  setHomeError('');
  try {
    setControlsDisabled(true);
    const summary = await invoke('recover_session', { sessionId });
    activateSession(summary);
    await loadChapter(0);
    showToast('Cambios recuperados desde el diario local.', 'ok');
    setMetric(`Recuperado en ${summary.open_ms.toFixed(1)} ms`);
  } catch (err) {
    setHomeError(formatError(err));
  } finally {
    setControlsDisabled(false);
  }
}

async function discardRecovery() {
  const sessionId = el('recovery-banner').dataset.sessionId;
  if (!sessionId) return;
  try {
    await invoke('discard_session', { sessionId });
    await checkPendingRecovery();
  } catch (err) {
    setHomeError(formatError(err));
  }
}

function activateSession(summary) {
  state.session = summary;
  state.pendingPatches.clear();
  el('book-title').textContent = summary.title || summary.display_name;
  setSaveStatus(
    summary.has_unsaved_edits ? 'Cambios locales sin exportar' : 'Sin cambios',
    summary.has_unsaved_edits ? 'dirty' : 'idle',
  );

  const select = el('chapter-select');
  select.innerHTML = '';
  summary.chapters.forEach((ch) => {
    const opt = document.createElement('option');
    opt.value = String(ch.index);
    opt.textContent = ch.title;
    select.appendChild(opt);
  });

  showScreen('editor');
}

async function loadChapter(index) {
  if (!state.session) return;
  if (index < 0 || index >= state.session.chapter_count) return;

  await flushPendingPatches();
  const t0 = performance.now();
  const view = await invoke('get_chapter_view', { index });
  state.chapterIndex = view.chapter_index;
  state.chapterPath = view.chapter_path;

  el('chapter-select').value = String(view.chapter_index);
  el('btn-prev').disabled = view.chapter_index <= 0;
  el('btn-next').disabled = view.chapter_index >= state.session.chapter_count - 1;

  const frame = el('epub-frame');
  await new Promise((resolve) => {
    const onLoad = () => {
      frame.removeEventListener('load', onLoad);
      attachIframeListeners(frame, view.chapter_path);
      resolve();
    };
    frame.addEventListener('load', onLoad);
    frame.srcdoc = view.html;
  });

  const totalMs = performance.now() - t0;
  setMetric(
    `Cap. ${view.chapter_index + 1}/${state.session.chapter_count} · Rust ${view.load_ms.toFixed(1)} ms · total ${totalMs.toFixed(1)} ms · ${view.boxes.length} estilos de cuadro`,
  );
}

function attachIframeListeners(frame, chapterPath) {
  const doc = frame.contentDocument;
  if (!doc) return;

  doc.addEventListener(
    'click',
    (ev) => {
      const a = ev.target && ev.target.closest ? ev.target.closest('a') : null;
      if (a) {
        ev.preventDefault();
        showToast('Enlaces desactivados mientras editas.', 'info');
      }
    },
    true,
  );

  doc.addEventListener('paste', (ev) => {
    const target = findEditableBlock(ev.target);
    if (!target) return;
    ev.preventDefault();
    const text = (ev.clipboardData && ev.clipboardData.getData('text/plain')) || '';
    const sel = frame.contentWindow ? frame.contentWindow.getSelection() : null;
    if (sel && sel.rangeCount > 0) {
      const range = sel.getRangeAt(0);
      range.deleteContents();
      const node = doc.createTextNode(text);
      range.insertNode(node);
      range.setStartAfter(node);
      range.collapse(true);
      sel.removeAllRanges();
      sel.addRange(range);
    }
    queueBlockPatch(chapterPath, target);
  });

  doc.addEventListener('input', (ev) => {
    const target = findEditableBlock(ev.target);
    if (!target) return;
    queueBlockPatch(chapterPath, target);
  });

  doc.addEventListener('compositionend', (ev) => {
    const target = findEditableBlock(ev.target);
    if (!target) return;
    queueBlockPatch(chapterPath, target);
  });

  doc.addEventListener('focusout', () => {
    flushPendingPatches();
  });

  doc.addEventListener('focusin', (ev) => {
    const target = findEditableBlock(ev.target);
    if (!target) return;
    setTimeout(() => {
      try {
        target.scrollIntoView({ block: 'center', behavior: 'smooth' });
      } catch {
        // ignorar en WebView antiguos
      }
    }, 250);
  });
}

function findEditableBlock(node) {
  let cur = node;
  while (cur) {
    if (cur.nodeType === 1 && cur.hasAttribute && cur.hasAttribute('data-rpd-id')) {
      return cur;
    }
    cur = cur.parentNode;
  }
  return null;
}

function queueBlockPatch(chapterPath, blockEl) {
  const blockId = blockEl.getAttribute('data-rpd-id');
  if (!blockId || !chapterPath) return;
  const key = `${chapterPath}\0${blockId}`;
  state.pendingPatches.set(key, {
    chapterPath,
    blockId,
    innerHtml: blockEl.innerHTML,
  });
  setSaveStatus('Guardando borrador…', 'dirty');
  clearTimeout(state.flushTimer);
  state.flushTimer = setTimeout(() => {
    flushPendingPatches();
  }, 150);
}

// Single-flight serializado: nunca envía un parche viejo después de uno nuevo ni
// deja que save_epub corra mientras un volcado sigue en vuelo.
async function flushPendingPatches() {
  clearTimeout(state.flushTimer);
  state.flushTimer = null;

  if (state.activeFlush) {
    await state.activeFlush;
    if (state.pendingPatches.size === 0) return;
  }

  state.activeFlush = (async () => {
    while (state.session && state.pendingPatches.size > 0) {
      const batch = Array.from(state.pendingPatches.entries());
      state.pendingPatches.clear();
      try {
        const t0 = performance.now();
        for (const [, patch] of batch) {
          await invoke('save_block_edit', {
            chapterPath: patch.chapterPath,
            blockId: patch.blockId,
            innerHtml: patch.innerHtml,
          });
        }
        if (state.session) {
          state.session.has_unsaved_edits = true;
        }
        const ms = performance.now() - t0;
        setSaveStatus('Borrador guardado', 'dirty');
        setMetric(`Diario actualizado (${batch.length} bloque/s) en ${ms.toFixed(1)} ms`);
      } catch (err) {
        for (const [key, patch] of batch) {
          if (!state.pendingPatches.has(key)) {
            state.pendingPatches.set(key, patch);
          }
        }
        showToast(`Error guardando borrador: ${formatError(err)}`, 'error');
        break;
      }
    }
  })();

  try {
    await state.activeFlush;
  } finally {
    state.activeFlush = null;
  }
}

function openSaveModal() {
  if (!state.session || state.isBusy) return;
  const overwriteBtn = el('btn-save-overwrite');
  overwriteBtn.disabled = !state.session.can_write || !state.session.source_uri;
  el('save-modal-desc').textContent = state.session.can_write
    ? 'Primero validaremos el archivo completo localmente. El original no se toca si la validación falla.'
    : 'El archivo original es de solo lectura; puedes guardarlo como una copia nueva.';
  el('save-modal').classList.remove('hidden');
}

function closeSaveModal() {
  el('save-modal').classList.add('hidden');
}

async function executeSave(mode) {
  closeSaveModal();
  if (!state.session || state.isBusy) return;
  try {
    setControlsDisabled(true);
    await flushPendingPatches();
    if (state.pendingPatches.size > 0) {
      throw new Error('No se pudo volcar el borrador pendiente.');
    }
    setSaveStatus('Validando y guardando…', 'dirty');
    const result = await invoke('save_epub', { mode });
    if (!result) {
      setSaveStatus(
        state.session.has_unsaved_edits ? 'Borrador guardado' : 'Sin cambios',
        state.session.has_unsaved_edits ? 'dirty' : 'idle',
      );
      return;
    }
    state.session.has_unsaved_edits = false;
    state.session.can_write = result.can_write;
    if (result.uri) state.session.source_uri = result.uri;
    if (result.display_name) state.session.display_name = result.display_name;
    setSaveStatus('Guardado', 'ok');
    showToast(
      `Guardado correcto (${result.modified_chapters} capítulo/s modificado/s, ${result.export_ms.toFixed(1)} ms).`,
      'ok',
    );
    setMetric(`Guardado ${mode === 'copy' ? 'como copia' : 'sobre original'} · ${result.export_ms.toFixed(1)} ms`);
  } catch (err) {
    setSaveStatus('Error al guardar (borrador intacto)', 'dirty');
    showToast(`No se pudo guardar: ${formatError(err)}. Tu borrador sigue a salvo.`, 'error');
  } finally {
    setControlsDisabled(false);
  }
}

async function goHome() {
  if (state.isBusy) return;
  await flushPendingPatches();
  state.session = null;
  state.chapterPath = null;
  el('epub-frame').srcdoc = '';
  showScreen('home');
  await checkPendingRecovery();
}

function init() {
  el('btn-open-home').addEventListener('click', openEpub);
  el('btn-open-top').addEventListener('click', openEpub);
  el('btn-recover').addEventListener('click', recoverSession);
  el('btn-discard-recovery').addEventListener('click', discardRecovery);
  el('btn-back').addEventListener('click', goHome);
  el('btn-prev').addEventListener('click', () => {
    if (!state.isBusy) loadChapter(state.chapterIndex - 1);
  });
  el('btn-next').addEventListener('click', () => {
    if (!state.isBusy) loadChapter(state.chapterIndex + 1);
  });
  el('chapter-select').addEventListener('change', (ev) => {
    if (!state.isBusy) loadChapter(Number(ev.target.value));
  });
  el('btn-save').addEventListener('click', openSaveModal);
  el('btn-save-overwrite').addEventListener('click', () => executeSave('overwrite'));
  el('btn-save-copy').addEventListener('click', () => executeSave('copy'));
  el('btn-save-cancel').addEventListener('click', closeSaveModal);

  document.addEventListener('visibilitychange', () => {
    if (document.hidden) flushPendingPatches();
  });
  window.addEventListener('pagehide', () => {
    flushPendingPatches();
  });
  addPluginListener('repubdroid-saf', 'pause', () => {
    flushPendingPatches();
  }).catch((err) => {
    console.warn('No se pudo registrar listener nativo onPause:', err);
  });

  checkPendingRecovery();
}

init();
