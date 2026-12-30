// What a page needs before it shows. The head loads this file and waits for it, so the tags further
// down, right after what they change, run the copy the browser already holds: no request stands
// between a part of the page and its script. `data-run` says which part runs.
// `var`, as a second `const` of one name in a page is an error.
var run = {
  // The theme picker. In the head, so no page shows in the other theme first.
  theme() {
    (()=>{const r=document.documentElement,k="starlight-theme";let t="";try{t=localStorage.getItem(k)||""}catch{}const f=()=>{if(t=="dark"||t=="light")r.dataset.theme=t;else delete r.dataset.theme};f();addEventListener("DOMContentLoaded",()=>{const s=document.getElementById("theme");s.value=r.dataset.theme||"auto";s.parentNode.hidden=!1;s.addEventListener("change",()=>{t=s.value;f();try{localStorage.setItem(k,t=="auto"?"":t)}catch{}})})})()
  },
  // Brings the current page into view in the sidebar, which scrolls on its own on a wide screen.
  sidebar() {
    {const s=document.querySelector(".docs-sidebar"),a=s.querySelector("[aria-current]");if(a&&s.scrollHeight>s.clientHeight)s.scrollTop=a.getBoundingClientRect().top-s.getBoundingClientRect().top-s.clientHeight/3}
  },
  // Makes tabs of each `.tabs` group (templates/components/tabs.html). Without a script they stay
  // rows that open. The key is the one that readers' browsers already hold.
  tabs() {
    for(const g of document.querySelectorAll(".tabs")){const k="starlight-synced-tabs__"+g.dataset.sync,p=[...g.children].filter(e=>e.matches("details")),l=document.createElement("div"),b=[];let w="";try{w=localStorage.getItem(k)||""}catch{}l.className="tab-list";l.setAttribute("role","tablist");l.ariaLabel="Choose your system";const show=(i,save)=>{p.forEach((d,j)=>{d.open=i==j;b[j].ariaSelected=String(i==j);b[j].tabIndex=i==j?0:-1});if(save)try{localStorage.setItem(k,b[i].textContent)}catch{}};p.forEach((d,i)=>{const s=d.querySelector("summary"),t=document.createElement("button"),c=document.createElement("div"),n=(g.dataset.sync||"tabs")+"-"+[...document.querySelectorAll(".tabs")].indexOf(g)+"-"+i;t.type="button";t.textContent=s.textContent.trim();t.id="tab-"+n;t.setAttribute("role","tab");t.setAttribute("aria-controls","panel-"+n);c.id="panel-"+n;c.setAttribute("role","tabpanel");c.setAttribute("aria-labelledby",t.id);c.append(...[...d.childNodes].filter(e=>e!=s));d.append(c);s.hidden=!0;t.onclick=()=>show(i,!0);t.onkeydown=e=>{const z=p.length,to={ArrowRight:(i+1)%z,ArrowLeft:(i+z-1)%z,Home:0,End:z-1}[e.key];if(to===undefined)return;e.preventDefault();show(to,!0);b[to].focus()};b.push(t);l.append(t)});g.prepend(l);g.classList.add("is-tabs");show(Math.max(0,b.findIndex(t=>t.textContent==w)))}
  },
};
run[document.currentScript.dataset.run]();
