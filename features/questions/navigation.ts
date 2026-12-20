export const questionPath = '/study/questions'

export function warmQuestionBank() {
  // Load interface code only. Navigation still checks the current session and database role.
  void import('./QuestionBank').catch(() => {})
}
