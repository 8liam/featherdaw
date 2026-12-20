export interface PageSeo {
  /** Path on the site, with both slashes. */
  path: string;
  title: string;
  description: string;
  /** Kept out of search results, with no canonical address. */
  hidden?: boolean;
}

export interface SeoContent {
  image: { path: string; width: number; height: number; alt: string };
  touchIcon: string;
}
