const setup = document.querySelector("[data-distro-setup]");

if (setup) {
  const tabList = setup.querySelector(".distro-tabs");
  const tabs = Array.from(tabList.querySelectorAll("button"));
  const panels = tabs.map(tab => document.getElementById(tab.getAttribute("aria-controls")));

  function selectTab(selected) {
    tabs.forEach((tab, index) => {
      const active = tab === selected;
      tab.setAttribute("aria-selected", String(active));
      tab.tabIndex = active ? 0 : -1;
      panels[index].hidden = !active;
    });
  }

  tabList.setAttribute("role", "tablist");
  tabs.forEach((tab, index) => {
    tab.setAttribute("role", "tab");
    panels[index].setAttribute("role", "tabpanel");
    tab.addEventListener("click", () => selectTab(tab));
    tab.addEventListener("keydown", event => {
      let next;
      switch (event.key) {
        case "ArrowLeft": next = (index + tabs.length - 1) % tabs.length; break;
        case "ArrowRight": next = (index + 1) % tabs.length; break;
        case "Home": next = 0; break;
        case "End": next = tabs.length - 1; break;
        default: return;
      }
      event.preventDefault();
      selectTab(tabs[next]);
      tabs[next].focus();
    });
  });

  selectTab(document.getElementById("tab-debian"));
  tabList.hidden = false;
}
