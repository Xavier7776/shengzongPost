'use client'
// app/search/SearchClient.tsx
// 全站搜索客户端组件：搜索框 + 分类 Tab + 结果列表
// 增强：关键词高亮、搜索历史、空结果推荐
import { useState, useEffect, useRef, useMemo, type ReactNode } from 'react'
import { useStoredString, notifyStorageChange } from '@/shared/browser-state'
import { useJsonResource } from '@/shared/use-json-resource'
import Link from 'next/link'
import Image from 'next/image'
import { Search, Loader2, FileText, Code2, Image as ImageIcon, X, Clock, TrendingUp } from 'lucide-react'
import { useRouter, useSearchParams } from 'next/navigation'
import { View } from '@/shared/rust/View'
import { web } from '@/shared/rust/web'
import { parseSearchParams } from '@/lib/search'
import type { SearchResponse, SearchType, SearchSort } from '@/lib/search'

const HISTORY_KEY = 'mindstack:search-history'


function HighlightText({ text, keyword }: { text: string; keyword: string }) {
  if (!keyword) return <>{text}</>
  const escaped = keyword.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  return <>{text.split(new RegExp(`(${escaped})`, 'gi')).map((part, i) =>
    i % 2 ? <mark key={i} className="bg-yellow-200 text-gray-900 rounded px-0.5">{part}</mark> : part
  )}</>
}

// 读取搜索历史
function loadHistory(): string[] {
  if (typeof window === 'undefined') return []
  try {
    const raw = localStorage.getItem(HISTORY_KEY)
    if (!raw) return []
    const arr = JSON.parse(raw)
    return web<string[]>('search.history', { items: arr })
  } catch {
    return []
  }
}

// 最近查询置顶，去重和截断与历史展示共用同一规则。
function saveHistory(keyword: string): string[] {
  if (typeof window === 'undefined') return []
  const q = keyword.trim()
  if (!q) return loadHistory()
  try {
    const next = web<string[]>('search.history', { items: loadHistory(), add: q })
    localStorage.setItem(HISTORY_KEY, JSON.stringify(next))
    return next
  } catch {
    return loadHistory()
  }
}

// 删除单条历史,返回新列表
function removeHistoryItem(keyword: string): string[] {
  if (typeof window === 'undefined') return []
  try {
    const next = web<string[]>('search.history', { items: loadHistory(), remove: keyword })
    localStorage.setItem(HISTORY_KEY, JSON.stringify(next))
    return next
  } catch {
    return loadHistory()
  }
}

// 清空历史,返回空列表
function clearHistory(): string[] {
  if (typeof window === 'undefined') return []
  try {
    localStorage.removeItem(HISTORY_KEY)
  } catch {}
  return []
}

// 推荐文章类型(来自 /api/posts/public)
interface RecommendPost {
  slug: string
  title: string
  excerpt: string
  cover_image: string | null
  author_name: string | null
  created_at: string
}

export default function SearchClient() {
  const urlState = useSearchParams().toString()
  return <SearchSession key={urlState} urlState={urlState} />
}

