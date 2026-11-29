// @ts-check
import { satteri } from "@astrojs/markdown-satteri";
import starlight from "@astrojs/starlight";
import mermaid from "astro-mermaid";
import { defineConfig } from "astro/config";
import { glossaryPlugin } from "./src/plugins/glossary.mjs";

const base = "/infosci-seminar-2026-network";

export default defineConfig({
  site: "https://matsuzawa-lab.github.io",
  base,
  markdown: {
    processor: satteri({ hastPlugins: [glossaryPlugin({ base })] }),
  },
  integrations: [
    mermaid({ autoTheme: true, mermaidConfig: { fontFamily: '"IBM Plex Sans JP", sans-serif', packet: { bitWidth: 20 } } }),
    starlight({
      title: "2026年度情報科学ゼミナール ネットワーク回",
      customCss: [
        "@fontsource/ibm-plex-sans-jp/400.css",
        "@fontsource/ibm-plex-sans-jp/600.css",
        "@fontsource/ibm-plex-sans-jp/700.css",
        "./src/styles/fonts.css",
        "./src/styles/glossary.css",
      ],
      defaultLocale: "root",
      locales: {
        root: { label: "日本語", lang: "ja" },
      },
      social: [
        {
          icon: "github",
          label: "GitHub",
          href: "https://github.com/matsuzawa-lab/infosci-seminar-2026-network",
        },
      ],
      sidebar: [
        { label: "事前準備", items: [{ autogenerate: { directory: "preparation" } }] },
        { label: "ハンズオン", items: [{ autogenerate: { directory: "handson" } }] },
        { label: "リファレンス", items: [{ autogenerate: { directory: "reference" } }] },
      ],
    }),
  ],
  vite: {
    server: {
      fs: { allow: [".."] },
    },
  },
});
