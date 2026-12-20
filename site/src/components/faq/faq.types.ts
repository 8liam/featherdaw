export interface FaqProps {
  headline: string;
  questions: Question[];
}

export interface Question {
  question: string;
  answer: string;
}
