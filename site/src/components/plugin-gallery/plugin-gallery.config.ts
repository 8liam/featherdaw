import type { PageSeo } from "../seo/seo.types";
import { pluginCopy } from "./plugin-gallery.copy";
import type { PluginGroup, PluginId } from "./plugin-gallery.types";

const isPluginId = (id: string): id is PluginId => id in pluginCopy;
const ids = Object.keys(pluginCopy).filter(isPluginId);

const instruments: readonly PluginId[] = [
  "prism", "xenology", "stack", "hexfm", "wavetable", "filament", "triosc", "fm",
  "synth", "drawbar", "tines", "bellwood", "strand", "pads", "stepbass", "thump",
  "kick", "drums", "slicer", "atlas", "grain", "sampler", "weave_synth",
];

export const groups: readonly PluginGroup[] = [
  { id: "instruments", title: "Instruments", plugins: instruments },
  {
    id: "effects",
    title: "Effects",
    plugins: ids.filter((id) => !instruments.includes(id)),
  },
];

export const intro = {
  headline: "Every built-in plugin.",
  description: `${ids.length} instruments and effects come with FeatherDAW. Click a picture to see it full size.`,
};

export const page: PageSeo = {
  path: "/plugins/",
  title: "Built-in plugins: FeatherDAW instruments and effects",
  description: `Pictures of all ${ids.length} instruments and effects that come with FeatherDAW, the free, open-source DAW for Mac, Windows and Linux.`,
};

export const picture = {
  widths: [480, 800, 1200],
  sizes: "(max-width: 680px) 88vw, (max-width: 1100px) 43vw, 29vw",
  quality: 82,
};
