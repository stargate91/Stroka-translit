import { beginWindowDrag, endWindowDrag, stepWindowDrag } from './platform';

function isInteractiveControl(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest('button, a, input') !== null;
}

/**
 * Bind custom frame-throttled titlebar dragging (avoiding Win32 Aero Shake) and double-click action.
 */
export function bindTitlebarDrag(titlebar: HTMLElement, onDoubleClick: () => void): void {
  let dragging = false;
  let rafId: number | null = null;
  let pointerId: number | null = null;

  const stop = (): void => {
    if (!dragging) {
      return;
    }
    dragging = false;
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
    if (pointerId !== null && titlebar.hasPointerCapture(pointerId)) {
      titlebar.releasePointerCapture(pointerId);
    }
    pointerId = null;
    void endWindowDrag();
  };

  titlebar.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || isInteractiveControl(e.target)) {
      return;
    }
    dragging = true;
    pointerId = e.pointerId;
    titlebar.setPointerCapture(e.pointerId);
    void beginWindowDrag();
  });

  titlebar.addEventListener('pointermove', (e) => {
    if (!dragging || e.pointerId !== pointerId || rafId !== null) {
      return;
    }
    rafId = requestAnimationFrame(() => {
      rafId = null;
      if (dragging) {
        void stepWindowDrag();
      }
    });
  });

  titlebar.addEventListener('pointerup', stop);
  titlebar.addEventListener('pointercancel', stop);
  titlebar.addEventListener('lostpointercapture', stop);
  titlebar.addEventListener('dblclick', (e) => {
    if (!isInteractiveControl(e.target)) {
      onDoubleClick();
    }
  });
}

