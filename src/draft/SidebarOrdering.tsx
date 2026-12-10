import { createContext, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { DragDropProvider, type DragDropManager } from '@dnd-kit/react';
import { isSortable, useSortable } from '@dnd-kit/react/sortable';
import { defaultCollisionDetection, pointerIntersection, type CollisionDetector } from '@dnd-kit/collision';
import { Accessibility, Cursor, KeyboardSensor, PointerActivationConstraints, PointerSensor, defaultPreset,
  type DragStartEvent, type DragOverEvent, type DragEndEvent } from '@dnd-kit/dom';
import { useTranslation } from 'react-i18next';
import type { DocumentListItem } from '../types/document';
import { applySidebarOrder, movedOrder, sidebarStructure, type SidebarOrder } from './sidebarOrder';

const OrderingContext = createContext({ disabled: false, setMenuOpen: (_open: boolean) => {} });

// Keyboard sorting uses synthetic coordinates; only real pointer drags need
// to exclude collisions caused by the height of an expanded group preview.
const mainItemCollision: CollisionDetector = input => input.dragOperation.activatorEvent?.type === 'keydown'
  ? defaultCollisionDetection(input) : pointerIntersection(input);

const sensors = [
  PointerSensor.configure({
    activatorElements: source => [source.handle?.closest('[data-sort-row]') ?? undefined],
    // The first movement starts dragging; stationary presses keep native clicks.
    activationConstraints: [new PointerActivationConstraints.Distance({ value: 0 })],
    preventActivation: (event, source) => !(event.target instanceof Element)
      || event.target.closest('[data-no-drag]') !== null
      || event.target.closest('[data-sort-row]') !== source.handle?.closest('[data-sort-row]'),
  }),
  KeyboardSensor.configure({
    keyboardCodes: { start: ['Space'], end: ['Space', 'Tab'], cancel: ['Escape'],
      up: ['ArrowUp'], down: ['ArrowDown'], left: [], right: [] },
    preventActivation: (event, source) => !(event.target instanceof Element)
      || event.target !== source.handle,
  }),
];

export function useSortableRow(id: string, index: number, parentId: string | null, label: string) {
  const { disabled } = useContext(OrderingContext);
  const group = parentId === null ? 'ideas' : `branches:${parentId}`;
  return useSortable({
    id: `${group}:${id}`, index, group, type: group, accept: group,
    // Expanded previews must not collide with rows the pointer has not reached.
    collisionDetector: parentId === null ? mainItemCollision : undefined,
    data: { documentId: id, parentId, label }, disabled: { draggable: disabled },
  });
}

export function useOrderMenu() {
  return useContext(OrderingContext);
}

export function SidebarOrdering({ documents, busy, onReorder, onRefresh, children }: {
  documents: DocumentListItem[];
  busy: boolean;
  onReorder: (order: SidebarOrder) => Promise<void>;
  onRefresh: () => Promise<unknown>;
  children: (documents: DocumentListItem[]) => ReactNode;
}) {
  const { t } = useTranslation();
  const [items, setItems] = useState(documents);
  const [saving, setSaving] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const latest = useRef(documents);
  latest.current = documents;
  const active = useRef<string | null>(null);
  const managerRef = useRef<DragDropManager | null>(null);
  const suppressClick = useRef(false);
  const disabled = busy || saving || menuOpen;
  const context = useMemo(() => ({ disabled, setMenuOpen }), [disabled]);

  useEffect(() => {
    if (active.current !== null) {
      if (active.current !== sidebarStructure(documents) || disabled) {
        managerRef.current?.actions.stop({ canceled: true });
        void onRefresh().catch(() => {});
      }
      return;
    }
    if (!saving) setItems(documents);
  }, [documents, disabled, saving, onRefresh]);

  useEffect(() => () => {
    if (active.current !== null) managerRef.current?.actions.stop({ canceled: true });
  }, []);

  const plugins = useMemo(() => [
    ...defaultPreset.plugins,
    Cursor.configure({ cursor: 'grabbing' }),
    Accessibility.configure({
      screenReaderInstructions: { draggable: t('sidebar.orderInstructions') },
      announcements: {
        dragstart: ({ operation: { source } }: DragStartEvent) => t('sidebar.orderPickedUp', { title: source?.data.label }),
        dragover: ({ operation: { source } }: DragOverEvent) => isSortable(source)
          ? t('sidebar.orderMoved', { title: source.data.label, position: source.index + 1 }) : undefined,
        dragend: ({ operation: { source }, canceled }: DragEndEvent) => canceled ? t('sidebar.orderCancelled')
          : t('sidebar.orderDropped', { title: source?.data.label }),
      },
    }),
  ], [t]);

  return (
    <OrderingContext.Provider value={context}>
      <div
        onPointerDownCapture={() => { suppressClick.current = false; }}
        onKeyDownCapture={(event) => {
          if (active.current === null && event.code !== 'Space') suppressClick.current = false;
        }}
        onClickCapture={(event) => {
          if (suppressClick.current) { event.preventDefault(); event.stopPropagation(); }
        }}
      >
        <DragDropProvider
          sensors={sensors}
          plugins={plugins}
          onBeforeDragStart={(event) => { if (disabled) event.preventDefault(); }}
          onDragStart={(_event, manager) => {
            managerRef.current = manager;
            active.current = sidebarStructure(latest.current);
            suppressClick.current = true;
          }}
          onDragEnd={(event) => {
            const unchanged = active.current === sidebarStructure(latest.current);
            active.current = null;
            const { source } = event.operation;
            const order = !event.canceled && !disabled && unchanged && isSortable(source)
              && source.group === source.initialGroup
              ? movedOrder(latest.current, source.data.documentId, source.data.parentId, source.index) : null;
            if (!order) { setItems(latest.current); return; }
            setItems(applySidebarOrder(latest.current, order));
            setSaving(true);
            void onReorder(order).catch(() => {}).finally(() => {
              setSaving(false);
              setItems(latest.current);
            });
          }}
        >
          {children(items)}
        </DragDropProvider>
      </div>
    </OrderingContext.Provider>
  );
}
