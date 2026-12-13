for (const form of document.forms) {
  form.addEventListener("submit", event => {
    if (event.submitter?.hasAttribute("name")) return;
    const button = event.submitter;
    if (!button) return;
    button.dataset.label = button.textContent;
    button.disabled = true;
    button.textContent = "Đang xử lý…";
  });
}
window.addEventListener("pageshow", () => {
  for (const button of document.querySelectorAll("button[data-label]")) {
    button.disabled = false;
    button.textContent = button.dataset.label;
  }
});
for (const input of document.querySelectorAll("[data-search]")) {
  input.addEventListener("input", () => {
    for (const item of document.querySelectorAll("[data-result]")) {
      item.hidden = !item.textContent.toLocaleLowerCase().includes(input.value.toLocaleLowerCase().trim());
    }
  });
}
