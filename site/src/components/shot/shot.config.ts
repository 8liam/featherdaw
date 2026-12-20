import type { ImageOutputFormat } from "astro";

export const shot = {
  formats: ["avif"],
  fallbackFormat: "webp",
  widths: [640, 960, 1280, 1696, 2195],
  quality: 82,
} satisfies {
  formats: ImageOutputFormat[];
  fallbackFormat: ImageOutputFormat;
  widths: number[];
  quality: number;
};
