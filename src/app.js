// Keep native history, focus, modified clicks and form navigation.
document.querySelector('header')?.addEventListener('click', event => {
  const link = event.target.closest('a[href]');
  if (!link || event.defaultPrevented || event.button !== 0 ||
      event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  link.classList.add('pending');
  setTimeout(() => link.classList.remove('pending'), 4000);
});
window.addEventListener('pageshow', () => {
  document.querySelectorAll('header a.pending').forEach(link => link.classList.remove('pending'));
});
for (const form of document.forms) {
  form.addEventListener("submit", event => {
    const button = event.submitter;
    if (!button || button.hasAttribute("name") && !("busy" in button.dataset)) return;
    // Wait until the browser has read the form, or the button's own value is lost.
    setTimeout(() => {
      button.dataset.label = button.textContent;
      button.disabled = true;
      button.textContent = document.documentElement.lang === "en" ? "Working…" : "Đang xử lý…";
    });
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
for (const button of document.querySelectorAll('[data-language]')) {
  button.addEventListener('click', () => {
    const lang = document.documentElement.lang === 'en' ? 'vi' : 'en';
    document.cookie = 'lang=' + lang + '; Path=/; Max-Age=31536000; SameSite=Lax' +
      (location.protocol === 'https:' ? '; Secure' : '');
    const route = location.pathname;
    if (route.startsWith('/api/')) {
      button.textContent = lang === 'en' ? 'English on next page' : 'Tiếng Việt ở trang tiếp theo';
      return;
    }
    location.replace(location.href);
  });
}

// Deliberately limit suggestions to the text the person is editing.
const en = document.documentElement.lang === 'en';
for (const form of document.forms) {
  const intent = form.elements.op?.value || form.elements.action?.value;
  if (!['goal','problem','diagnose','design','principle','pattern'].includes(intent)) continue;
  const field = form.elements.namedItem(intent === 'principle' ? 'title' : 'body');
  if (!field) continue;
  const ask = document.createElement('button');
  ask.type = 'button';
  ask.className = 'secondary';
  ask.textContent = en ? 'Ask AI about this draft' : 'Nhờ AI góp ý bản nháp';
  const output = document.createElement('div');
  output.setAttribute('aria-live', 'polite');
  output.hidden = true;
  field.parentElement.after(ask, output);
  ask.addEventListener('click', async () => {
    const draft = field.value;
    output.hidden = false;
    if (!draft.trim()) {
      output.textContent = en ? 'Write a draft first.' : 'Hãy nhập bản nháp trước.';
      field.focus();
      return;
    }
    ask.disabled = true;
    output.textContent = en ? 'Thinking…' : 'Đang đọc bản nháp…';
    try {
      const result = await fetch('/api/assist', {method: 'POST', body: new URLSearchParams({intent, context: draft})});
      if (!result.ok) throw Error();
      const {proposal} = await result.json();
      const text = document.createElement('blockquote');
      text.textContent = proposal;
      const accept = document.createElement('button');
      accept.type = 'button';
      accept.textContent = en ? 'Use suggestion' : 'Dùng gợi ý';
      accept.onclick = () => {
        if (field.value !== draft) return;
        field.value = proposal;
        output.hidden = true;
        field.focus();
      };
      field.addEventListener('input', () => { output.hidden = true; }, {once:true});
      output.replaceChildren(text, accept);
      if (field.value !== draft) output.hidden = true;
    } catch {
      output.textContent = en ? 'No suggestion available. Your draft is unchanged.' : 'Chưa lấy được gợi ý. Bản nháp vẫn được giữ nguyên.';
    } finally { ask.disabled = false; }
  });
}

// Enhance only references validated by the server after the stream completes.
const answer = document.querySelector('p.answer');
const sources = new Map(Array.from(document.querySelectorAll('.sources details[data-citation]'),
  source => [source.dataset.citation, source]));
if (answer && sources.size) {
  const fragment = document.createDocumentFragment();
  for (const part of answer.textContent.split(/(\[[0-9]+\])/g)) {
    const source = sources.get(part);
    if (!source) {
      fragment.append(part);
      continue;
    }
    const link = document.createElement('button');
    link.type = 'button';
    source.id = `source-${Number(part.slice(1, -1))}`;
    link.dataset.sourceId = source.id;
    link.textContent = part;
    link.title = source.querySelector('summary').textContent;
    link.setAttribute('aria-label', link.title);
    link.addEventListener('click', () => {
      const target = document.getElementById(link.dataset.sourceId);
      if (!target) return;
      target.open = true;
      target.querySelector('summary').focus({preventScroll:true});
      target.scrollIntoView({block:'start'});
    });
    fragment.append(link);
  }
  answer.replaceChildren(fragment);
}
