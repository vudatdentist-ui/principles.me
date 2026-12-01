"use client";

import Link from "next/link";
import { useState } from "react";
import { useI18n } from "@/features/i18n/locale";
import styles from "@/features/practice/studio.module.css";
import type { Decision, Entry, Principle, PrincipleVersion } from "./contracts";
import { dateLabel, useWorkbench } from "./use-workbench";

const states = ["testing", "trusted", "challenged", "retired"] as const;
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
      const fields = { trigger: value(data, "trigger"), rule: value(data, "rule"), rationale: value(data, "rationale") };
      if (editing) {
        const state = states.find((option) => option === value(data, "state")) ?? "testing";
        void save({ action: "principle-revise", id: editing.id, version: editing.version, reason: value(data, "reason"), state, ...fields }, () => {
          setEditing(null);
          setNotice(say("Đã ghi phiên bản mới.", "New version saved."));
        });
      } else {
        void save({ action: "principle-create", origin: linkedEntry?.id, ...fields }, () => {
          form.reset();
          setUsedOrigin(true);
          if (linkedEntry) router.replace("/principles");
          setNotice(say("Đã lưu nguyên tắc.", "Principle saved."));
        });
      }
    }}>
      <fieldset disabled={busy}>
        {linkedEntry && !editing && <blockquote>{linkedEntry.body}</blockquote>}
        <label htmlFor="principle-trigger">{say("Khi gặp tình huống nào?", "When does it apply?")}</label>
        <input id="principle-trigger" name="trigger" maxLength={500} required defaultValue={editing?.trigger} />
        <label htmlFor="principle-rule">{say("Tôi sẽ làm gì?", "What will I do?")}</label>
        <textarea id="principle-rule" name="rule" maxLength={1500} rows={3} required defaultValue={editing?.rule ?? linkedEntry?.lesson ?? ""} />
        <label htmlFor="principle-rationale">{say("Vì sao? (tuỳ chọn)", "Why? (optional)")}</label>
        <textarea id="principle-rationale" name="rationale" maxLength={3000} rows={2} defaultValue={editing?.rationale ?? ""} />
        {editing && <>
          <label htmlFor="principle-state">{say("Cách dùng tiếp theo", "How to use it next")}</label>
          <select name="state" id="principle-state" defaultValue={states.find((state) => state === editing.lifecycleState) ?? "testing"}>
            {states.map((state) => <option key={state} value={state}>{label(state)}</option>)}
          </select>
          <label htmlFor="principle-reason">{say("Lý do thay đổi", "Reason for the change")}</label>
          <textarea id="principle-reason" name="reason" maxLength={2000} rows={2} required />
        </>}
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
      <h3>{principle.trigger}</h3>
      <p className={styles.preserve}>{principle.rule}</p>
      {principle.rationale && <p className={styles.preserve}>{principle.rationale}</p>}
      {principle.origin && <p><Link href={`/reflection#${principle.origin}`}>{say("Ghi chép gốc", "Source journal entry")}</Link></p>}
      <div className={styles.actions}>
        <button type="button" onClick={() => {
          setEditing(principle);
          window.requestAnimationFrame(() => document.getElementById("principle-trigger")?.focus());
        }}>{say("Xem lại", "Review")}</button>
        {principle.lifecycleState !== "retired" && <button type="button" onClick={() => record(principle)}>{say("Áp dụng vào quyết định", "Apply to a decision")}</button>}
        <button type="button" onClick={() => {
          sessionStorage.setItem("practice-book-draft", `${principle.trigger}\n${principle.rule}`.slice(0, 2000));
          router.push("/practice");
        }}>{say("Thử trong Phòng tập", "Try in Practice")}</button>
      </div>
      {versions.some((version) => version.principleId === principle.id) && <details>
        <summary>{say("Lịch sử thay đổi", "Version history")}</summary>
        <ol>{versions.filter((version) => version.principleId === principle.id).map((version) => <li key={version.id}>
          <time dateTime={version.createdAt.toISOString()}>{dateLabel(version.createdAt, locale)}</time>
          <p>{label(version.previousState)} → {label(version.revisedState)}</p>
          <p><strong>{say("Trước", "Before")}</strong> · {version.previousTrigger} — {version.previousRule}</p>
          {version.previousRationale && <p>{version.previousRationale}</p>}
          <p><strong>{say("Sau", "After")}</strong> · {version.revisedTrigger} — {version.revisedRule}</p>
          {version.revisedRationale && <p>{version.revisedRationale}</p>}
          <p><strong>{say("Lý do", "Reason")}</strong> · {version.reason}</p>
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
      <p><strong>{say("Nguyên tắc lúc quyết định", "Principle at the time")}</strong> · {decision.trigger} — {decision.rule}</p>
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
