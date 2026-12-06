import { logWarn } from './logger';

export type TooltipSide = 'top' | 'bottom';

export interface TooltipRect {
  left: number;
  top: number;
  right: number;
  bottom: number;
  width: number;
  height: number;
}

export interface TooltipPosition {
  left: number;
  top: number;
  side: TooltipSide;
}

export interface TooltipOptions {
  openDelayMs?: number;
  skipDelayMs?: number;
  offsetPx?: number;
}

export interface TooltipController {
  refresh(): void;
  hide(): void;
  destroy(): void;
}

const DEFAULT_OPEN_DELAY_MS = 340;
const DEFAULT_SKIP_DELAY_MS = 450;
const DEFAULT_OFFSET_PX = 8;
const VIEWPORT_MARGIN_PX = 8;

/**
 * Compute collision-aware coordinates for a floating tooltip relative to its trigger and viewport.
 */
export function computeTooltipPosition(
  trigger: TooltipRect,
  tooltip: Readonly<{ width: number; height: number }>,
  viewport: Readonly<{ width: number; height: number }>,
  preferredSide: TooltipSide = 'top',
  offsetPx = DEFAULT_OFFSET_PX,
  marginPx = VIEWPORT_MARGIN_PX,
): TooltipPosition {
  const spaceAbove = trigger.top - marginPx;
  const spaceBelow = viewport.height - trigger.bottom - marginPx;
  const needed = tooltip.height + offsetPx;

  let side: TooltipSide = preferredSide;
  if (preferredSide === 'top' && spaceAbove < needed && spaceBelow >= spaceAbove) {
    side = 'bottom';
  } else if (preferredSide === 'bottom' && spaceBelow < needed && spaceAbove >= spaceBelow) {
    side = 'top';
  }

  const rawTop = side === 'top' ? trigger.top - offsetPx - tooltip.height : trigger.bottom + offsetPx;
  const maxTop = Math.max(marginPx, viewport.height - marginPx - tooltip.height);
  const top = Math.min(maxTop, Math.max(marginPx, rawTop));

  const rawLeft = trigger.left + (trigger.width - tooltip.width) / 2;
  const maxLeft = Math.max(marginPx, viewport.width - marginPx - tooltip.width);
  const left = Math.min(maxLeft, Math.max(marginPx, rawLeft));

  return { left, top, side };
}

function getTriggerElement(target: EventTarget | null): HTMLElement | null {
  if (!(target instanceof Element)) {
    return null;
  }
  const el = target.closest('[data-tooltip]');
  return el instanceof HTMLElement ? el : null;
}

function isFocusVisible(el: HTMLElement): boolean {
  try {
    return el.matches(':focus-visible');
  } catch (err) {
    logWarn('tooltip', 'Selector :focus-visible check failed', err);
    return false;
  }
}

/**
 * Initialize a single-portal, Radix-inspired tooltip controller using `data-tooltip` attributes.
 */
