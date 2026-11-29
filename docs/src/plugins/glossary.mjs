import { readFileSync } from "node:fs";
import { slug } from "github-slugger";

const PREFIX = "glossary:";
const GLOSSARY_FILE = new URL("../content/docs/reference/glossary.md", import.meta.url);

function loadGlossary() {
  const source = readFileSync(GLOSSARY_FILE, "utf8");
  const entries = new Map();
  let term = null;
  let lines = [];
  const flush = () => {
    if (term !== null) {
      entries.set(term, lines.join(""));
    }
  };
  for (const line of source.split("\n")) {
    if (line.startsWith("#")) {
      flush();
      term = line.startsWith("### ") ? line.slice(4).trim() : null;
      lines = [];
    } else if (term !== null && line.trim() !== "") {
      lines.push(line.trim());
    }
  }
  flush();
  return entries;
}

const text = (value) => ({ type: "text", value });

const element = (tagName, properties, children) => ({ type: "element", tagName, properties, children });

function withInlineCode(description) {
  return description
    .split(/(`[^`]+`)/)
    .filter(Boolean)
    .map((part) => (part.startsWith("`") ? element("code", {}, [text(part.slice(1, -1))]) : text(part)));
}

export function glossaryPlugin({ base }) {
  const glossaryPath = `${base.replace(/\/$/, "")}/reference/glossary/`;
  return () => {
    const entries = loadGlossary();
    let count = 0;
    return {
      name: "glossary",
      element: {
        filter: ["a"],
        visit(node, ctx) {
          const href = String(node.properties?.href ?? "");
          if (!href.startsWith(PREFIX)) {
            return;
          }
          const term = decodeURIComponent(href.slice(PREFIX.length));
          const description = entries.get(term);
          if (description === undefined) {
            throw new Error(`用語集に「${term}」がありません: ${ctx.fileURL?.pathname ?? ""}`);
          }
          count += 1;
          const id = `glossary-${count}`;
          ctx.replaceNode(node, [
            element("button", { type: "button", className: ["glossary-term"], popovertarget: id }, [
              text(ctx.textContent(node)),
            ]),
            element("span", { id, popover: "auto", className: ["glossary-popover"] }, [
              element("strong", {}, [text(term)]),
              element("span", {}, withInlineCode(description)),
              element("a", { href: `${glossaryPath}#${slug(term)}` }, [text("用語集で見る")]),
            ]),
          ]);
        },
      },
    };
  };
}
