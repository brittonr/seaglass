import { defineSpec } from "@antithesishq/bombadil";

const PANIC_TEXT_MARKERS = ["panicked at", "unreachable", "wasm-bindgen", "Oops!"];
const STATUS_TEXT_MARKERS = ["ready", "valid", "invalid", "error", "warning", "running", "success"];
const MENU_LABELS = ["File", "Pipeline", "View", "Help"];
const TAB_LABELS = ["Data Table", "Flow View", "Validation", "Transformations"];
const ADD_NODE_LABELS = ["Add Node", "Add", "+"];
const DELETE_NODE_LABELS = ["Delete", "Remove"];
const TRANSFORM_LABELS = ["APPLY TRANSFORMATION", "Apply Transform", "Transform"];
const UNDO_LABELS = ["Undo", "Redo"];

function bodyText(page: { document: Document }): string {
  return page.document.body?.innerText || "";
}

function clickFirstText(page: { document: Document }, labels: readonly string[]): boolean {
  const elements = Array.from(page.document.querySelectorAll("button, [role='button'], [role='menuitem'], [role='tab'], *"));
  const target = elements.find((element) => {
    const text = element.textContent?.trim();
    return !!text && labels.some((label) => text === label || text.includes(label));
  });
  if (target instanceof HTMLElement) {
    target.click();
    return true;
  }
  return false;
}

function dispatchShortcut(page: { document: Document }, key: string, ctrlKey = false): void {
  page.document.dispatchEvent(new KeyboardEvent("keydown", { key, ctrlKey, bubbles: true }));
}

function selectedNodes(page: { document: Document }): Element[] {
  return Array.from(
    page.document.querySelectorAll(
      '[aria-selected="true"], [data-selected="true"], [class*="selected"], [class*="Selected"]'
    )
  ).filter((element) => element instanceof HTMLElement && element.offsetParent !== null);
}

function statusText(page: { document: Document }): string {
  const status = page.document.querySelector('[role="status"], [data-testid*="status"], [class*="status"], [class*="Status"]');
  return (status?.textContent || bodyText(page)).trim();
}

export default defineSpec({
  properties: {
    "no panics": {
      always: (page) => !PANIC_TEXT_MARKERS.some((marker) => bodyText(page).includes(marker)),
    },

    "title preserved": {
      always: (page) => page.document.title.includes("seaglass"),
    },

    "panels visible": {
      always: (page) => {
        const panels = page.document.querySelectorAll(
          '[class*="panel"], [class*="sidebar"], [class*="Nodes"]'
        );
        return panels.length > 0;
      },
    },

    "menu bar present": {
      always: (page) => {
        const menuItems = page.document.querySelectorAll(
          'div[class*="menu"], button, [role="menubar"]'
        );
        return menuItems.length > 0;
      },
    },

    "no error overlay": {
      always: (page) => !PANIC_TEXT_MARKERS.some((marker) => bodyText(page).includes(marker)),
    },

    "status parseable": {
      always: (page) => {
        const text = statusText(page).toLowerCase();
        if (!text) return true;
        return STATUS_TEXT_MARKERS.some((marker) => text.includes(marker)) || text.length < 2048;
      },
    },

    "selected node consistent": {
      always: (page) => selectedNodes(page).length <= 1,
    },
  },

  actions: {
    "rapid menu switching": (page) => {
      for (const label of MENU_LABELS) {
        clickFirstText(page, [label]);
      }
      dispatchShortcut(page, "Escape");
    },

    "add delete node loop": (page) => {
      clickFirstText(page, ADD_NODE_LABELS);
      clickFirstText(page, ADD_NODE_LABELS);
      clickFirstText(page, DELETE_NODE_LABELS);
      dispatchShortcut(page, "Backspace");
    },

    "repeated transform apply": (page) => {
      clickFirstText(page, TRANSFORM_LABELS);
      clickFirstText(page, TRANSFORM_LABELS);
      dispatchShortcut(page, "Enter");
    },

    "tab panel switching": (page) => {
      for (const label of TAB_LABELS) {
        clickFirstText(page, [label]);
      }
    },

    "undo redo cycle": (page) => {
      clickFirstText(page, UNDO_LABELS);
      dispatchShortcut(page, "z", true);
      dispatchShortcut(page, "y", true);
    },

    "click data table tab": (page) => {
      clickFirstText(page, ["Data Table"]);
    },

    "click flow view tab": (page) => {
      clickFirstText(page, ["Flow View"]);
    },

    "click file menu": (page) => {
      clickFirstText(page, ["File"]);
    },

    "click pipeline menu": (page) => {
      clickFirstText(page, ["Pipeline"]);
    },

    "press escape": (page) => {
      dispatchShortcut(page, "Escape");
    },

    "click apply transformations": (page) => {
      clickFirstText(page, TRANSFORM_LABELS);
    },

    "click apply validations": (page) => {
      clickFirstText(page, ["APPLY VALIDATION", "Apply Validation", "Validation"]);
    },

    "scroll data table": (page) => {
      const table = page.document.querySelector('[class*="table"], [class*="virtual"]');
      if (table instanceof HTMLElement) {
        table.scrollTop += 200;
      }
    },
  },
});