function SearchSession({ urlState }: { urlState: string }) {
  const router = useRouter()
  const searchParams = new URLSearchParams(urlState)
  let state
  let parameterError = ''
  try {
    state = parseSearchParams(new URLSearchParams(urlState))
  } catch (err) {
    parameterError = (err as Error).message
    state = { q: (searchParams.get('q') ?? '').slice(0, 120), type: 'all' as const, sort: 'relevance' as const, page: 1, pageSize: 20 }
  }
  const { q, type: activeType, sort, page } = state
  const [query, setQuery] = useState(q)
  const [data, setData] = useState<SearchResponse | null>(null)
  const [loading, setLoading] = useState(Boolean(q) && !parameterError)
  const [error, setError] = useState(parameterError)
  const [retry, setRetry] = useState(0)
  const inputRef = useRef<HTMLInputElement>(null)
  const debounceRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const controllerRef = useRef<AbortController | null>(null)
  const requestRef = useRef(0)
  const rawHistory = useStoredString(HISTORY_KEY)
  const [historyOverride, setHistory] = useState<string[] | null>(null)
  const history = useMemo(() => {
    if (historyOverride) return historyOverride
    try {
      const items: unknown = JSON.parse(rawHistory || '[]')
      return web<string[]>('search.history', { items: items })
    } catch { return [] }
  }, [rawHistory, historyOverride])
  const [showHistory, setShowHistory] = useState(false)

  useEffect(() => {
    inputRef.current?.focus()
  }, [])

  function cancelPending() {
    if (debounceRef.current) clearTimeout(debounceRef.current)
    controllerRef.current?.abort()
    requestRef.current++
  }

  useEffect(() => {
    if (debounceRef.current) clearTimeout(debounceRef.current)
    if (!q || parameterError) return
    const controller = new AbortController()
    controllerRef.current = controller
    const request = ++requestRef.current
    let active = true
    let timedOut = false
    const timeout = setTimeout(() => { timedOut = true; controller.abort() }, 15000)
    const params = new URLSearchParams(urlState)
    params.set('q', q)
    saveHistory(q)
    notifyStorageChange()
    async function run() {
      try {
        const response = await fetch(`/api/search?${params}`, { signal: controller.signal })
        if (!response.ok) throw new Error('搜索失败，请稍后重试')
        const result: SearchResponse = await response.json()
        if (active && request === requestRef.current && !controller.signal.aborted) setData(result)
      } catch {
        if (active && request === requestRef.current) setError(timedOut ? '搜索超时，请重试' : '搜索失败，请稍后重试')
      } finally {
        clearTimeout(timeout)
        if (active && request === requestRef.current) setLoading(false)
      }
    }
    void run()
    return () => {
      active = false
      controller.abort()
      clearTimeout(timeout)
    }
  }, [urlState, q, parameterError, retry])

  function navigate(value: string, next: { type?: SearchType; sort?: SearchSort; page?: number } = {}, replace = false) {
    cancelPending()
    setQuery(value)
    setShowHistory(false)
    setData(null)
    setError('')
    setLoading(Boolean(value.trim()))
    const params = new URLSearchParams({
      q: value.trim(), type: next.type ?? activeType,
      sort: next.sort ?? sort, page: String(next.page ?? 1),
    })
    const target = value.trim() ? `/search?${params}` : '/search'
    if (target === `/search${urlState ? `?${urlState}` : ''}`) setRetry(n => n + 1)
    // Dispatch even for the current URL to supersede an unfinished navigation.
    if (replace) router.replace(target, { scroll: false })
    else router.push(target, { scroll: false })
  }

  const handleInput = (value: string) => {
    cancelPending()
    setQuery(value)
    setShowHistory(false)
    setData(null)
    setError('')
    setLoading(Boolean(value.trim()))
    debounceRef.current = setTimeout(() => navigate(value, {}, true), 350)
  }
  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter' && !e.nativeEvent.isComposing) navigate(query)
  }
  const handleClear = () => { navigate(''); setShowHistory(true); inputRef.current?.focus() }
  const handleHistoryClick = (item: string) => navigate(item)
  const handleHistoryRemove = (e: React.MouseEvent, item: string) => {
    e.stopPropagation()
    e.preventDefault()
    setHistory(removeHistoryItem(item))
  }
  const handleHistoryClear = (e: React.MouseEvent) => {
    e.stopPropagation()
    e.preventDefault()
    setHistory(clearHistory())
  }
  const handleFocus = () => { if (!query.trim()) setShowHistory(true) }
  const handleBlur = (e: React.FocusEvent<HTMLDivElement>) => {
    if (!e.currentTarget.contains(e.relatedTarget)) setShowHistory(false)
  }

  useEffect(() => {
    return () => {
      if (debounceRef.current) clearTimeout(debounceRef.current)
    }
  }, [])

  const canRecommend = Boolean(data && data.counts.all === 0 && !loading && !error && data.q)
  const { data: recommendationData, loading: loadingRecommendations } = useJsonResource<RecommendPost[]>(
    canRecommend ? '/api/posts/public?limit=4' : null, [], String(retry),
  )
  const recommendations = Array.isArray(recommendationData) ? recommendationData : []

  const results = data?.results ?? []
  const searched = Boolean(q)

  // 当前用于高亮的关键词
  const highlightTerm = data?.q ?? q
  const slots: Record<string, ReactNode> = {
    post: <FileText className="w-3 h-3" />,
    skill: <Code2 className="w-3 h-3" />,
    gallery: <ImageIcon className="w-3 h-3" />,
  }
  const rows = results.map(({ id, url, type, meta, tags, title, excerpt, image }, i) => {
    slots['title' + i] = <HighlightText text={title} keyword={highlightTerm} />
    if (excerpt) slots['excerpt' + i] = <HighlightText text={excerpt} keyword={highlightTerm} />
    if (image) slots['image' + i] = (
      <Image src={image} alt={title} width={64} height={64} unoptimized className="w-full h-full object-cover" />
    )
    return { id, url, type, meta, tags, excerpt: Boolean(excerpt), image: Boolean(image) }
  })

  return (
    <div className="max-w-6xl mx-auto px-6 py-24">
      {/* 标题 */}
      <div className="mb-8">
        <h1 className="text-3xl font-black text-gray-900 tracking-tight mb-2">搜索</h1>
        <p className="text-sm text-gray-500">在博客、Skills、画廊中搜索内容</p>
      </div>

      {/* 搜索框 */}
      <div className="relative mb-6" onBlur={handleBlur}>
        <Search className="absolute left-4 top-1/2 -translate-y-1/2 w-5 h-5 text-gray-400 z-10" />
        <input
          ref={inputRef}
          type="text"
          aria-label="全站搜索关键词"
          maxLength={120}
          value={query}
          onChange={e => handleInput(e.target.value)}
          onKeyDown={handleKeyDown}
          onFocus={handleFocus}
          placeholder="输入关键词…"
          className="w-full pl-12 pr-12 py-4 text-base bg-white border border-gray-200 rounded-2xl focus:outline-none focus:border-blue-500 focus:ring-2 focus:ring-blue-500/20 transition-all"
        />
        {query && (
          <button
            onClick={handleClear}
            className="absolute right-4 top-1/2 -translate-y-1/2 w-6 h-6 flex items-center justify-center rounded-full hover:bg-gray-100 transition-colors z-10"
            aria-label="清空"
          >
            <X className="w-4 h-4 text-gray-400" />
          </button>
        )}

        {/* 搜索历史下拉(仅当输入框有焦点且内容为空时显示) */}
        {showHistory && !query.trim() && history.length > 0 && (
          <div className="absolute top-full left-0 right-0 mt-2 bg-white border border-gray-200 rounded-xl shadow-lg overflow-hidden z-20">
            <div className="flex items-center justify-between px-4 py-2 border-b border-gray-100">
              <span className="flex items-center gap-1.5 text-xs font-bold text-gray-500">
                <Clock className="w-3.5 h-3.5" />
                搜索历史
              </span>
              <button
                onMouseDown={e => e.preventDefault()}
                onClick={handleHistoryClear}
                className="text-xs text-gray-400 hover:text-red-500 transition-colors"
              >
                清除历史
              </button>
            </div>
            <ul className="max-h-80 overflow-y-auto">
              {history.map((item) => (
                <li key={item}>
                  <div
                    className="flex items-center justify-between px-4 py-2.5 hover:bg-gray-50 cursor-pointer group"
                  >
                    <button
                      aria-label={`搜索 ${item}`}
                      onMouseDown={e => e.preventDefault()}
                      onClick={() => handleHistoryClick(item)}
                      className="flex flex-1 min-w-0 items-center gap-2 text-sm text-gray-700 text-left"
                    >
                      <Clock className="w-3.5 h-3.5 text-gray-300 flex-shrink-0" />
                      <span className="truncate">{item}</span>
                    </button>
                    <button
                      onMouseDown={e => e.preventDefault()}
                      onClick={(e) => handleHistoryRemove(e, item)}
                      className="flex-shrink-0 w-6 h-6 flex items-center justify-center rounded-full text-gray-300 hover:text-red-500 hover:bg-red-50 opacity-0 group-hover:opacity-100 focus:opacity-100 transition-all"
                      aria-label="删除该历史"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>

      <View view="ui.search" state={{ searched, error, loading, kind: activeType, total: data?.total, counts: data?.counts }}
        onAction={id => {
          if (id === 'retry') navigate(query)
          else if (searched) navigate(query, { type: id as SearchType })
          else navigate(id)
        }}
        slots={{
          search: <Search className="w-12 h-12 opacity-30" />,
          sort: <select aria-label="搜索排序" value={sort} onChange={e => navigate(query, { sort: e.target.value as SearchSort })} className="border border-gray-200 rounded-lg p-2 bg-white text-gray-700">
              <option value="relevance">相关性优先</option>
              <option value="newest">最新优先</option>
            </select>,
        }} />

      {loading && (
        <div className="flex items-center justify-center py-12 gap-2 text-gray-400">
          <Loader2 className="w-5 h-5 animate-spin" />
          <span className="text-sm">搜索中…</span>
        </div>
      )}

      {/* 结果 */}
      {!loading && searched && !error && data && (
        <>
          {/* 空结果 + 推荐 */}
          {results.length === 0 && (
            <div className="flex flex-col items-center py-10 gap-3 text-gray-400">
              <Search className="w-12 h-12 opacity-30" />
              <p className="text-sm">没有找到与「{query}」相关的内容</p>
              <p className="text-xs text-gray-400">{data.total > 0 ? '当前页没有结果，请返回前一页' : '试试其他关键词或分类'}</p>

              {/* 推荐内容 */}
              {data.counts.all === 0 && <div className="w-full mt-6">
                <div className="flex items-center gap-2 mb-4 justify-center">
                  <TrendingUp className="w-4 h-4 text-gray-400" />
                  <span className="text-sm font-bold text-gray-600">未找到相关结果,试试这些最新内容</span>
                </div>
                {loadingRecommendations ? (
                  <div className="flex items-center justify-center py-8 gap-2 text-gray-400">
                    <Loader2 className="w-4 h-4 animate-spin" />
                    <span className="text-xs">加载推荐中…</span>
                  </div>
                ) : recommendations.length > 0 ? (
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                    {recommendations.map((post) => (
                      <Link
                        key={post.slug}
                        href={`/blog/${post.slug}`}
                        className="group flex items-start gap-3 bg-white border border-gray-100 rounded-xl p-3 hover:border-gray-200 hover:shadow-sm transition-all"
                      >
                        {post.cover_image && (
                          <div className="flex-shrink-0 w-16 h-16 rounded-lg overflow-hidden bg-gray-100">
                            <Image
                              src={post.cover_image}
                              alt={post.title}
                              width={64}
                              height={64}
                              unoptimized
                              className="w-full h-full object-cover"
                            />
                          </div>
                        )}
                        <div className="flex-1 min-w-0">
                          <h4 className="text-sm font-bold text-gray-900 line-clamp-2 group-hover:text-blue-600 transition-colors">
                            {post.title}
                          </h4>
                          {post.excerpt && (
                            <p className="text-xs text-gray-500 line-clamp-2 mt-1">{post.excerpt}</p>
                          )}
                          {post.author_name && (
                            <p className="text-[10px] text-gray-400 mt-1">by {post.author_name}</p>
                          )}
                        </div>
                      </Link>
                    ))}
                  </div>
                ) : (
                  <p className="text-center text-xs text-gray-300 py-4">暂无推荐内容</p>
                )}
              </div>}
            </div>
          )}

          <View view="ui.results" state={{ rows, page, totalPages: data.totalPages }} slots={slots}
            onAction={next => navigate(query, { page: Number(next) })} />
        </>
      )}

    </div>
  )
}
