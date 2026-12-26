/** @type {import('next').NextConfig} */

// 安全响应头：防护点击劫持、MIME 嗅探、XSS、信息泄露等
const securityHeaders = [
  {
    key: 'Content-Security-Policy-Report-Only',
    // Observe removal of eval and mixed-content images before tightening the enforcing policy.
    value: "script-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; object-src 'none'; base-uri 'self'; report-uri /api/security/csp-report",
  },
  // 防止点击劫持：禁止被 iframe 嵌套
  { key: 'X-Frame-Options', value: 'SAMEORIGIN' },
  // 防止 MIME 嗅探：浏览器严格按 Content-Type 解析
  { key: 'X-Content-Type-Options', value: 'nosniff' },
  // 控制 Referrer 信息泄露：只发送 origin 到跨源
  { key: 'Referrer-Policy', value: 'strict-origin-when-cross-origin' },
  // 禁用不必要的浏览器功能（摄像头/麦克风/地理位置等）
  {
    key: 'Permissions-Policy',
    value: 'camera=(), microphone=(), geolocation=(), browsing-topics=()',
  },
  // 阻止 DNS 预取泄露
  { key: 'X-DNS-Prefetch-Control', value: 'off' },
  // HSTS：强制 HTTPS（生产环境生效，1 年 + 预加载）
  {
    key: 'Strict-Transport-Security',
    value: 'max-age=31536000; includeSubDomains; preload',
  },
  // 内容安全策略：限制资源加载源，防 XSS 注入
  // - ws/wss: 允许深度研究动态后端 WebSocket 连接
  // - GitHub avatars、unsplash、cloudinary 等图片源
  // - 'unsafe-inline' 样式：Next.js 内联样式需要
  {
    key: 'Content-Security-Policy',
    value: [
      "default-src 'self'",
      "script-src 'self' 'unsafe-inline' 'unsafe-eval'",
      "style-src 'self' 'unsafe-inline' https://fonts.googleapis.com",
      "img-src 'self' data: blob: https: http:",
      "font-src 'self' data: https://fonts.gstatic.com",
      "connect-src 'self' ws: wss: https:",
      "media-src 'self' https:",
      "object-src 'none'",
      "base-uri 'self'",
      "form-action 'self'",
      "frame-ancestors 'self'",
    ].join('; '),
  },
]

const nextConfig = {
  // 本地阅读预览不遮挡目录进度；编译错误仍在终端和浏览器控制台报告。
  devIndicators: false,
  // 移除 X-Powered-By: Next.js 响应头，避免暴露技术栈
  poweredByHeader: false,
  // 隐藏版本信息
  productionBrowserSourceMaps: false,
  images: {
    // GitHub Raw 图片使用 Next 内置优化；历史图片来源继续可读。
    // 本机代理可能将公网域名解析为保留 IP，开发时直接由浏览器加载，保留服务端 SSRF 防护。
    unoptimized: process.env.NODE_ENV === 'development' && Boolean(process.env.HTTPS_PROXY || process.env.HTTP_PROXY),
    // 优先输出 AVIF/WebP，体积更小、加载更快
    formats: ['image/avif', 'image/webp'],
    remotePatterns: [
      {
        protocol: 'https',
        hostname: 'images.unsplash.com',
      },
      {
        protocol: 'https',
        hostname: 'res.cloudinary.com',
      },
      {
        protocol: 'https',
        hostname: 'raw.githubusercontent.com',
      },
      {
        protocol: 'https',
        hostname: 'user-images.githubusercontent.com',
      },
      {
        protocol: 'https',
        hostname: 'avatars.githubusercontent.com',
      },
      {
        protocol: 'https',
        hostname: 'test.fukit.cn',
      },
    ],
  },
  async redirects() {
    return [
      { source: '/study/questions/experiments', destination: '/study?view=experiments', permanent: false },
      { source: '/study/questions', destination: '/study?view=bank', permanent: false },
    ]
  },
  async rewrites() {
    // Only full browser navigations need the standalone document. Next's RSC
    // requests and development continue to use the shared workspace page.
    if (process.env.NODE_ENV !== 'production') return []
    return {
      beforeFiles: [{
        source: '/notes',
        has: [{ type: 'header', key: 'sec-fetch-dest', value: 'document' }],
        missing: [{ type: 'header', key: 'rsc' }],
        destination: '/notes-app/index.html',
      }],
      afterFiles: [],
      fallback: [],
    }
  },
  async headers() {
    return [
      {
        source: '/notes-app/assets/:path*',
        headers: [{ key: 'Cache-Control', value: 'public, max-age=31536000, immutable' }],
      },
      {
        source: '/:section(admin|study|dashboard|profile|notifications|login|register|verify)/:path*',
        headers: [{ key: 'X-Robots-Tag', value: 'noindex, nofollow' }],
      },
      {
        // 对所有路由应用安全头
        source: '/:path*',
        headers: securityHeaders,
      },
    ]
  },
}

module.exports = nextConfig
