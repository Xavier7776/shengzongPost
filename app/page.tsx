import { ServerView } from '@/lib/ServerView'
import { Suspense } from 'react'
import { ChevronRight } from 'lucide-react'
import Hero from '@/components/sections/Hero'
import BlogCard from '@/components/sections/BlogCard'
import SkillCard from '@/components/sections/SkillCard'
import SectionHeading from '@/components/ui/SectionHeading'
import HomeViews from '@/features/home/HomeViews'
import { SkeletonCard } from '@/components/ui/Skeleton'
import { getRecentPostCards } from '@/lib/db'
import { getSkills } from '@/lib/db-skills'

export const revalidate = 60 // ISR plus explicit publication-path invalidation.
export const metadata = { alternates: { canonical: '/' } }

function HomeSection({ kind, cards }: { kind: 'blog' | 'skills'; cards?: React.ReactNode[] }) {
  const title = kind === 'blog' ? '最近洞察' : 'SKILL'
  return <ServerView view="ui.section" state={{ kind, title, empty: cards?.length === 0, loading: !cards }}
    slots={{
      heading: <SectionHeading spacing="none">{title}</SectionHeading>,
      arrow: <ChevronRight aria-hidden="true" className="ml-1 size-5 transition-transform group-hover:translate-x-1" />,
      cards: cards ?? Array.from({ length: 4 }, (_, i) => <SkeletonCard key={i} />),
    }} />
}

async function BlogSection() {
  const posts = await getRecentPostCards(4)
  return <HomeSection kind="blog" cards={posts.map((post, index) =>
    <BlogCard key={post.slug} index={index} post={{
      ...post, date: post.created_at.slice(0, 10),
      cover_image: post.cover_image ?? null, author_avatar: post.author_avatar ?? null,
    }} />
  )} />
}

async function SkillsSection() {
  const { skills } = await getSkills({ page: 1, pageSize: 4, sort: 'stars', order: 'desc' })
  return <HomeSection kind="skills" cards={skills.map((skill, index) =>
    <SkillCard key={skill.slug} skill={skill} index={index} />
  )} />
}

export default function HomePage() {
  return <HomeViews>
    <ServerView view="ui.home" state={null} slots={{
      hero: <Hero />,
      arrow: <ChevronRight aria-hidden className="shrink-0" />,
      blog: <Suspense fallback={<HomeSection kind="blog" />}><BlogSection /></Suspense>,
      skills: <Suspense fallback={<HomeSection kind="skills" />}><SkillsSection /></Suspense>,
    }} />
  </HomeViews>
}
