"use client";

import { useRouter } from "next/navigation";
import { useRef, useState } from "react";
import { useI18n } from "@/features/i18n/locale";
import type { WorkbenchAction } from "./contracts";

export function useWorkbench() {
  const router = useRouter();
  const { locale } = useI18n();
  const say = (vi: string, en: string) => locale === "vi" ? vi : en;
  const locked = useRef(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function save(action: WorkbenchAction, onSaved?: (id: string) => void) {
    if (locked.current) return;
    locked.current = true;
    setBusy(true);
    setError("");
    try {
      const response = await fetch("/api/workbench", {
        method: "POST", body: JSON.stringify(action), headers: { "Content-Type": "application/json" },
      });
      if (response.status === 409) {
        setError(say("Mục này đã thay đổi. Hãy tải lại trang rồi thử lại.", "This record changed. Reload the page and try again."));
        return;
      }
      if (!response.ok) throw new Error();
      const { id } = await response.json();
      onSaved?.(id);
      router.refresh();
    } catch {
      setError(say("Chưa lưu được. Hãy thử lại.", "Could not save. Please try again."));
    } finally {
      locked.current = false;
      setBusy(false);
    }
  }
  return { busy, error, save, say, router };
}

export function dateLabel(date: Date, locale: string) {
  return new Intl.DateTimeFormat(locale === "vi" ? "vi-VN" : "en", {
    dateStyle: "medium",
    timeZone: "Asia/Ho_Chi_Minh",
  }).format(date);
}
