import type { Question } from '@/features/questions/model'

export const samples: Question[] = Array.from({ length: 8 }, (_, i) => ({
  id: 'test-' + i, q: 'Question ' + i, a: 'Answer ' + i, c: 'Test', project: 'Project',
  fav: false, archived: false, revision: 1, qCount: 0, aCount: 0, mistakes: 0,
}))
