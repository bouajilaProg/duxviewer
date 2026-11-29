for (const button of document.querySelectorAll("[data-copy-command]")) {
  const command = document.getElementById(button.dataset.copyCommand);
  const status = button.closest(".install-command").querySelector(".copy-status");
  let reset;

  button.hidden = false;
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(command.textContent);
      clearTimeout(reset);
      button.dataset.copied = "";
      button.textContent = "Copied";
      status.dataset.result = "success";
      status.textContent = "Copied to clipboard.";
      reset = setTimeout(() => {
        delete button.dataset.copied;
        button.textContent = "Copy";
        status.textContent = "";
      }, 1600);
    } catch {
      clearTimeout(reset);
      delete button.dataset.copied;
      button.textContent = "Copy";
      delete status.dataset.result;
      const selection = window.getSelection();
      const range = document.createRange();
      range.selectNodeContents(command);
      selection.removeAllRanges();
      selection.addRange(range);
      status.textContent = "Command selected. Use your device’s copy shortcut.";
    }
  });
}
