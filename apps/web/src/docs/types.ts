export type DocCategory =
  | 'Overview'
  | 'Configuration'
  | 'Architecture'
  | 'Reference'
  | 'Integrations';

export interface DocCodeBlock {
  language: string;
  code: string;
  title?: string;
  caption?: string;
  showLineNumbers?: boolean;
}

export interface DocCallout {
  variant: 'tip' | 'important' | 'warning' | 'info';
  title?: string;
  text: string;
}

export interface DocTable {
  headers: string[];
  rows: string[][];
}

export type DocContentBlock =
  | { type: 'paragraph'; text: string }
  | { type: 'subheading'; title: string; id: string }
  | { type: 'code'; language: string; code: string; title?: string; caption?: string; showLineNumbers?: boolean }
  | { type: 'callout'; variant: 'tip' | 'important' | 'warning' | 'info'; title?: string; text: string }
  | { type: 'table'; headers: string[]; rows: string[][] }
  | { type: 'list'; items: string[]; ordered?: boolean };

export interface DocSection {
  id: string;
  title: string;
  description?: string;
  blocks: DocContentBlock[];
  subsections?: DocSection[];
}

export interface DocArticle {
  id: string;
  title: string;
  category: DocCategory;
  categoryOrder: number;
  description: string;
  readTime: string;
  keywords: string[];
  sections: DocSection[];
  previous?: { id: string; title: string };
  next?: { id: string; title: string };
}

export interface SearchResult {
  articleId: string;
  articleTitle: string;
  category: DocCategory;
  sectionId?: string;
  sectionTitle?: string;
  snippet: string;
  score: number;
}
