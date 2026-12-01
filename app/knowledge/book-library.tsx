"use client";

import { useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { useI18n } from "@/features/i18n/locale";
import type { LibraryResponse } from "@/features/evidence/library-answer";
import styles from "@/features/practice/studio.module.css";

type Catalog = { books: string[]; canImport: boolean };

function sourceLabel(source: LibraryResponse["references"][number], locale: "vi" | "en") {
  if (source.sourceType === "research_abstract") return locale === "vi" ? "Tóm tắt nghiên cứu" : "Research abstract";
  if (source.sourceType === "live_web") return locale === "vi" ? "Trích đoạn tìm kiếm web" : "Web search snippet";
  return locale === "vi" ? "Sách" : "Book";
}

async function catalog(signal?: AbortSignal): Promise<Catalog> {
  const response = await fetch("/api/library", { signal, cache: "no-store" });
  if (!response.ok) throw new Error("Catalog unavailable");
  return response.json();
}

export function BookLibrary() {
  const { locale } = useI18n();
  const say = (vi: string, en: string) => (locale === "vi" ? vi : en);
  const router = useRouter();
  const [books, setBooks] = useState<Catalog | null>(null);
  const [catalogError, setCatalogError] = useState(false);
  const [query, setQuery] = useState("");
  const [includeExternal, setIncludeExternal] = useState(true);
  const [result, setResult] = useState<LibraryResponse | null>(null);
  const externalSearch = result?.externalSearch;
  const [failed, setFailed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [importing, setImporting] = useState(false);
  const [importStatus, setImportStatus] = useState("");
  useEffect(() => {
    const controller = new AbortController();
    catalog(controller.signal).then(setBooks).catch(() => {
      if (!controller.signal.aborted) setCatalogError(true);
    });
    return () => controller.abort();
  }, []);

  async function ask() {
    setBusy(true);
    setFailed(false);
    setResult(null);
    try {
      const response = await fetch("/api/library", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ query, locale, includeExternal }),
      });
      if (!response.ok) throw new Error();
      setResult(await response.json());
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }

  async function uploadBooks(files: File[]) {
    setImporting(true);
    let indexed = 0;
    const incomplete: string[] = [];
    try {
      for (const file of files) {
        setImportStatus(say("Đang lập chỉ mục ", "Indexing ") + file.name);
        const upload = new FormData();
        upload.set("book", file);
        try {
          const response = await fetch("/api/library/import", { method: "POST", body: upload });
          if (!response.ok) throw new Error();
          indexed += 1;
        } catch {
          incomplete.push(file.name);
        }
      }
      await catalog().then(setBooks).catch(() => setCatalogError(true));
      setImportStatus(say(`Đã lập chỉ mục ${indexed}/${files.length} tệp.`, `${indexed}/${files.length} files indexed.`) +
        (incomplete.length ? " " + say("Có thể thử lại với ", "You can retry ") + incomplete.join(", ") : ""));
    } finally {
      setImporting(false);
    }
  }

  return (
    <section className={styles.page}>
      <h1>{say("Thư viện", "Library")}</h1>
      <form onSubmit={(event) => { event.preventDefault(); if (!busy && query.trim()) void ask(); }}>
        <label htmlFor="search-books">{say("Bạn muốn hỏi cả thư viện điều gì?", "What would you like to ask the library?")}</label>
        <textarea id="search-books" rows={3} maxLength={1000} value={query} onChange={(event) => setQuery(event.target.value)} />
        <label>
          <input type="checkbox" checked={includeExternal} onChange={(event) => setIncludeExternal(event.target.checked)} />
          {" "}{say("Đối chiếu với web và nghiên cứu bên ngoài", "Compare with web and research sources")}
        </label>
        <button type="submit" disabled={busy || !query.trim()}>{busy ? say("Đang đọc các nguồn…", "Reading sources…") : say("Hỏi thư viện", "Ask the library")}</button>
      </form>
      {failed && <p role="alert">{say("Chưa trả lời được. Hãy thử lại.", "Could not answer. Try again.")}</p>}
      {result && <section aria-live="polite">
        <h2>{say("Câu trả lời", "Answer")}</h2>
        {result.answer ? <>
          <p className={styles.readable}>{result.answer.summary}</p>
          {result.answer.points.map((point) => <article key={point.title + "\n" + point.text}>
            <h3>{point.title}</h3>
            <p className={styles.preserve}>{point.text}</p>
            <ul className={styles.citations}>{[...new Set(point.sources)].map((key) => {
              const source = result.references.find((item) => item.key === key);
              return source && <li key={key}><a href={`#source-${key}`}>{source.title}{source.page ? ` · ${say("tr.", "p.")} ${source.page}` : ""}</a>{" "}<small>· {sourceLabel(source, locale)}</small></li>;
            })}</ul>
          </article>)}
          {result.answer.limits && <p><strong>{say("Giới hạn của nguồn", "Limits of the evidence")}</strong> · {result.answer.limits}</p>}
          {result.model && <p><small>{say("Mô hình", "Model")} · {result.model}</small></p>}
          {!!result.answer.points.length && <button type="button" onClick={() => {
            sessionStorage.setItem("principles-reflection-draft", [query.trim(), result.answer?.summary,
              result.references.map((source) => [source.title, source.page, source.url].filter(Boolean).join(" · ")).join("\n")].filter(Boolean).join("\n\n"));
            router.push("/reflection");
          }}>{say("Đưa vào Phản tư", "Take to Reflection")}</button>}
        </> : <p>{say("Chưa tìm thấy nguồn đủ phù hợp để trả lời.", "No relevant sources were found for this question.")}</p>}
        {externalSearch?.web === "skipped" && <p>{say(
          "Lần này hệ thống chưa tạo được từ khóa để tìm nguồn bên ngoài.", "No public search terms were available for this question.",
        )}</p>}
        {externalSearch?.web === "unavailable" && <p>{say("Tìm kiếm web tạm thời gián đoạn.", "Web search is temporarily unavailable.")}</p>}
        {externalSearch?.research === "unavailable" && <p>{say("Tìm kiếm nghiên cứu tạm thời gián đoạn.", "Research search is temporarily unavailable.")}</p>}
        {externalSearch?.web === "no_results" && <p>{say("Không tìm thấy trích đoạn web phù hợp.", "The web search returned no usable snippets.")}</p>}
        {externalSearch?.research === "no_results" && <p>{say("Không tìm thấy bản tóm tắt nghiên cứu phù hợp.", "The research search returned no usable abstracts.")}</p>}
        {!!result.references.length && <section>
          <h2>{say("Nguồn đã dùng", "Sources used")}</h2>
          {result.references.map((source) => <article key={source.key} id={`source-${source.key}`}>
            <strong>{source.url
              ? <a href={source.url} target="_blank" rel="noreferrer">{source.title}</a>
              : source.title}</strong>
            <p><small>{[sourceLabel(source, locale), source.publication,
              source.page ? `${say("trang", "page")} ${source.page}` : null, source.publishedAt,
              source.url ? new URL(source.url).hostname : null].filter(Boolean).join(" · ")}</small></p>
            <blockquote>{source.snippet}</blockquote>
          </article>)}
        </section>}
      </section>}
      <section>
        <h2>{say("Sách trong thư viện", "Library books")}</h2>
        {books?.canImport && <form onSubmit={(event) => {
          event.preventDefault();
          const input = event.currentTarget.elements.namedItem("book");
          if (input instanceof HTMLInputElement && input.files?.length && !importing) void uploadBooks(Array.from(input.files));
        }}>
          <label htmlFor="book-import">{say("Nhập sách vào kho chung", "Import into the shared library")}</label>
          <input id="book-import" aria-describedby="import-format" name="book" type="file" accept=".pdf,.txt,.md" multiple required disabled={importing} />
          <p id="import-format">{say("PDF, TXT hoặc Markdown. Tối đa 20 MB mỗi tệp.", "PDF, TXT or Markdown. Up to 20 MB per file.")}</p>
          <button type="submit" disabled={importing}>{say("Nhập và lập chỉ mục", "Import and index")}</button>
          <p role="status">{importStatus}</p>
        </form>}
        {catalogError ? <p role="status">{say("Chưa tải được danh mục sách.", "Book catalog unavailable.")}</p> :
          books ? <ul>{books.books.map((book) => <li key={book}>{book}</li>)}</ul> : <p>{say("Đang tải…", "Loading…")}</p>}
      </section>
    </section>
  );
}
