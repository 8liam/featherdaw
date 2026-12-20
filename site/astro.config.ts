import { defineConfig } from "astro/config";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  site: "https://featherdaw.unsurf.sh",
  build: { inlineStylesheets: "always" },
  vite: { plugins: [tailwindcss()] },
});
