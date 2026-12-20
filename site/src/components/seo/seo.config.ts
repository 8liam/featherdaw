import { brand, repo } from "../nav/nav.config";
import type { PageSeo, SeoContent } from "./seo.types";

export const home: PageSeo = {
  path: "/",
  title: `${brand}: free open-source DAW for Mac, Windows and Linux`,
  description:
    "Make beats and songs from patterns in a free, open-source DAW. Channel rack, piano roll, playlist and mixer, with CLAP, VST3 and AU plugins.",
};

export const seo: SeoContent = {
  image: {
    path: "/og.png",
    width: 1200,
    height: 630,
    alt: "openstudio. From patterns to songs. The free, open-source DAW for macOS, Windows and Linux. A song arranged in the playlist.",
  },
  touchIcon: "/apple-touch-icon.png",
};

/** Structured data: tells search engines this is music software, and its name. */
const homeData = (url: string) => ({
  "@context": "https://schema.org",
  "@graph": [
    { "@type": "WebSite", "@id": `${url}#site`, name: brand, url },
    {
      "@type": "SoftwareApplication",
      "@id": `${url}#app`,
      name: brand,
      url,
      description: home.description,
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

/** Other pages: where they sit under the home page. */
const pageData = (page: PageSeo, url: string, root: string) => ({
  "@context": "https://schema.org",
  "@type": "BreadcrumbList",
  itemListElement: [
    { "@type": "ListItem", position: 1, name: brand, item: root },
    { "@type": "ListItem", position: 2, name: page.title, item: url },
  ],
});

export const structuredData = (page: PageSeo, url: string, root: string) =>
  page.path === home.path ? homeData(url) : pageData(page, url, root);
