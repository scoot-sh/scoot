// Brings the current page into view in the sidebar, which scrolls on its own on a wide screen.
// Right after the sidebar, so it never shows at the top first.
{const s=document.querySelector(".docs-sidebar"),a=s.querySelector("[aria-current]");if(a&&s.scrollHeight>s.clientHeight)s.scrollTop=a.getBoundingClientRect().top-s.getBoundingClientRect().top-s.clientHeight/3}
