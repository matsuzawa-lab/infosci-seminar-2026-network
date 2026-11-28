// @ts-check
import starlight from "@astrojs/starlight";
import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://matsuzawa-lab.github.io",
  base: "/cores3-mqtt-handson",
  integrations: [
    starlight({
      title: "2026年度情報科学ゼミナール ネットワーク回",
      defaultLocale: "root",
      locales: {
        root: { label: "日本語", lang: "ja" },
      },
      social: [
        {
          icon: "github",
          label: "GitHub",
          href: "https://github.com/matsuzawa-lab/cores3-mqtt-handson",
        },
      ],
      sidebar: [],
    }),
  ],
});
