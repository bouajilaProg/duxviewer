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

let collapsed = false;
let jumpTarget;
function syncSidebar() {
  navigation.hidden = !narrowLayout.matches && collapsed;
  const label = navigation.hidden ? "Show sidebar" : "Hide sidebar";
  sidebarToggle.setAttribute("aria-expanded", String(!navigation.hidden));
  sidebarToggle.setAttribute("aria-label", label);
  sidebarToggle.title = label;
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
let selectedByLink;

function selectFragment(hash) {
  const target = document.getElementById(hash.slice(1));
  const headingId = target?.closest("section[aria-labelledby]")?.getAttribute("aria-labelledby");
  selectedByLink = sections.find(section => section.heading === target || section.heading.id === headingId);
  queueSectionUpdate();
}

function resumeScrollTracking() {
  if (!selectedByLink) return;
  selectedByLink = undefined;
  queueSectionUpdate();
}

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
    current = sections.at(-1);
  }
  current = selectedByLink ?? current;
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
window.addEventListener("hashchange", () => selectFragment(location.hash));
window.addEventListener("wheel", resumeScrollTracking, { passive: true });
window.addEventListener("touchmove", resumeScrollTracking, { passive: true });
document.addEventListener("pointerdown", event => {
  if (event.clientX >= document.documentElement.clientWidth) resumeScrollTracking();
});
document.addEventListener("keydown", event => {
  if (event.target.closest("button, input, select, textarea, [contenteditable]")) return;
  if (["ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End", " "].includes(event.key)) {
    resumeScrollTracking();
  }
});
document.addEventListener("click", event => {
  const link = event.target.closest("a[href^='#']");
  if (link && !event.defaultPrevented && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey) {
    selectFragment(link.hash);
  }
});
window.addEventListener("resize", queueSectionUpdate);
outline.hidden = false;
updateHeaderHeight();
selectFragment(location.hash);
