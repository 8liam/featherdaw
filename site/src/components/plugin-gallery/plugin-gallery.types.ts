import type { pluginCopy } from "./plugin-gallery.copy";

export type PluginId = keyof typeof pluginCopy;

export interface PluginGroup {
  id: string;
  title: string;
  plugins: readonly PluginId[];
}
