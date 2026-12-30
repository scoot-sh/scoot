// What a page needs before it shows. The head loads this file and waits for it, so the tags further
// down, right after what they change, run the copy the browser already holds: no request stands
// between a part of the page and its script. `data-run` says which part runs.
// `var`, as a second `const` of one name in a page is an error.
var run = {
  // The theme switch. In the head, so no page shows in the other theme first. A pick that is also
  // the system's is not kept, so the page goes on following the system.
  theme() {
    const root = document.documentElement, key = "starlight-theme", dark = matchMedia("(prefers-color-scheme: dark)");
    let pick = "";
    try { pick = localStorage.getItem(key) || "" } catch {}
    if (pick != "dark" && pick != "light") pick = "";
    const system = () => dark.matches ? "dark" : "light";
    const show = () => {
      if (pick) root.dataset.theme = pick; else delete root.dataset.theme;
      const button = document.getElementById("theme");
      if (!button) return;
      const next = (pick || system()) == "dark" ? "light" : "dark";
      button.dataset.next = next;
      button.title = button.ariaLabel = `Switch to the ${next} theme`;
      button.parentNode.hidden = false;
    };
    show();
    dark.addEventListener("change", show);
    addEventListener("DOMContentLoaded", () => {
      show();
      document.getElementById("theme").addEventListener("click", (event) => {
        const next = event.currentTarget.dataset.next;
        pick = next == system() ? "" : next;
        try { localStorage.setItem(key, pick) } catch {}
        show();
      });
    });
  },
  // Brings the current page into view in the menu: beside the text, and each time the panel opens.
  menu() {
    const menu = document.getElementById("menu"), list = menu.querySelector("nav"), here = list.querySelector("[aria-current]");
    const below = (part) => part.getBoundingClientRect().top - list.getBoundingClientRect().top;
    const reach = () => { if (here) list.scrollTop += below(here) - list.clientHeight / 3 };
    reach();
    if (!menu.hidePopover) return;
    const open = () => menu.matches(":popover-open"), close = () => { if (open()) menu.hidePopover() };
    menu.addEventListener("toggle", (event) => {
      if (event.target != menu || !open() || !here) return;
      const seen = below(here);
      if (seen > 0 && seen < list.clientHeight * 0.8) return;
      // The panel starts at the name of the app, if the page is in view then.
      const app = here.closest("details");
      if (below(here) - below(app) < list.clientHeight * 0.8) list.scrollTop += below(app); else reach();
    });
    // Search opens from the header instead, the one button that redpen loads it for. So the panel is
    // out of the way of what it finds on this page, and the focus has a place to return to.
    menu.querySelector(".menu-search")?.addEventListener("click", (event) => {
      event.preventDefault();
      close();
      document.querySelector(".search-open").click();
    });
    // Whoever tabs out of the panel is back on the page, and must see it.
    document.addEventListener("focusin", (event) => { if (!event.target.closest("[popover]")) close() });
    // Where the list comes to stand beside the text, no panel stays over it.
    matchMedia("(min-width: 56rem)").addEventListener("change", close);
    // Coming back to this page finds the panel closed.
    addEventListener("pagehide", close);
  },
  // Opens the tab that the reader picked last time, on every page that has one of that name. The key
  // is the one that readers' browsers already hold.
  tabs() {
    const key = "starlight-synced-tabs__distro";
    let pick = "";
    try { pick = localStorage.getItem(key) || "" } catch {}
    for (const tab of document.querySelectorAll(".tab > input")) {
      const name = tab.labels[0].textContent;
      if (name == pick) tab.checked = true;
      tab.addEventListener("change", () => { try { localStorage.setItem(key, name) } catch {} });
    }
  },
};
run[document.currentScript.dataset.run]();
