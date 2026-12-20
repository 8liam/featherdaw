import { hero } from "../hero/hero.config";
import { brand } from "../nav/nav.config";
import type { SeoContent } from "./seo.types";

export const seo: SeoContent = {
  title: `${brand} | ${hero.headline}`,
  description: hero.description,
  image: {
    path: "/og.jpg",
    width: 1200,
    height: 630,
    alt: "openstudio. From patterns to songs. The playlist window in front of snowy mountains.",
  },
};
