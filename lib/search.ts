import { web } from '@/shared/rust/web'

export type SearchType = 'all' | 'post' | 'skill' | 'gallery'
export type SearchSort = 'relevance' | 'newest'

export interface SearchQuery {
  q: string
  type: SearchType
  sort: SearchSort
  page: number
  pageSize: number
}

export interface SearchResult {
  type: Exclude<SearchType, 'all'>
  id: string
  title: string
  excerpt: string
  url: string
  image: string | null
  tags: string[]
  meta: string
  created_at: string
}

export interface SearchResponse extends SearchQuery {
  results: SearchResult[]
  total: number
  totalPages: number
  counts: Record<SearchType, number>
}

export function parseSearchParams(params: URLSearchParams): SearchQuery {
  // Read only the first value of each parameter, like URLSearchParams.get.
  const keys = ['q', 'type', 'sort', 'page', 'pageSize', 'limit']
  return web<SearchQuery>('search.parse', Object.fromEntries(keys.map(k => [k, params.get(k)])))
}
