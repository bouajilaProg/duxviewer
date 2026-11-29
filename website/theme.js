(() => {
  const key = "duxviewer-theme";
  const root = document.documentElement;
  let dark = false;

  try {
    dark = localStorage.getItem(key) === "dark";
  } catch {
    // Light is the default when preferences are unavailable.
  }

  function applyTheme() {
    root.dataset.theme = dark ? "dark" : "light";
  }

  applyTheme();

  document.addEventListener("DOMContentLoaded", () => {
    const toggle = document.querySelector(".theme-toggle");
    const themeColor = document.querySelector('meta[name="theme-color"]');

    function updateTheme() {
      applyTheme();
      toggle.setAttribute("aria-pressed", String(dark));
      themeColor.content = getComputedStyle(root).backgroundColor;
    }

    toggle.hidden = false;
    updateTheme();
    toggle.addEventListener("click", () => {
      dark = !dark;
      updateTheme();
      try {
        localStorage.setItem(key, dark ? "dark" : "light");
      } catch {
        // Keep the selection for this visit if storage is unavailable.
      }
    });
    window.addEventListener("storage", event => {
      if (event.key !== key && event.key !== null) return;
      dark = event.newValue === "dark";
      updateTheme();
    });
  });
})();
