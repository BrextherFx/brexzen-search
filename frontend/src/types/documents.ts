export type DocumentCategory =
  | 'pdf'
  | 'word'
  | 'spreadsheet'
  | 'presentation'
  | 'ebook'
  | 'markdown'
  | 'codeOrData'
  | 'text'
  | 'image'
  | 'unknown';

export interface DocumentBlock {
  kind: 'h1' | 'h2' | 'h3' | 'p' | 'list' | 'table' | 'code' | 'quote' | 'hr' | 'page';
  text?: string;
  html?: string;
  items?: string[];
  rows?: string[][];
}

export interface DocumentSheet {
  name: string;
  headers: string[];
  rows: string[][];
  totalRows: number;
  totalCols: number;
  truncated: boolean;
  formulas?: Record<string, string>;
}

export interface DocumentSlide {
  number: number;
  title: string;
  body: string[];
  notes?: string;
}

export interface ExcelFunctionDef {
  name: string;
  category: string;
  syntax: string;
  summary: string;
  example: string;
}

export interface ExcelEvalResult {
  path: string;
  sheetIndex: number;
  row: number;
  col: number;
  formula: string;
  reqId?: string | null;
  ok: boolean;
  value?: string | null;
  error?: string | null;
}

export interface ParsedDocument {
  path: string;
  fileUrl: string;
  fileName: string;
  extension: string;
  category: DocumentCategory;
  formatLabel: string;
  title: string;
  author?: string | null;
  sizeBytes: number;
  wordCount: number;
  pageOrSheetCount: number;
  blocks: DocumentBlock[];
  sheets: DocumentSheet[];
  slides: DocumentSlide[];
  rawText: string;
  markdownHtml?: string | null;
  warning?: string | null;
}

export interface DocumentEntryState {
  status: 'loading' | 'ready' | 'error';
  doc?: ParsedDocument;
  error?: string;
  updatedAt: number;
}
