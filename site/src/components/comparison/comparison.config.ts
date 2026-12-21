import type { FaqProps } from "../faq/faq.types";
import { comparison, mcpGuide, repo } from "../nav/nav.config";
import type { PageSeo } from "../seo/seo.types";
import type { ComparisonRow } from "./comparison.types";

export const page: PageSeo = {
  path: comparison.href,
  title: "Free, open-source FL Studio alternative | FeatherDAW",
  description:
    "FeatherDAW has the channel rack, piano roll, playlist and mixer workflow in a free DAW for Mac, Windows and Linux. See what matches and what is missing.",
};

export const intro = {
  headline: "A free, open-source FL Studio alternative.",
  description:
    "If you think in patterns, FeatherDAW will make sense quickly. It is also alpha software, so this page covers what is missing as well as what feels the same.",
};

export const same = {
  title: "What feels the same",
  intro: "The same four windows, on the same function keys.",
  alt: "The FeatherDAW channel rack with drum, 808 and synth channels and a 32-step kick pattern.",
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
  head: ["", "FeatherDAW", "FL Studio"],
  rows: [
    { topic: "Price", featherdaw: "Free", flStudio: "From $99" },
    {
      topic: "Source code",
      featherdaw: "Open, MIT license",
      flStudio: "Closed, commercial license",
    },
    {
      topic: "Runs on",
      featherdaw: "macOS on Apple Silicon, Windows x64, Linux x64",
      flStudio: "Windows and macOS",
    },
    {
      topic: "Sounds",
      featherdaw: "Built-in synths, sampler and effects, with CC0 sample packs",
      flStudio: "Up to 100+ instruments and effects, depending on the edition",
    },
    {
      topic: "Opens .flp projects",
      featherdaw: "Imports them, with built-in stand-ins for FL plugins",
      flStudio: "Yes",
    },
    { topic: "Stage", featherdaw: "Alpha", flStudio: "Established product" },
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
      title: "Pick FeatherDAW if",
      text: "You want a free pattern-based DAW you can read and change, you use Linux, or you want an AI client to work in your project.",
      link: mcpGuide,
    },
    {
      title: "Stay with FL Studio if",
      text: "You need .flp projects to come across exactly, have deadlines to meet, or depend on its own plugins. Plugin hosting in FeatherDAW is new and only tested on macOS.",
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
      question: "Can FeatherDAW open FL Studio projects?",
      answer:
        "Yes, as a new project. Patterns, notes, the playlist, mixer routing and automation come across. FL plugins become the nearest built-in instrument or effect, and settings carry over for a few of them. A notification lists what did not, and you save the result as an .osp file.",
    },
    {
      question: "Will my plugins work?",
      answer:
        "FeatherDAW loads CLAP and VST3 plugins, plus Audio Units on macOS. Support is new and only tested on macOS. On Windows and Linux most plugins use FeatherDAW's knob editor, because only CLAP plugins with a floating window can open their own.",
    },
    {
      question: "Does it run on Linux?",
      answer:
        "Yes, on x64 with Ubuntu 24.04 or compatible. The Windows and Linux builds are the least proven, because FeatherDAW was built on macOS.",
    },
    {
      question: "Is FeatherDAW connected to Image-Line?",
      answer:
        "No. FeatherDAW is an independent project. FL Studio is a product of Image-Line.",
    },
  ],
};
