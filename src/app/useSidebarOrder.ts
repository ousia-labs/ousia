import { useCallback, useRef, useState } from 'react';
import { toast } from 'sonner';
import { useTranslation } from 'react-i18next';
import { applySidebarOrder, scopeIds, type SidebarOrder } from '../draft/sidebarOrder';
import { documentService } from '../services/documentService';
import { useDocumentStore } from '../stores/documentStore';

export function useSidebarOrder(refreshDocuments: () => Promise<unknown>) {
  const { t } = useTranslation();
  const saving = useRef(false);
  const [busy, setBusy] = useState(false);
  const save = useCallback(async (order: SidebarOrder) => {
    if (saving.current) throw new Error('A sidebar order is already being saved.');
    const store = useDocumentStore.getState();
    const before = { ids: scopeIds(store.documentList, order.parentId), parentId: order.parentId };
    const next = applySidebarOrder(store.documentList, order);
    if (next === store.documentList) throw new Error('The sidebar list changed.');
    saving.current = true;
    setBusy(true);
    store.setDocumentList(next);
    try {
      await documentService.saveSidebarOrder(order.ids, order.parentId);
    } catch (error) {
      try {
        await refreshDocuments();
      } catch {
        const current = useDocumentStore.getState();
        current.setDocumentList(applySidebarOrder(current.documentList, before));
      }
      toast.error(t('sidebar.orderError'));
      throw error;
    } finally {
      saving.current = false;
      setBusy(false);
    }
  }, [refreshDocuments, t]);
  return { save, busy };
}
