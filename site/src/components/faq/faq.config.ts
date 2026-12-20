import type { Question } from "./faq.types";

export const faq = {
  headline: "Before you install",
  questions: [
    {
      question: "What is openstudio?",
      answer:
        "A digital audio workstation (DAW): a desktop app for making beats and songs from patterns. It runs on macOS, Windows and Linux. It is not related to the building energy software of the same name.",
    },
    {
      question: "Is it free?",
      answer:
        "Yes. openstudio is open source under the MIT license, and the included sample packs are CC0 1.0.",
    },
    {
      question: "Will it feel familiar?",
      answer:
        "If you have used a pattern-based DAW, the workflow should. You program patterns, then arrange them in a playlist.",
    },
    {
      question: "Which platform is the most tested?",
      answer:
        "macOS. openstudio was built there, and testing so far is mostly automated. Treat the Windows and Linux builds as the least proven.",
    },
    {
      question: "What can I export?",
      answer:
        "The app exports the finished song to a 16-bit or 24-bit stereo WAV, in the background with a progress bar.",
    },
    {
      question: "What happens if it crashes?",
      answer:
        "An edited project is backed up every 5 minutes, and the last 10 backups are kept. Your own file is never touched. After a crash, openstudio offers to open the latest backup.",
    },
    {
      question: "Can I record into it?",
      answer:
        "Yes. Record notes from a MIDI controller or your computer keyboard into a pattern, or record audio input as a WAV take on the playlist. Pitch bend plays live but is not recorded.",
    },
  ] satisfies Question[],
};
