import type { ImageMetadata } from "astro";

export interface ShotProps {
  src: ImageMetadata;
  alt: string;
  sizes: string;
  class?: string;
}
