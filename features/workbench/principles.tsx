"use client";

import Link from "next/link";
import { useState } from "react";
import { useI18n } from "@/features/i18n/locale";
import styles from "@/features/practice/studio.module.css";
import type { Decision, Entry, Principle, PrincipleVersion } from "./contracts";
import { dateLabel, useWorkbench } from "./use-workbench";

const stateNames: Record<string, [string, string]> = {
  candidate: ["Đề xuất", "Candidate"],
  testing: ["Đang thử", "Testing"],
  trusted: ["Đang áp dụng", "In use"],
  challenged: ["Cần xem lại", "Under review"],
  revised: ["Đã sửa", "Revised"],
  retired: ["Đã ngừng dùng", "Retired"],
};
const adherenceNames = {
  followed: ["Đã làm theo", "Followed"],
  partly: ["Làm theo một phần", "Partly followed"],
  departed: ["Đã làm khác", "Departed"],
} as const;

function value(data: FormData, key: string) { return String(data.get(key) ?? "").trim(); }

export function Principles({
  principles, versions, decisions, origin,
}: {
  principles: Principle[];
  versions: PrincipleVersion[];
  decisions: Decision[];
  origin: Entry | null;
}) {
  const { locale } = useI18n();
  const { say, busy, error, save, router } = useWorkbench();
  const [editing, setEditing] = useState<Principle | null>(null);
  const [recording, setRecording] = useState<Principle | null>(null);
  const [reviewing, setReviewing] = useState<string | null>(null);
  const [notice, setNotice] = useState("");
  const [usedOrigin, setUsedOrigin] = useState(false);
  const linkedEntry = usedOrigin ? null : origin;
  const label = (state: string) => say(...(stateNames[state] ?? [state, state]));

  function record(principle: Principle) {
    setRecording(principle);
    window.requestAnimationFrame(() => document.getElementById("decision-situation")?.focus());
  }

  return <section className={styles.page}>
    <h1>{say("Nguyên tắc của tôi", "My principles")}</h1>
    <h2>{editing ? say("Xem lại nguyên tắc", "Review principle") : say("Viết nguyên tắc", "Write a principle")}</h2>
    <form key={editing ? editing.id : linkedEntry?.id ?? "new"} onSubmit={(event) => {
      event.preventDefault();
      const form = event.currentTarget;
      const data = new FormData(form);
      const fields = { title: value(data, "title"), description: value(data, "description") };
      if (!fields.title) return;
      if (editing) {
        void save({ action: "principle-edit", id: editing.id, version: editing.version, ...fields }, () => {
          setEditing(null);
          setNotice(say("Đã ghi phiên bản mới.", "New version saved."));
        });
      } else {
        void save({ action: "principle-add", origin: linkedEntry?.id, ...fields }, () => {
          form.reset();
          setUsedOrigin(true);
          if (linkedEntry) router.replace("/principles");
          setNotice(say("Đã lưu nguyên tắc.", "Principle saved."));
        });
      }
    }}>
      <fieldset disabled={busy}>
        {linkedEntry && !editing && <blockquote>{linkedEntry.body}</blockquote>}
        <label htmlFor="principle-title">{say("Tiêu đề nguyên tắc", "Principle title")}</label>
        <input id="principle-title" name="title" maxLength={1500} required defaultValue={editing?.rule ?? linkedEntry?.lesson?.slice(0, 1500)} />
        <label htmlFor="principle-description">{say("Diễn giải (tùy chọn)", "Explanation (optional)")}</label>
        <textarea id="principle-description" name="description" maxLength={3000} rows={3} defaultValue={editing?.rationale ?? ""} />
        <div className={styles.actions}>
          <button type="submit">{editing ? say("Lưu phiên bản", "Save version") : say("Lưu nguyên tắc", "Save principle")}</button>
          {editing && <button type="button" onClick={() => setEditing(null)}>{say("Hủy chỉnh sửa", "Cancel edit")}</button>}
        </div>
      </fieldset>
    </form>
    {error && <p role="alert">{error}</p>}
    {notice && <p role="status">{notice}</p>}
    <h2>{say("Nguyên tắc đã lưu", "Saved principles")}</h2>
    {!principles.length && <p>{say("Chưa có nguyên tắc.", "No principles yet.")}</p>}
    {principles.map((principle) => <article key={principle.id} id={principle.id}>
      <p>{label(principle.lifecycleState)}</p>
      <h3 className={styles.preserve}>{principle.rule}</h3>
      {principle.rationale && <p className={styles.preserve}>{principle.rationale}</p>}
      {principle.trigger && principle.trigger !== principle.rule && <p className={styles.preserve}>{say("Áp dụng khi", "Applies when")} · {principle.trigger}</p>}
      {principle.origin && <p><Link href={`/reflection#${principle.origin}`}>{say("Ghi chép gốc", "Source journal entry")}</Link></p>}
      <div className={styles.actions}>
        <button type="button" onClick={() => {
          setEditing(principle);
          window.requestAnimationFrame(() => document.getElementById("principle-title")?.focus());
        }}>{say("Xem lại", "Review")}</button>
        {principle.lifecycleState !== "retired" && <button type="button" onClick={() => record(principle)}>{say("Áp dụng vào quyết định", "Apply to a decision")}</button>}
        <button type="button" onClick={() => {
          sessionStorage.setItem("practice-goal-draft", [principle.rule, principle.rationale].filter(Boolean).join("\n").slice(0, 500));
          router.push("/practice");
        }}>{say("Luyện áp dụng nguyên tắc", "Practise this principle")}</button>
      </div>
      {versions.some((version) => version.principleId === principle.id) && <details>
        <summary>{say("Lịch sử thay đổi", "Version history")}</summary>
        <ol>{versions.filter((version) => version.principleId === principle.id).map((version) => <li key={version.id}>
          <time dateTime={version.createdAt.toISOString()}>{dateLabel(version.createdAt, locale)}</time>
          <p>{label(version.previousState)} → {label(version.revisedState)}</p>
          <p><strong>{say("Trước", "Before")}</strong> · {version.previousRule}{version.previousTrigger !== version.previousRule ? ` · ${version.previousTrigger}` : ""}</p>
          {version.previousRationale && <p>{version.previousRationale}</p>}
          <p><strong>{say("Sau", "After")}</strong> · {version.revisedRule}{version.revisedTrigger !== version.revisedRule ? ` · ${version.revisedTrigger}` : ""}</p>
          {version.revisedRationale && <p>{version.revisedRationale}</p>}
          {version.reason && <p><strong>{say("Lý do", "Reason")}</strong> · {version.reason}</p>}
        </li>)}</ol>
      </details>}
    </article>)}

    <h2>{say("Nhật ký quyết định", "Decision journal")}</h2>
    {recording && <form key={recording.id} onSubmit={(event) => {
      event.preventDefault();
      const data = new FormData(event.currentTarget);
      void save({ action: "decision-create", principleId: recording.id, situation: value(data, "situation"), expected: value(data, "expected") },
        () => { setRecording(null); setNotice(say("Đã ghi quyết định.", "Decision recorded.")); });
    }}>
      <fieldset disabled={busy}>
        <blockquote>{recording.rule}</blockquote>
        <label htmlFor="decision-situation">{say("Bạn đang quyết định điều gì?", "What are you deciding?")}</label>
        <textarea id="decision-situation" name="situation" required maxLength={3000} rows={3} />
        <label htmlFor="decision-expected">{say("Bạn kỳ vọng kết quả gì?", "What outcome do you expect?")}</label>
        <textarea id="decision-expected" name="expected" required maxLength={3000} rows={2} />
        <div className={styles.actions}>
          <button type="submit">{say("Lưu quyết định", "Save decision")}</button>
          <button type="button" onClick={() => setRecording(null)}>{say("Hủy", "Cancel")}</button>
        </div>
      </fieldset>
    </form>}
    {!decisions.length && !recording && <p>{say("Chưa có quyết định nào được ghi.", "No decisions recorded yet.")}</p>}
    {decisions.map((decision) => <article key={decision.id}>
      <time dateTime={decision.createdAt.toISOString()}>{dateLabel(decision.createdAt, locale)}</time>
      <h3>{decision.situation}</h3>
      <p><strong>{say("Nguyên tắc lúc quyết định", "Principle at the time")}</strong> · {decision.rule}{decision.trigger !== decision.rule ? ` · ${decision.trigger}` : ""}</p>
      <p><strong>{say("Kỳ vọng", "Expected")}</strong> · {decision.expected}</p>
      {decision.outcome && decision.adherence ? <>
        <p><strong>{say("Kết quả thực tế", "Actual outcome")}</strong> · {decision.outcome}</p>
        <p>{say(adherenceNames[decision.adherence][0], adherenceNames[decision.adherence][1])}</p>
        <a href={`#${decision.principleId}`}>{say("Về nguyên tắc", "View principle")}</a>
      </> : reviewing === decision.id ? <form onSubmit={(event) => {
        event.preventDefault();
        const data = new FormData(event.currentTarget);
        const adherence = value(data, "adherence");
        if (adherence !== "followed" && adherence !== "partly" && adherence !== "departed") return;
        void save({ action: "decision-review", id: decision.id, outcome: value(data, "outcome"), adherence }, () => {
          setReviewing(null);
          setNotice(say("Đã ghi kết quả.", "Outcome saved."));
        });
      }}>
        <fieldset disabled={busy}>
          <label htmlFor={`outcome-${decision.id}`}>{say("Thực tế đã xảy ra điều gì?", "What actually happened?")}</label>
          <textarea id={`outcome-${decision.id}`} name="outcome" required maxLength={3000} rows={3} />
          <label htmlFor={`adherence-${decision.id}`}>{say("Bạn đã làm theo nguyên tắc thế nào?", "How did you follow the principle?")}</label>
          <select id={`adherence-${decision.id}`} name="adherence" required defaultValue="">
            <option value="" disabled>{say("Chọn một mục", "Select one")}</option>
            {Object.entries(adherenceNames).map(([key, [vi, en]]) => <option key={key} value={key}>{say(vi, en)}</option>)}
          </select>
          <div className={styles.actions}>
            <button type="submit">{say("Lưu kết quả", "Save outcome")}</button>
            <button type="button" onClick={() => setReviewing(null)}>{say("Hủy", "Cancel")}</button>
          </div>
        </fieldset>
      </form> : <button type="button" onClick={() => setReviewing(decision.id)}>{say("Ghi kết quả thực tế", "Record outcome")}</button>}
    </article>)}
  </section>;
}
