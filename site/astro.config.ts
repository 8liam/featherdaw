import { defineConfig } from "astro/config";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  site: "https://openstudio.unsurf.sh",
  build: { inlineStylesheets: "always" },
  vite: { plugins: [tailwindcss()] },
});
