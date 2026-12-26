// The notes editor: Tiptap set up for Potluck, reading and writing Markdown.
// Built into ui/vendor/editor.min.js by `npm run build` in this folder; the
// app loads that file and never the network.
import { Editor } from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";
import { CodeBlock } from "@tiptap/extension-code-block";
import { TaskItem, TaskList } from "@tiptap/extension-list";
import { TableKit } from "@tiptap/extension-table";
import { Placeholder } from "@tiptap/extensions";
import { Markdown } from "@tiptap/markdown";

// A ```mermaid block is shown as its drawing, which the app supplies. The
// text of the block stays in the document, so it is saved unchanged.
const Blocks = (draw) =>
  CodeBlock.extend({
    addNodeView() {
      return ({ node }) => {
        if (node.attrs.language !== "mermaid" || !draw) {
          const pre = document.createElement("pre");
          const code = document.createElement("code");
          pre.appendChild(code);
          return { dom: pre, contentDOM: code };
        }
        const dom = document.createElement("div");
        dom.className = "diagram";
        dom.contentEditable = "false";
        draw(node.textContent, dom);
        return { dom, ignoreMutation: () => true, stopEvent: () => false };
      };
    },
  });

// What the editor writes is correct Markdown but escapes more than it needs
// to, which reads badly in the file, in Copy and to an AI model: R&amp;D,
// file\_name, 2 &lt; 3. This puts back the plain character wherever it cannot
// be taken for formatting. Code is left exactly as it is.
const START = /^[\s>]*(?:(?:[-*+]|\d+[.)])\s+(?:\[[ xX]\]\s+)?)?$/;
function plain(text, before) {
  return text
    .replace(/&(amp|lt|gt);/g, (all, name, at) => {
      const rest = text.slice(at + all.length);
      if (name === "amp") return /^(?:[A-Za-z][A-Za-z0-9]*|#\d+|#[xX][0-9A-Fa-f]+);/.test(rest) ? all : "&";
      if (name === "lt") return /^[A-Za-z\/!?]/.test(rest) ? all : "<";
      // At the start of a line it would begin a quote.
      return START.test(before + text.slice(0, at)) ? all : ">";
    })
    .replace(/([A-Za-z0-9])\\_(?=[A-Za-z0-9])/g, "$1_")
    .replace(/([A-Za-z0-9,;:.)=]\s)\\\*(?=\s|$)/g, "$1*");
}
export function tidy(markdown) {
  const out = [];
  let fence = null;
  for (const line of markdown.split("\n")) {
    const mark = /^\s*(```+|~~~+)/.exec(line);
    if (fence) {
      out.push(line);
      if (mark && mark[1].startsWith(fence) && !line.trim().slice(mark[1].length).trim()) fence = null;
    } else if (mark) {
      fence = mark[1];
      out.push(line);
    } else if (!line.trim()) {
      // One blank line between blocks, none at the start.
      if (out.length && out[out.length - 1] !== "") out.push("");
    } else {
      let before = "";
      out.push(line.split(/(`+[^`]*`+)/).map((part, i) => {
        const text = i % 2 ? part : plain(part, before);
        before += part;
        return text;
      }).join("").trimEnd());
    }
  }
  while (out.length && out[out.length - 1] === "") out.pop();
  return out.length ? out.join("\n") + "\n" : "";
}

/**
 * @param element where the editor goes
 * @param placeholder shown while the notes are empty
 * @param onChange called with the notes as Markdown after each change the user makes
 * @param onState called when the selection or formatting under it changes
 * @param draw (code, element) draws a mermaid diagram into the element
 */
export function create({ element, placeholder, onChange, onState, draw }) {
  let loading = false;
  const editor = new Editor({
    element,
    extensions: [
      StarterKit.configure({ codeBlock: false, link: { openOnClick: false, autolink: false } }),
      Blocks(draw),
      TaskList,
      TaskItem.configure({ nested: true }),
      TableKit.configure({ table: { resizable: false } }),
      Placeholder.configure({ placeholder: () => (typeof placeholder === "function" ? placeholder() : placeholder) }),
      Markdown.configure({ indentation: { style: "space", size: 2 } }),
    ],
    content: "",
    onUpdate: ({ editor }) => { if (!loading && onChange) onChange(tidy(editor.getMarkdown())); },
    onFocus: () => onState && onState(),
    onBlur: () => onState && onState(),
    onTransaction: () => onState && onState(),
  });
  const run = {
    bold: (c) => c.toggleBold(),
    italic: (c) => c.toggleItalic(),
    h1: (c) => c.toggleHeading({ level: 1 }),
    h2: (c) => c.toggleHeading({ level: 2 }),
    h3: (c) => c.toggleHeading({ level: 3 }),
    bullets: (c) => c.toggleBulletList(),
    numbers: (c) => c.toggleOrderedList(),
    tasks: (c) => c.toggleTaskList(),
    quote: (c) => c.toggleBlockquote(),
    undo: (c) => c.undo(),
    redo: (c) => c.redo(),
  };
  const on = {
    bold: () => editor.isActive("bold"),
    italic: () => editor.isActive("italic"),
    h1: () => editor.isActive("heading", { level: 1 }),
    h2: () => editor.isActive("heading", { level: 2 }),
    h3: () => editor.isActive("heading", { level: 3 }),
    bullets: () => editor.isActive("bulletList"),
    numbers: () => editor.isActive("orderedList"),
    tasks: () => editor.isActive("taskList"),
    quote: () => editor.isActive("blockquote"),
  };
  return {
    /** Replaces the notes without counting it as a change by the user. */
    set(markdown) {
      loading = true;
      try { editor.commands.setContent(markdown || "", { contentType: "markdown", emitUpdate: false }); }
      finally { loading = false; }
    },
    get: () => tidy(editor.getMarkdown()),
    editable: (yes) => { if (editor.isEditable !== yes) editor.setEditable(yes, false); },
    focused: () => editor.isFocused,
    focus: (where) => editor.commands.focus(where),
    blur: () => editor.commands.blur(),
    command: (name) => run[name] && run[name](editor.chain().focus()).run(),
    active: (name) => !!(on[name] && on[name]()),
    destroy: () => editor.destroy(),
  };
}
