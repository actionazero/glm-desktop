import { create } from "zustand";

/** Référence de citation (message auto-RAG ou source d'outil) à révéler dans Documents. */
export interface DocumentCitation {
  documentId: string;
  path: string;
  name: string;
  chunkId: string;
  seq: number;
  page: number | null;
  section: string | null;
}

interface DocumentsUiState {
  citation: DocumentCitation | null;
  setCitation: (citation: DocumentCitation) => void;
  clearCitation: () => void;
}

export const useDocumentsStore = create<DocumentsUiState>()((set) => ({
  citation: null,
  setCitation: (citation) => set({ citation }),
  clearCitation: () => set({ citation: null }),
}));
