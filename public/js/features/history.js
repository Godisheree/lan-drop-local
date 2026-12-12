/**
 * Panel riwayat transfer.
 *
 * Menggantikan fetchHistory() / renderHistory() dari client.js lama.
 */

import { el, clear, byId } from '../core/dom.js';
import { t } from '../core/i18n.js';
import { formatBytes, formatTime } from '../core/format.js';
import { attachThumbnail } from './thumbnail.js';
import { renderGallery } from './gallery.js';
import { canReveal, findButton } from './reveal.js';

/**
 * Render daftar riwayat.
 * @param {Array<Object>} items
 */
export function renderHistory(items) {
  const container = byId('historyList');
  if (!container) return;

  clear(container);

  const list = Array.isArray(items) ? items : [];

  // Galeri memakai entri yang sama — tidak menambah request.
  renderGallery(list);

  if (list.length === 0) {
    container.appendChild(el('div', { class: 'empty-state' }, [
      el('span', { class: 'empty-title', text: t('history.empty') }),
      el('span', {
        class: 'empty-hint',
        text: t('history.emptyHint'),
      }),
    ]));
    return;
  }

  for (const item of list.slice(0, 30)) {
    const dirText = item.direction === 'send' ? t('history.sentTo') : t('history.receivedFrom');

    const metaParts = [
      `${dirText} ${item.peer || '?'}`,
      formatBytes(item.fileSize),
      formatTime(item.ts),
    ];
    if (item.resumed) metaParts.push('dilanjutkan');
    if (item.status === 'unconfirmed') metaParts.push(t('history.unconfirmed'));
    else if (item.status === 'cancelled') metaParts.push('dibatalkan');
    else if (item.status === 'failed') metaParts.push('gagal');
    if (item.reason) metaParts.push(item.reason);

    const row = el('div', { class: 'history-item' }, [
      el('div', { class: 'h-body' }, [
        el('span', { class: 'h-name', text: item.fileName || '?' }),
        el('span', { class: 'h-meta', text: metaParts.join(' · ') }),
      ]),
    ]);

    if (item.thumbnailId) {
      attachThumbnail(row, item.thumbnailId, { className: 'h-thumb' });
    }

    // Hanya di mesin yang menjalankan server dan hanya untuk berkas yang
    // benar-benar diterima. Yang dikirim ke server adalah id riwayat, bukan
    // path: /history membuang `savedTo` untuk pemanggil tanpa sesi PIN.
    if (item.direction === 'receive' && item.status === 'completed' && item.id && canReveal()) {
      row.appendChild(findButton({ id: item.id }));
    }

    container.appendChild(row);
  }
}

/**
 * Ambil riwayat dari server.
 */
export async function fetchAndRenderHistory() {
  try {
    const { fetchHistory } = await import('../core/api.js');
    renderHistory(await fetchHistory());
  } catch (_) {
    // Server tidak terjangkau — biarkan isi lama.
  }
}

/**
 * Setup toggle lipatan riwayat.
 *
 * Tombol "hapus riwayat" TIDAK ada di sini: /history/clear butuh PIN, jadi
 * tombolnya pindah ke dashboard (halaman pantau yang sudah terkunci).
 */
export function setupHistory() {
  // Riwayat bisa dilipat supaya panel aktivitas lebih lega.
  const toggle = byId('btnToggleHistory');
  const list = byId('historyList');
  const heading = byId('historyHeading');

  toggle.addEventListener('click', () => {
    const expanded = toggle.getAttribute('aria-expanded') === 'true';
    toggle.setAttribute('aria-expanded', String(!expanded));
    list.hidden = expanded;
    heading.textContent = expanded ? t('history.heading') : t('history.headingHidden');
  });
}
