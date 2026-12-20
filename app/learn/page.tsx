import { redirect } from 'next/navigation'

// Preserve public bookmarks without exposing the private question bank.
export default function RetiredLearnPage() {
  redirect('/blog')
}
