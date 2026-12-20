import type { PageSeo } from "../seo/seo.types";

export const page: PageSeo = {
  path: "/404/",
  title: "Page not found | openstudio",
  description: "This page does not exist.",
  hidden: true,
};

export const notFound = {
  headline: "Nothing on this track.",
  description: "This page does not exist, or it has moved.",
  home: { label: "Go to the home page", href: "/" },
};
