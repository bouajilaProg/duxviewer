const contributeVersion = document.querySelector('meta[name="contribute-version"]')?.content;
if (contributeVersion) console.info(`DuxViewer Contribute page v${contributeVersion}`);

const portal = document.querySelector(".developer");
const narrowLayout = matchMedia("(max-width: 52rem)");
const sidebar = document.querySelector("#developer-sidebar");
const sidebarToggle = document.querySelector("#sidebar-toggle");
const drawer = document.querySelector("#developer-drawer");
const drawerToggle = document.querySelector("#drawer-toggle");
const navigation = document.querySelector("#developer-nav");
const outline = document.querySelector(".developer-outline");
const outlineLinks = outline.querySelector(".outline-links");
const header = document.querySelector(".site-header");

const theme = document.querySelector("#developer-theme");
function applyTheme(value) {
  if (value === "light" || value === "dark") portal.dataset.theme = value;
  else delete portal.dataset.theme;
}

try {
  const saved = localStorage.getItem("duxviewer-theme");
  if (saved === "light" || saved === "dark") theme.value = saved;
} catch {
  // The system preference still works if storage is unavailable.
}
applyTheme(theme.value);
theme.addEventListener("change", () => {
  applyTheme(theme.value);
  try {
    localStorage.setItem("duxviewer-theme", theme.value);
  } catch {
    // Keep the current selection for this visit.
  }
});
theme.closest("label").hidden = false;

let collapsed = false;
let jumpTarget;
function syncSidebar() {
  sidebar.hidden = !narrowLayout.matches && collapsed;
  sidebarToggle.setAttribute("aria-expanded", String(!collapsed));
  if (!narrowLayout.matches && drawer.open) drawer.close();
}
sidebarToggle.addEventListener("click", () => {
  collapsed = !collapsed;
  portal.dataset.sidebar = collapsed ? "collapsed" : "expanded";
  syncSidebar();
});
sidebarToggle.hidden = false;
narrowLayout.addEventListener("change", syncSidebar);

if (typeof drawer.showModal === "function") {
  drawerToggle.addEventListener("click", () => {
    jumpTarget = undefined;
    drawer.append(navigation);
    drawer.showModal();
    drawerToggle.setAttribute("aria-expanded", "true");
  });
  drawer.addEventListener("close", () => {
    if (drawer.open) return;
    sidebar.append(navigation);
    drawerToggle.setAttribute("aria-expanded", "false");
    if (jumpTarget) {
      const target = jumpTarget;
      jumpTarget = undefined;
      target.tabIndex = -1;
      target.focus({ preventScroll: true });
    }
  });
  drawer.addEventListener("click", event => {
    if (event.target === drawer) {
      const bounds = drawer.getBoundingClientRect();
      if (event.clientX > bounds.right || event.clientX < bounds.left) drawer.close();
    }
  });
  portal.dataset.drawerReady = "";
  drawerToggle.hidden = false;
}

const sections = Array.from(navigation.querySelectorAll("a[href^='#']")).map(link => ({
  link,
  heading: document.getElementById(link.hash.slice(1)),
}));
navigation.addEventListener("click", event => {
  const anchor = event.target.closest("a");
  if (!anchor || !drawer.open) return;
  jumpTarget = document.getElementById(anchor.hash.slice(1));
  drawer.close();
});

let active;
let outlineGroup;
let frame = 0;
function updateSection() {
  frame = 0;
  const scrollRoot = document.scrollingElement;
  const edge = header.getBoundingClientRect().bottom + 24;
  let current = sections[0];
  for (const section of sections) {
    if (section.heading.getBoundingClientRect().top > edge) break;
    current = section;
  }
  if (scrollRoot.scrollTop + window.innerHeight >= scrollRoot.scrollHeight - 2) {
    const target = sections.find(section => section.link.hash === location.hash);
    const targetTop = target?.heading.getBoundingClientRect().top;
    current = targetTop >= edge && targetTop < window.innerHeight ? target : sections.at(-1);
  }
  if (active === current) return;
  active?.link.removeAttribute("aria-current");
  current.link.setAttribute("aria-current", "location");
  active = current;

  const group = current.link.parentElement;
  if (group !== outlineGroup) {
    outlineLinks.replaceChildren(...Array.from(group.querySelectorAll("a"), link => link.cloneNode(true)));
    outlineGroup = group;
  }
  for (const link of outlineLinks.querySelectorAll("a")) {
    if (link.hash === current.link.hash) link.setAttribute("aria-current", "location");
    else link.removeAttribute("aria-current");
  }
}
function queueSectionUpdate() {
  if (!frame) frame = requestAnimationFrame(updateSection);
}
function updateHeaderHeight() {
  document.documentElement.style.setProperty("--portal-header", `${header.offsetHeight}px`);
  queueSectionUpdate();
}
new ResizeObserver(updateHeaderHeight).observe(header);
window.addEventListener("scroll", queueSectionUpdate, { passive: true });
window.addEventListener("hashchange", queueSectionUpdate);
window.addEventListener("resize", queueSectionUpdate);
outline.hidden = false;
updateHeaderHeight();
