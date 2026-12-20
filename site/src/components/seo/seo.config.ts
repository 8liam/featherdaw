import { brand, repo } from "../nav/nav.config";
import type { SeoContent } from "./seo.types";

export const seo: SeoContent = {
  title: `${brand}: free open-source DAW for Mac, Windows and Linux`,
  description:
    "Make beats and songs from patterns in a free, open-source DAW. Channel rack, piano roll, playlist and mixer, with CLAP, VST3 and AU plugins.",
  image: {
    path: "/og.jpg",
    width: 1200,
    height: 630,
    alt: "openstudio. From patterns to songs. The playlist window in front of snowy mountains.",
  },
  touchIcon: "/apple-touch-icon.png",
};

/** Structured data: tells search engines this is music software, and its name. */
export const structuredData = (url: string) => ({
  "@context": "https://schema.org",
  "@graph": [
    { "@type": "WebSite", "@id": `${url}#site`, name: brand, url },
    {
      "@type": "SoftwareApplication",
      "@id": `${url}#app`,
      name: brand,
      url,
      description: seo.description,
      image: new URL(seo.image.path, url).href,
      applicationCategory: "MultimediaApplication",
      applicationSubCategory: "Digital audio workstation",
      operatingSystem: "macOS, Windows, Linux",
      downloadUrl: `${repo}/releases`,
      license: `${repo}/blob/main/LICENSE`,
      sameAs: [repo],
      offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
    },
  ],
});
