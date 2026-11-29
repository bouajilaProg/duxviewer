for (const button of document.querySelectorAll("[data-copy-command]")) {
  const command = document.getElementById(button.dataset.copyCommand);
  const status = button.closest(".install-command").querySelector(".copy-status");

  button.hidden = false;
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(command.textContent);
      status.textContent = "Copied. Paste it into your terminal.";
    } catch {
      const selection = window.getSelection();
      const range = document.createRange();
      range.selectNodeContents(command);
      selection.removeAllRanges();
      selection.addRange(range);
      status.textContent = "Command selected. Use your device’s copy shortcut.";
    }
  });
}