export function initTooltips(options: TooltipOptions = {}): TooltipController {
  const openDelayMs = options.openDelayMs ?? DEFAULT_OPEN_DELAY_MS;
  const skipDelayMs = options.skipDelayMs ?? DEFAULT_SKIP_DELAY_MS;
  const offsetPx = options.offsetPx ?? DEFAULT_OFFSET_PX;

  const tooltipEl = document.createElement('div');
  tooltipEl.id = 'stroka-tooltip';
  tooltipEl.className = 'ui-tooltip';
  tooltipEl.setAttribute('role', 'tooltip');
  tooltipEl.setAttribute('aria-hidden', 'true');
  tooltipEl.dataset['side'] = 'top';

  const textEl = document.createElement('span');
  const kbdEl = document.createElement('kbd');
  kbdEl.className = 'ui-tooltip-kbd is-hidden';
  tooltipEl.append(textEl, kbdEl);
  document.body.appendChild(tooltipEl);

  let activeTrigger: HTMLElement | null = null;
  let pendingTrigger: HTMLElement | null = null;
  let openTimer: ReturnType<typeof setTimeout> | null = null;
  let lastClosedAt = 0;

  function clearPendingTimer(): void {
    if (openTimer !== null) {
      clearTimeout(openTimer);
      openTimer = null;
    }
    pendingTrigger = null;
  }

  function renderContent(trigger: HTMLElement): boolean {
    const message = trigger.dataset['tooltip']?.trim() ?? '';
    if (!message) {
      return false;
    }
    textEl.textContent = message;
    const shortcut = trigger.dataset['tooltipKbd']?.trim() ?? '';
    if (shortcut) {
      kbdEl.textContent = shortcut;
      kbdEl.classList.remove('is-hidden');
    } else {
      kbdEl.textContent = '';
      kbdEl.classList.add('is-hidden');
    }
    return true;
  }

  function positionFor(trigger: HTMLElement): void {
    const preferred: TooltipSide = trigger.dataset['tooltipSide'] === 'bottom' ? 'bottom' : 'top';
    const triggerRect = trigger.getBoundingClientRect();
    // Measure unscaled fractional dimensions so subpixel widths never overflow viewport margins.
    const prevTransform = tooltipEl.style.transform;
    const prevTransition = tooltipEl.style.transition;
    tooltipEl.style.transition = 'none';
    tooltipEl.style.transform = 'none';
    tooltipEl.style.left = '0px';
    tooltipEl.style.top = '0px';
    const measured = tooltipEl.getBoundingClientRect();
    tooltipEl.style.transform = prevTransform;
    tooltipEl.style.transition = prevTransition;

    const pos = computeTooltipPosition(
      triggerRect,
      { width: Math.ceil(measured.width), height: Math.ceil(measured.height) },
      { width: window.innerWidth, height: window.innerHeight },
      preferred,
      offsetPx,
    );
    tooltipEl.dataset['side'] = pos.side;
    tooltipEl.style.left = `${String(Math.floor(pos.left))}px`;
    tooltipEl.style.top = `${String(Math.floor(pos.top))}px`;
  }

  function show(trigger: HTMLElement): void {
    clearPendingTimer();
    if (!trigger.isConnected || !renderContent(trigger)) {
      hide(false);
      return;
    }
    if (activeTrigger && activeTrigger !== trigger) {
      activeTrigger.removeAttribute('aria-describedby');
    }
    activeTrigger = trigger;
    trigger.setAttribute('aria-describedby', tooltipEl.id);
    positionFor(trigger);
    tooltipEl.setAttribute('aria-hidden', 'false');
    tooltipEl.classList.add('is-visible');
    requestAnimationFrame(() => {
      if (activeTrigger === trigger && trigger.isConnected) {
        positionFor(trigger);
      }
    });
  }

  function hide(recordClose = true): void {
    clearPendingTimer();
    if (activeTrigger) {
      activeTrigger.removeAttribute('aria-describedby');
      activeTrigger = null;
      if (recordClose) {
        lastClosedAt = Date.now();
      }
    }
    tooltipEl.setAttribute('aria-hidden', 'true');
    tooltipEl.classList.remove('is-visible');
  }

  function scheduleOpen(trigger: HTMLElement): void {
    if (activeTrigger === trigger || pendingTrigger === trigger) {
      return;
    }
    clearPendingTimer();
    const withinSkipWindow = activeTrigger !== null || Date.now() - lastClosedAt < skipDelayMs;
    if (withinSkipWindow || openDelayMs <= 0) {
      show(trigger);
      return;
    }
    pendingTrigger = trigger;
    openTimer = setTimeout(() => {
      openTimer = null;
      pendingTrigger = null;
      show(trigger);
    }, openDelayMs);
  }

  function handlePointerOver(e: PointerEvent): void {
    const trigger = getTriggerElement(e.target);
    if (trigger) {
      scheduleOpen(trigger);
    }
  }

  function handlePointerOut(e: PointerEvent): void {
    const leaving = getTriggerElement(e.target);
    if (!leaving) {
      return;
    }
    if (e.relatedTarget instanceof Node && leaving.contains(e.relatedTarget)) {
      return;
    }
    if (pendingTrigger === leaving || activeTrigger === leaving) {
      hide();
    }
  }

  function handleFocusIn(e: FocusEvent): void {
    const trigger = getTriggerElement(e.target);
    if (trigger && isFocusVisible(trigger)) {
      scheduleOpen(trigger);
    }
  }

  function handleFocusOut(e: FocusEvent): void {
    const leaving = getTriggerElement(e.target);
    if (!leaving) {
      return;
    }
    if (e.relatedTarget instanceof Node && leaving.contains(e.relatedTarget)) {
      return;
    }
    if (pendingTrigger === leaving || activeTrigger === leaving) {
      hide();
    }
  }

  function handlePointerDown(): void {
    hide(false);
  }

  function handleKeyDown(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      hide(false);
    }
  }

  function handleWindowBlur(): void {
    hide(false);
  }

  function repositionActive(): void {
    if (activeTrigger?.isConnected) {
      positionFor(activeTrigger);
    }
  }

  document.addEventListener('pointerover', handlePointerOver);
  document.addEventListener('pointerout', handlePointerOut);
  document.addEventListener('pointerdown', handlePointerDown);
  document.addEventListener('focusin', handleFocusIn);
  document.addEventListener('focusout', handleFocusOut);
  document.addEventListener('keydown', handleKeyDown);
  window.addEventListener('blur', handleWindowBlur);
  window.addEventListener('resize', repositionActive);
  document.fonts.addEventListener('loadingdone', repositionActive);

  return {
    refresh(): void {
      if (activeTrigger) {
        if (activeTrigger.isConnected && renderContent(activeTrigger)) {
          positionFor(activeTrigger);
        } else {
          hide(false);
        }
      }
    },
    hide(): void {
      hide(false);
    },
    destroy(): void {
      hide(false);
      document.removeEventListener('pointerover', handlePointerOver);
      document.removeEventListener('pointerout', handlePointerOut);
      document.removeEventListener('pointerdown', handlePointerDown);
      document.removeEventListener('focusin', handleFocusIn);
      document.removeEventListener('focusout', handleFocusOut);
      document.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('blur', handleWindowBlur);
      window.removeEventListener('resize', repositionActive);
      document.fonts.removeEventListener('loadingdone', repositionActive);
      tooltipEl.remove();
    },
  };
}
