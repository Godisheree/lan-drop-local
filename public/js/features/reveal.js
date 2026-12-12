/**
 * Tombol "Temukan" untuk berkas yang diterima.
 *
 * File manager yang dibuka adalah file manager mesin yang menjalankan
 * server, bukan perangkat yang membuka UI ini. Karena itu tombolnya hanya
 * muncul saat UI dibuka dari mesin itu sendiri (loopback) dan bukan dari
 * aplikasi Android, yang juga memuat 127.0.0.1 tapi tidak punya file manager
 * desktop.
 */

import { el } from '../core/dom.js';
import { currentVia, revealFile } from '../core/api.js';
import { showToast } from './notify.js';
import { t } from '../core/i18n.js';

/**
 * Apakah tombol Temukan masuk akal di perangkat ini?
 * @returns {boolean}
 */
export function canReveal() {
  if (currentVia() !== 'local') return false;
  return !/Android|iPhone|iPad|iPod/i.test(navigator.userAgent);
}

/**
 * Buka file manager di folder berkas, dengan berkas terpilih bila didukung.
 * @param {{path?: string, id?: string}} target
 */
export async function findFile(target) {
  try {
    await revealFile(target);
    showToast(t('toast.fileManagerOpened'), 'success');
  } catch (err) {
    showToast(err.message || t('toast.fileManagerFailed'), 'error');
  }
}

/**
 * Tombol Temukan siap pakai.
 * @param {{path?: string, id?: string}} target
 * @param {string} [className='find-btn']
 * @returns {HTMLElement}
 */
export function findButton(target, className = 'find-btn') {
  return el('button', {
    class: className,
    type: 'button',
    'aria-label': t('modal.find'),
    onclick: () => findFile(target),
  }, t('modal.find'));
}
