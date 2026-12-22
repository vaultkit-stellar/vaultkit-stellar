import type { Metadata, Viewport } from "next";
import Link from "next/link";
import type { ReactNode } from "react";
import { Header } from "@/components/Header";
import { WalletProvider } from "@/lib/wallet";
import "./globals.css";

export const metadata: Metadata = {
  title: { default: "VaultKit: safe tokenized vaults for Stellar (testnet)", template: "%s · VaultKit" },
  description: "Create, use and check SEP-56 tokenized vaults on Stellar testnet. Testnet only, unaudited.",
};

export const viewport: Viewport = { width: "device-width", initialScale: 1 };

export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    <html lang="en">
      <body className="flex min-h-screen flex-col">
        <a href="#main" className="sr-only focus:not-sr-only focus:absolute focus:left-2 focus:top-2 focus:z-50 focus:rounded focus:bg-white focus:px-3 focus:py-2">
          Skip to content
        </a>
        <div role="note" className="bg-amber-100 px-4 py-2 text-center text-sm text-amber-950" data-testid="testnet-banner">
          <strong>Testnet, unaudited.</strong> Do not use real funds. Yield in the demo vault is paid by a sponsor, not earned from lending.
        </div>
        <WalletProvider>
          <Header />
          <main id="main" className="mx-auto w-full max-w-6xl flex-1 px-4 py-8">
            {children}
          </main>
        </WalletProvider>
        <footer className="border-t border-slate-200 bg-white">
          <div className="mx-auto flex max-w-6xl flex-wrap justify-between gap-2 px-4 py-4 text-sm text-slate-500">
            <span>VaultKit · MIT licence · Stellar testnet only, unaudited</span>
            <Link href="/docs" className="underline">
              How it works
            </Link>
          </div>
        </footer>
      </body>
    </html>
  );
}
