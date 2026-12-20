import type { FaqProps } from "../faq/faq.types";
import { comparison, mcpGuide, repo } from "../nav/nav.config";
import type { PageSeo } from "../seo/seo.types";
import type { ComparisonRow } from "./comparison.types";

export const page: PageSeo = {
  path: comparison.href,
  title: "Free, open-source FL Studio alternative | openstudio",
  description:
    "openstudio has the channel rack, piano roll, playlist and mixer workflow in a free DAW for Mac, Windows and Linux. See what matches and what is missing.",
};

export const intro = {
  headline: "A free, open-source FL Studio alternative.",
  description:
    "If you think in patterns, openstudio will make sense quickly. It is also alpha software, so this page covers what is missing as well as what feels the same.",
};

export const same = {
  title: "What feels the same",
  intro: "The same four windows, on the same function keys.",
  alt: "The openstudio channel rack with drum, 808 and synth channels and a 32-step kick pattern.",
  windows: [
    {
      title: "Playlist",
      key: "F5",
      text: "Arrange pattern, audio and automation clips. Slice, mute and duplicate them.",
    },
    {
      title: "Channel rack",
      key: "F6",
      text: "Click steps on, right-click to erase. Each channel has its own pan, volume and mixer track.",
    },
    {
      title: "Piano roll",
      key: "F7",
      text: "Draw, paint, slice and mute notes, with a velocity lane underneath.",
    },
    {
      title: "Mixer",
      key: "F9",
      text: "A master and 32 inserts, with 10 effect slots each.",
    },
  ],
};

/** FL Studio facts come from the two Image-Line pages in `sources`. */
export const table = {
  title: "Side by side",
  head: ["", "openstudio", "FL Studio"],
  rows: [
    { topic: "Price", openstudio: "Free", flStudio: "From $99" },
    {
      topic: "Source code",
      openstudio: "Open, MIT license",
      flStudio: "Closed, commercial license",
    },
    {
      topic: "Runs on",
      openstudio: "macOS on Apple Silicon, Windows x64, Linux x64",
      flStudio: "Windows and macOS",
    },
    {
      topic: "Sounds",
      openstudio: "Built-in synths, sampler and effects, with CC0 sample packs",
      flStudio: "Up to 100+ instruments and effects, depending on the edition",
    },
    {
      topic: "Opens .flp projects",
      openstudio: "No",
      flStudio: "Yes",
    },
    { topic: "Stage", openstudio: "Alpha", flStudio: "Established product" },
  ] satisfies ComparisonRow[],
  checked: "FL Studio details checked in December 2026:",
  sources: [
    { label: "pricing", href: "https://www.image-line.com/fl-studio/pricing" },
    {
      label: "system requirements",
      href: "https://www.image-line.com/fl-studio/download",
    },
  ],
};

export const choose = {
  title: "Which one to pick",
  items: [
    {
      title: "Pick openstudio if",
      text: "You want a free pattern-based DAW you can read and change, you use Linux, or you want an AI client to work in your project.",
      link: mcpGuide,
    },
    {
      title: "Stay with FL Studio if",
      text: "You have .flp projects to open, deadlines to meet, or you depend on its own plugins. Plugin hosting in openstudio is new and only tested on macOS.",
      link: {
        label: "Known limitations",
        href: repo + "#known-limitations",
      },
    },
  ],
};

export const questions: FaqProps = {
  headline: "Before you switch",
  questions: [
    {
      question: "Can openstudio open FL Studio projects?",
      answer:
        "No. It has its own .osp project files. You can move audio and MIDI files across.",
    },
    {
      question: "Will my plugins work?",
      answer:
        "openstudio loads CLAP and VST3 plugins, plus Audio Units on macOS. Support is new and only tested on macOS. On Windows and Linux most plugins use openstudio's knob editor, because only CLAP plugins with a floating window can open their own.",
    },
    {
      question: "Does it run on Linux?",
      answer:
        "Yes, on x64 with Ubuntu 24.04 or compatible. The Windows and Linux builds are the least proven, because openstudio was built on macOS.",
    },
    {
      question: "Is openstudio connected to Image-Line?",
      answer:
        "No. openstudio is an independent project. FL Studio is a product of Image-Line.",
    },
  ],
};
