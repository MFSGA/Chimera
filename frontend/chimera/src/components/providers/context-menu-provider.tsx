import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuShortcut,
  ContextMenuTrigger,
} from '@chimera/ui/context-menu';
import {
  LauncherMenuGroup,
  launcherMenuRowClassName,
} from '@chimera/ui/launcher-menu';
import {
  readText as readClipboardText,
  writeText as writeClipboardText,
} from '@tauri-apps/plugin-clipboard-manager';
import ContentCopy from '~icons/material-symbols/content-copy-rounded';
import ContentCut from '~icons/material-symbols/content-cut-rounded';
import ContentPaste from '~icons/material-symbols/content-paste-rounded';
import {
  Children,
  cloneElement,
  ComponentProps,
  createContext,
  PropsWithChildren,
  ReactElement,
  ReactNode,
  Ref,
  RefCallback,
  RefObject,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { createPortal } from 'react-dom';
import * as m from '@/paraglide/messages';

type ContextMenuVariant = ComponentProps<typeof ContextMenuContent>['variant'];

type ContextMenuRegistryValue = {
  registerElement: (
    el: Element,
    getChildren: () => ReactNode,
    getVariant?: () => ContextMenuVariant,
  ) => void;
  unregisterElement: (el: Element) => void;
};

const ContextMenuRegistryContext =
  createContext<ContextMenuRegistryValue | null>(null);

const useContextMenuRegistry = () => {
  const context = useContext(ContextMenuRegistryContext);

  if (!context) {
    throw new Error(
      'useContextMenuRegistry must be used within a ContextMenuRegistryContext',
    );
  }

  return context;
};

export function useRegisterContextMenu<T extends Element>(
  menuChildren: ReactNode,
): RefCallback<T> {
  const { registerElement, unregisterElement } = useContextMenuRegistry();

  const elementRef = useRef<T | null>(null);

  const childrenRef = useRef(menuChildren);

  childrenRef.current = menuChildren;

  const getChildren = useCallback(() => childrenRef.current, []);

  return useCallback(
    (el: T | null) => {
      if (elementRef.current) {
        unregisterElement(elementRef.current);
        elementRef.current = null;
      }

      if (el) {
        elementRef.current = el;
        registerElement(el, getChildren);
      }
    },
    [registerElement, unregisterElement, getChildren],
  );
}

type RegisterContextMenuInternalCtxValue = {
  childrenRef: RefObject<ReactNode>;
  variantRef: RefObject<ContextMenuVariant>;
  setTriggerEl: (el: Element | null) => void;
};

const RegisterContextMenuInternalCtx =
  createContext<RegisterContextMenuInternalCtxValue | null>(null);

const useRegisterContextMenuInternal = () => {
  const ctx = useContext(RegisterContextMenuInternalCtx);

  if (!ctx) {
    throw new Error(
      'RegisterContextMenuTrigger/Content must be used within RegisterContextMenu',
    );
  }

  return ctx;
};

export function RegisterContextMenu({ children }: PropsWithChildren) {
  const { registerElement, unregisterElement } = useContextMenuRegistry();

  const triggerElRef = useRef<Element | null>(null);
  const childrenRef = useRef<ReactNode>(null);
  const variantRef = useRef<ContextMenuVariant>(undefined);

  const getChildren = useCallback(() => childrenRef.current, []);
  const getVariant = useCallback(() => variantRef.current, []);

  const setTriggerEl = useCallback(
    (el: Element | null) => {
      if (triggerElRef.current) {
        unregisterElement(triggerElRef.current);
      }
      triggerElRef.current = el;
      if (el) {
        registerElement(el, getChildren, getVariant);
      }
    },
    [registerElement, unregisterElement, getChildren, getVariant],
  );

  const value = useMemo(
    () => ({ childrenRef, variantRef, setTriggerEl }),
    [setTriggerEl],
  );

  return (
    <RegisterContextMenuInternalCtx.Provider value={value}>
      {children}
    </RegisterContextMenuInternalCtx.Provider>
  );
}

/**
 * Attaches context-menu registration to its child element.
 *
 * - `asChild` (default `false`): wraps children in a `<span>`.
 * - `asChild={true}`: merges the registration ref directly into the single
 *   child element, preserving any existing ref on it.
 */
export function RegisterContextMenuTrigger({
  children,
  asChild = false,
}: {
  children: ReactElement;
  asChild?: boolean;
}) {
  const { setTriggerEl } = useRegisterContextMenuInternal();

  // For asChild: keep the child's original ref in a stable container so
  // mergedRef doesn't have it as a dep and stays stable across renders.
  const child = Children.only(children) as ReactElement<{
    ref?: Ref<Element>;
  }>;
  const originalRefLatest = useRef<Ref<Element> | undefined>(child.props.ref);
  originalRefLatest.current = child.props.ref;

  const mergedRef = useCallback(
    (el: Element | null) => {
      setTriggerEl(el);
      const orig = originalRefLatest.current;

      if (typeof orig === 'function') {
        orig(el);
      } else if (orig != null) {
        (orig as RefObject<Element | null>).current = el;
      }
    },
    [setTriggerEl],
  );

  if (asChild) {
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    return cloneElement(child, { ref: mergedRef } as any);
  }

  return <span ref={setTriggerEl}>{children}</span>;
}

export function RegisterContextMenuContent({
  children,
  variant,
}: PropsWithChildren<{ variant?: ContextMenuVariant }>) {
  const { childrenRef, variantRef } = useRegisterContextMenuInternal();

  variantRef.current = variant;

  // Update the ref synchronously during render so getChildren() always returns
  // the latest JSX when the menu opens (safe — mutating a ref, not state).
  childrenRef.current = children;

  useEffect(() => {
    // Also set in the effect body so that React StrictMode's cleanup+re-invoke
    // cycle restores the value after the cleanup sets it to null. Later
    // renders update it above, so it runs on mount and unmount only.
    childrenRef.current = children;

    return () => {
      childrenRef.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [childrenRef]);

  return null;
}

const isEditable = (el: Element | null): boolean => {
  if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) {
    return !el.disabled && !el.readOnly && el.selectionStart !== null;
  }
  return el instanceof HTMLElement && el.isContentEditable;
};
const textControl = (el: Element | null) =>
  el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement
    ? el
    : null;
const editableTarget = (el: Element | null): Element | null => {
  if (!el) return null;
  if (textControl(el)) return el;
  if (el instanceof HTMLElement && el.isContentEditable) {
    return (
      el.closest(
        '[contenteditable="true"],[contenteditable=""],[contenteditable="plaintext-only"]',
      ) ?? el
    );
  }
  return null;
};
export default function ContextMenuProvider({
  children,
  nativeClipboard = true,
}: PropsWithChildren<{ nativeClipboard?: boolean }>) {
  const [hasSelection, setHasSelection] = useState(false);

  const [editable, setEditable] = useState(false);

  const [customChildren, setCustomChildren] = useState<ReactNode>(null);
  const [customVariant, setCustomVariant] = useState<ContextMenuVariant>();

  const targetRef = useRef<Element | null>(null);

  const [open, setOpen] = useState(false);

  const [selectionRects, setSelectionRects] = useState<
    Array<{ left: number; top: number; width: number; height: number }>
  >([]);

  const registryRef = useRef(
    new Map<
      Element,
      { getChildren: () => ReactNode; getVariant?: () => ContextMenuVariant }
    >(),
  );

  const lastRightClickTargetRef = useRef<Element | null>(null);
  const rightClickSelectionRef = useRef('');
  const rightClickRangeRef = useRef<Range | null>(null);
  const inputSelectionRef = useRef<{
    target: HTMLInputElement | HTMLTextAreaElement;
    start: number;
    end: number;
    value: string;
  } | null>(null);

  // Capture the right-clicked element before the context menu opens.
  // Use pointerdown (button === 2) instead of contextmenu so the target is
  // always recorded before any contextmenu listener (including Radix's) fires.
  useEffect(() => {
    const handler = (e: PointerEvent) => {
      if (e.button === 2) {
        lastRightClickTargetRef.current =
          e.target instanceof Element ? e.target : null;
        const selection = window.getSelection();
        rightClickSelectionRef.current = selection?.toString() ?? '';
        rightClickRangeRef.current =
          selection && selection.rangeCount > 0
            ? selection.getRangeAt(0).cloneRange()
            : null;
      }
    };
    const contextHandler = (event: MouseEvent) => {
      const target = event.target instanceof Element ? event.target : null;
      if (lastRightClickTargetRef.current !== target) {
        const selection = window.getSelection();
        rightClickSelectionRef.current = selection?.toString() ?? '';
        rightClickRangeRef.current =
          selection && selection.rangeCount > 0
            ? selection.getRangeAt(0).cloneRange()
            : null;
      }
      lastRightClickTargetRef.current = target;
    };
    document.addEventListener('pointerdown', handler, true);
    document.addEventListener('contextmenu', contextHandler, true);
    return () => {
      document.removeEventListener('pointerdown', handler, true);
      document.removeEventListener('contextmenu', contextHandler, true);
    };
  }, []);

  useEffect(() => {
    if (!open || !rightClickRangeRef.current) {
      return;
    }

    const updateSelectionRects = () => {
      const range = rightClickRangeRef.current;
      if (!range) {
        return;
      }

      const textNodes: Text[] = [];
      if (range.commonAncestorContainer.nodeType === Node.TEXT_NODE) {
        textNodes.push(range.commonAncestorContainer as Text);
      } else {
        const walker = document.createTreeWalker(
          range.commonAncestorContainer,
          NodeFilter.SHOW_TEXT,
        );
        let node = walker.nextNode();
        while (node) {
          textNodes.push(node as Text);
          node = walker.nextNode();
        }
      }

      const rects: Array<{
        left: number;
        top: number;
        width: number;
        height: number;
      }> = [];

      for (const node of textNodes) {
        if (!range.intersectsNode(node)) {
          continue;
        }

        const nodeRange = document.createRange();
        const start = range.startContainer === node ? range.startOffset : 0;
        const end =
          range.endContainer === node
            ? range.endOffset
            : (node.textContent?.length ?? 0);
        if (start >= end) {
          continue;
        }

        nodeRange.setStart(node, start);
        nodeRange.setEnd(node, end);
        rects.push(
          ...Array.from(
            nodeRange.getClientRects(),
            ({ left, top, width, height }) => ({ left, top, width, height }),
          ),
        );
      }

      setSelectionRects(rects);
    };

    updateSelectionRects();

    window.addEventListener('resize', updateSelectionRects);
    window.addEventListener('scroll', updateSelectionRects, true);

    return () => {
      window.removeEventListener('resize', updateSelectionRects);
      window.removeEventListener('scroll', updateSelectionRects, true);
    };
  }, [open]);

  const registerElement = useCallback(
    (
      el: Element,
      getChildren: () => ReactNode,
      getVariant?: () => ContextMenuVariant,
    ) => {
      registryRef.current.set(el, { getChildren, getVariant });
    },
    [],
  );

  const unregisterElement = useCallback((el: Element) => {
    registryRef.current.delete(el);
  }, []);

  const handleOpenChange = useCallback((nextOpen: boolean) => {
    setOpen(nextOpen);

    if (!nextOpen) {
      rightClickSelectionRef.current = '';
      rightClickRangeRef.current = null;
      lastRightClickTargetRef.current = null;
      inputSelectionRef.current = null;
      setSelectionRects([]);
      return;
    }

    const selection = window.getSelection();
    const clicked = lastRightClickTargetRef.current;
    const active = editableTarget(clicked);
    const input = textControl(active);
    inputSelectionRef.current =
      input && input.selectionStart !== null && input.selectionEnd !== null
        ? {
            target: input,
            start: input.selectionStart,
            end: input.selectionEnd,
            value: input.value,
          }
        : null;
    const inputSelection = inputSelectionRef.current;
    const selectedText = inputSelection
      ? input instanceof HTMLInputElement && input.type === 'password'
        ? ''
        : inputSelection.value.slice(inputSelection.start, inputSelection.end)
      : selection?.toString() || rightClickSelectionRef.current;
    rightClickSelectionRef.current = selectedText;
    setHasSelection(selectedText.length > 0);
    setEditable(isEditable(active));
    targetRef.current = active;
    if (input) rightClickRangeRef.current = null;

    // Traverse up the DOM from the right-clicked element to find registered children.
    let el: Element | null = lastRightClickTargetRef.current;
    let found: ReactNode = null;
    let variant: ContextMenuVariant;
    while (el) {
      const registered = registryRef.current.get(el);
      if (registered) {
        found = registered.getChildren();
        variant = registered.getVariant?.();
        break;
      }
      el = el.parentElement;
    }
    setCustomChildren(found);
    setCustomVariant(variant);
  }, []);

  const handleCopy = useCallback(async () => {
    const text = rightClickSelectionRef.current;

    if (!text) {
      return;
    }

    await writeClipboardText(text);
  }, []);

  const handleCut = useCallback(async () => {
    const selection = window.getSelection();
    const text = rightClickSelectionRef.current;
    const range = rightClickRangeRef.current;

    if (!text || !editable) {
      return;
    }

    const el = targetRef.current;
    const capturedInput = inputSelectionRef.current;
    await writeClipboardText(text);
    if (!el?.isConnected || !isEditable(el)) return;

    if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) {
      if (
        !capturedInput ||
        capturedInput.target !== el ||
        capturedInput.value !== el.value
      ) {
        return;
      }
      const { start, end, value: currentValue } = capturedInput;

      const nativeInputValueSetter = Object.getOwnPropertyDescriptor(
        el instanceof HTMLTextAreaElement
          ? HTMLTextAreaElement.prototype
          : HTMLInputElement.prototype,
        'value',
      )?.set;

      nativeInputValueSetter?.call(
        el,
        currentValue.slice(0, start) + currentValue.slice(end),
      );

      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.setSelectionRange(start, start);
      return;
    }

    if (
      el instanceof HTMLElement &&
      el.isContentEditable &&
      range &&
      el.contains(range.commonAncestorContainer)
    ) {
      range.deleteContents();
      range.collapse(true);
      el.dispatchEvent(new Event('input', { bubbles: true }));
      selection?.removeAllRanges();
      selection?.addRange(range);
    }
  }, [editable]);

  const handlePaste = useCallback(async () => {
    try {
      const el = targetRef.current;
      const capturedInput = inputSelectionRef.current;
      const savedRange = rightClickRangeRef.current;
      const text = await readClipboardText();
      if (el?.isConnected && isEditable(el)) {
        if (
          el instanceof HTMLInputElement ||
          el instanceof HTMLTextAreaElement
        ) {
          if (
            !capturedInput ||
            capturedInput.target !== el ||
            capturedInput.value !== el.value
          ) {
            return;
          }
          const { start, end, value: currentValue } = capturedInput;

          const nativeInputValueSetter = Object.getOwnPropertyDescriptor(
            el instanceof HTMLTextAreaElement
              ? HTMLTextAreaElement.prototype
              : HTMLInputElement.prototype,
            'value',
          )?.set;

          nativeInputValueSetter?.call(
            el,
            currentValue.slice(0, start) + text + currentValue.slice(end),
          );

          el.dispatchEvent(new Event('input', { bubbles: true }));

          const newPos = start + text.length;
          el.setSelectionRange(newPos, newPos);
        } else {
          const editableEl = el as HTMLElement;
          editableEl.focus();

          const selection = window.getSelection();
          if (!savedRange && (!selection || selection.rangeCount === 0)) {
            return;
          }

          const range =
            savedRange &&
            editableEl.contains(savedRange.commonAncestorContainer)
              ? savedRange
              : selection?.rangeCount
                ? selection.getRangeAt(0)
                : undefined;
          if (!range || !editableEl.contains(range.commonAncestorContainer)) {
            return;
          }
          range.deleteContents();
          range.insertNode(document.createTextNode(text));
          range.collapse(false);
          selection?.removeAllRanges();
          selection?.addRange(range);
          editableEl.dispatchEvent(new Event('input', { bubbles: true }));
        }
      }
    } catch {
      // Ignore clipboard read failures (e.g. permission denied).
    }
  }, []);

  const launcher = customVariant === 'launcher';

  const itemClassName = launcher ? launcherMenuRowClassName : undefined;

  const registry = useMemo(
    () => ({ registerElement, unregisterElement }),
    [registerElement, unregisterElement],
  );
  const clipboardItems = (
    <>
      <ContextMenuItem
        className={itemClassName}
        disabled={!hasSelection || !editable}
        onSelect={handleCut}
      >
        <ContentCut className="size-4" />
        <span>{m.common_cut()}</span>
        <ContextMenuShortcut>Ctrl+X</ContextMenuShortcut>
      </ContextMenuItem>

      <ContextMenuItem
        className={itemClassName}
        disabled={!hasSelection}
        onSelect={handleCopy}
      >
        <ContentCopy className="size-4" />
        <span>{m.common_copy()}</span>
        <ContextMenuShortcut>Ctrl+C</ContextMenuShortcut>
      </ContextMenuItem>

      <ContextMenuItem
        className={itemClassName}
        disabled={!editable}
        onSelect={handlePaste}
      >
        <ContentPaste className="size-4" />
        <span>{m.common_paste()}</span>
        <ContextMenuShortcut>Ctrl+V</ContextMenuShortcut>
      </ContextMenuItem>
    </>
  );

  return (
    <ContextMenuRegistryContext.Provider value={registry}>
      <ContextMenu open={open} onOpenChange={handleOpenChange}>
        <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>

        <ContextMenuContent variant={customVariant}>
          {customChildren != null && (
            <>
              {customChildren}

              {!launcher && nativeClipboard && <ContextMenuSeparator />}
            </>
          )}

          {nativeClipboard &&
            (launcher ? (
              <LauncherMenuGroup>{clipboardItems}</LauncherMenuGroup>
            ) : (
              clipboardItems
            ))}
        </ContextMenuContent>
      </ContextMenu>
      {selectionRects.length > 0 &&
        createPortal(
          <div
            aria-hidden="true"
            className="pointer-events-none fixed inset-0"
            style={{ zIndex: 49 }}
          >
            {selectionRects.map((rect) => (
              <div
                key={`${rect.left}:${rect.top}:${rect.width}:${rect.height}`}
                className="absolute rounded-[1px]"
                style={{
                  left: rect.left,
                  top: rect.top,
                  width: rect.width,
                  height: rect.height,
                  backgroundColor: 'rgb(59 130 246 / 38%)',
                }}
              />
            ))}
          </div>,
          document.body,
        )}
    </ContextMenuRegistryContext.Provider>
  );
}
