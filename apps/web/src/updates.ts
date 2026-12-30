import text from "../../../CHANGELOG.md?raw";

const page = document.getElementById("updates");

/** Bold, slanted and links are all that our own list uses. */
function write(to: Element, line: string) {
  for (const part of line.split(/(\*\*[^*]+\*\*|\*[^*]+\*|\[[^\]]+\]\([^)]+\))/)) {
    const [, name, address] = /^\[(.+)\]\((.+)\)$/.exec(part) ?? [];
    const kind = part.startsWith("**") ? "b" : part.startsWith("*") ? "i" : null;
    if (address) {
      const link = document.createElement("a");
      link.href = address;
      link.textContent = name ?? "";
      to.append(link);
    } else if (kind) {
      const is = document.createElement(kind);
      is.textContent = part.replace(/^\*+|\*+$/g, "");
      to.append(is);
    } else to.append(part);
  }
}

let list: Element | undefined;
for (const line of page ? text.split("\n") : []) {
  const [, mark = "", rest = ""] = /^(#+ |- | {2}|)(.*)$/.exec(line) ?? [];
  if (!rest) continue;
  if (mark === "  ") {
    // The same in another language, right below.
    list?.lastElementChild?.append(document.createElement("br"));
    write(list?.lastElementChild as Element, rest);
    continue;
  }
  const names: Record<string, string> = { "# ": "h1", "## ": "h2", "- ": "li", "": "p" };
  const one = document.createElement(names[mark] ?? "p");
  write(one, rest);
  if (mark === "- ") {
    if (!list) {
      list = document.createElement("ul");
      page?.append(list);
    }
    list.append(one);
  } else {
    list = undefined;
    page?.append(one);
  }
}
