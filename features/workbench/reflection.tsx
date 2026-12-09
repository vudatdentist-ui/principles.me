"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { useI18n } from "@/features/i18n/locale";
import styles from "@/features/practice/studio.module.css";
import { type Entry, JOURNAL_BODY_LIMIT } from "./contracts";
import { dateLabel, useWorkbench } from "./use-workbench";

export function Reflection({ entries }: { entries: Entry[] }) {
  const { locale } = useI18n();
  const { say, busy, error, save, router } = useWorkbench();
  const [editing, setEditing] = useState<Entry | null>(null);
  const [body, setBody] = useState("");
  const [lesson, setLesson] = useState("");
  const [kind, setKind] = useState<Entry["kind"]>("note");
  const [filter, setFilter] = useState<Entry["kind"] | "all">("all");
  const [notice, setNotice] = useState("");
  const tooLong = body.length > JOURNAL_BODY_LIMIT;
  useEffect(() => {
    const draft = sessionStorage.getItem("principles-reflection-draft");
    if (draft) {
      setBody(draft);
      sessionStorage.removeItem("principles-reflection-draft");
    }
  }, []);
  function edit(entry?: Entry) {
    setEditing(entry ?? null);
    setBody(entry?.body ?? "");
    setLesson(entry?.lesson ?? "");
    setKind(entry?.kind ?? "note");
    setNotice("");
    if (entry) window.document.getElementById("journal-body")?.focus();
  }

  return <section className={styles.page}>
    <h1>{say("Phản tư", "Reflection")}</h1>
    <form onSubmit={(event) => {
      event.preventDefault();
      const content = { kind, body, lesson };
      if (!body.trim() || tooLong) return;
      void save(editing
        ? { action: "journal-update", id: editing.id, version: editing.version, ...content }
        : { action: "journal-create", ...content }, () => {
        edit();
        setNotice(say("Đã lưu ghi chép.", "Entry saved."));
      });
    }}>
      <fieldset disabled={busy}>
        <label htmlFor="journal-kind">{say("Loại ghi chép", "Entry type")}</label>
        <select id="journal-kind" value={kind} onChange={(event) => setKind(event.target.value === "error" ? "error" : "note")}>
          <option value="note">{say("Ghi chép hằng ngày", "Daily note")}</option>
          <option value="error">Error Log</option>
        </select>
        <label htmlFor="journal-body">{kind === "error" ? say("Điều gì đã xảy ra?", "What happened?") : say("Bạn muốn ghi lại điều gì hôm nay?", "What do you want to record today?")}</label>
        <textarea id="journal-body" required maxLength={JOURNAL_BODY_LIMIT} rows={5} value={body}
          aria-invalid={tooLong} aria-describedby={tooLong ? "journal-body-limit" : undefined}
          onChange={(event) => setBody(event.target.value)} />
        {tooLong && <p id="journal-body-limit" role="alert">{say(
          "Bản nháp vượt quá 32.000 ký tự. Hãy rút gọn trước khi lưu.",
          "This draft exceeds 32,000 characters. Shorten it before saving.",
        )}</p>}
        {(kind === "error" || lesson) && <>
          <label htmlFor="journal-lesson">{say("Lần sau bạn sẽ thử làm gì khác? (tuỳ chọn)", "What would you try differently next time? (optional)")}</label>
          <textarea id="journal-lesson" maxLength={3000} rows={2} value={lesson} onChange={(event) => setLesson(event.target.value)} />
        </>}
        <div className={styles.actions}>
          <button type="submit" disabled={!body.trim() || tooLong}>{editing ? say("Lưu chỉnh sửa", "Save changes") : say("Lưu ghi chép", "Save entry")}</button>
          {editing && <button type="button" onClick={() => edit()}>{say("Hủy chỉnh sửa", "Cancel edit")}</button>}
        </div>
      </fieldset>
    </form>
    {error && <p role="alert">{error}</p>}
    {notice && <p role="status">{notice}</p>}
    <h2>{say("Ghi chép của tôi", "My journal")}</h2>
    <label htmlFor="journal-filter">{say("Hiển thị", "Show")}</label>
    <select id="journal-filter" value={filter} onChange={(event) => {
      const value = event.target.value;
      setFilter(value === "note" || value === "error" ? value : "all");
    }}>
      <option value="all">{say("Tất cả ghi chép", "All entries")}</option>
      <option value="note">{say("Ghi chép hằng ngày", "Daily notes")}</option>
      <option value="error">Error Log</option>
    </select>
    {entries.filter((entry) => filter === "all" || entry.kind === filter).map((entry) => <article id={entry.id} key={entry.id}>
      <time dateTime={entry.createdAt.toISOString()}>{dateLabel(entry.createdAt, locale)}</time>
      {entry.kind === "error" && " · Error Log"}
      <p className={styles.preserve}>{entry.body}</p>
      {entry.lesson && <p className={styles.preserve}><strong>{say("Lần sau", "Next time")}</strong> · {entry.lesson}</p>}
      <div className={styles.actions}>
        <Link href={`/principles?from=${entry.id}`}>{say("Tạo nguyên tắc", "Create principle")}</Link>
        <button type="button" disabled={busy} onClick={() => {
          sessionStorage.setItem("practice-book-draft", entry.body.slice(0, 2000));
          router.push("/practice");
        }}>{say("Đưa vào Luyện tập", "Take to Practice")}</button>
        <button type="button" disabled={busy} onClick={() => edit(entry)}>{say("Sửa", "Edit")}</button>
        <button type="button" disabled={busy} onClick={() => {
          if (!window.confirm(say("Xóa ghi chép này?", "Delete this entry?"))) return;
          void save({ action: "journal-delete", id: entry.id, version: entry.version }, () => {
            if (editing?.id === entry.id) edit();
            setNotice(say("Đã xóa ghi chép.", "Entry deleted."));
          });
        }}>{say("Xóa", "Delete")}</button>
      </div>
    </article>)}
    {!entries.some((entry) => filter === "all" || entry.kind === filter) && <p>{say("Chưa có ghi chép.", "No entries yet.")}</p>}
  </section>;
}
