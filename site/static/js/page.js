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
  // Makes tabs of each `.tabs` group (templates/components/tabs.html). Without a script they stay
  // rows that open. The key is the one that readers' browsers already hold.
  tabs() {
    for(const g of document.querySelectorAll(".tabs")){const k="starlight-synced-tabs__"+g.dataset.sync,p=[...g.children].filter(e=>e.matches("details")),l=document.createElement("div"),b=[];let w="";try{w=localStorage.getItem(k)||""}catch{}l.className="tab-list";l.setAttribute("role","tablist");l.ariaLabel="Choose your system";const show=(i,save)=>{p.forEach((d,j)=>{d.open=i==j;b[j].ariaSelected=String(i==j);b[j].tabIndex=i==j?0:-1});if(save)try{localStorage.setItem(k,b[i].textContent)}catch{}};p.forEach((d,i)=>{const s=d.querySelector("summary"),t=document.createElement("button"),c=document.createElement("div"),n=(g.dataset.sync||"tabs")+"-"+[...document.querySelectorAll(".tabs")].indexOf(g)+"-"+i;t.type="button";t.textContent=s.textContent.trim();t.id="tab-"+n;t.setAttribute("role","tab");t.setAttribute("aria-controls","panel-"+n);c.id="panel-"+n;c.setAttribute("role","tabpanel");c.setAttribute("aria-labelledby",t.id);c.append(...[...d.childNodes].filter(e=>e!=s));d.append(c);s.hidden=!0;t.onclick=()=>show(i,!0);t.onkeydown=e=>{const z=p.length,to={ArrowRight:(i+1)%z,ArrowLeft:(i+z-1)%z,Home:0,End:z-1}[e.key];if(to===undefined)return;e.preventDefault();show(to,!0);b[to].focus()};b.push(t);l.append(t)});g.prepend(l);g.classList.add("is-tabs");show(Math.max(0,b.findIndex(t=>t.textContent==w)))}
  },
};
run[document.currentScript.dataset.run]();
