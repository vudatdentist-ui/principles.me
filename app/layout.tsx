import type { Metadata } from "next";
import { DEFAULT_LOCALE } from "@/features/i18n/config";
import { LocaleProvider } from "@/features/i18n/locale";
import "./globals.css";

export const metadata: Metadata = {
  description:
    "Hỏi thư viện, ghi lại trải nghiệm và hoàn thiện nguyên tắc qua những quyết định thật.",
  metadataBase: new URL("https://principles.me"),
  title: "Principles",
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang={DEFAULT_LOCALE}>
      <body>
        <LocaleProvider>{children}</LocaleProvider>
      </body>
    </html>
  );
}
