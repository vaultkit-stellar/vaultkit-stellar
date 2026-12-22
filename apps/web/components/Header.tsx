"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useState } from "react";
import { short } from "@/lib/format";
import { useWallet } from "@/lib/wallet";
import { Button } from "./ui";

const NAV = [
  { href: "/vaults", label: "Vaults" },
  { href: "/create", label: "Create" },
  { href: "/portfolio", label: "Portfolio" },
  { href: "/check", label: "Checker" },
  { href: "/docs", label: "Docs" },
];

export function WalletButton() {
  const { address, connecting, connect, disconnect, error } = useWallet();
  if (address) {
    return (
      <div className="flex items-center gap-2">
        <span className="rounded-lg bg-slate-100 px-3 py-2 font-mono text-sm" title={address} data-testid="wallet-address">
          {short(address)}
        </span>
        <Button variant="secondary" onClick={() => void disconnect()}>
          Disconnect
        </Button>
      </div>
    );
  }
  return (
    <div className="flex flex-col items-end">
      <Button onClick={() => void connect()} disabled={connecting}>
        {connecting ? "Connecting…" : "Connect wallet"}
      </Button>
      {error && (
        <span role="alert" className="mt-1 text-xs text-red-700">
          {error}
        </span>
      )}
    </div>
  );
}

export function Header() {
  const pathname = usePathname();
  const [open, setOpen] = useState(false);
  return (
    <header className="border-b border-slate-200 bg-white">
      <div className="mx-auto flex max-w-6xl items-center justify-between gap-4 px-4 py-3">
        <Link href="/" className="flex items-center gap-2 text-lg font-bold" onClick={() => setOpen(false)}>
          <span aria-hidden className="grid h-8 w-8 place-items-center rounded-lg bg-brand-600 text-white">V</span>
          VaultKit
        </Link>
        <nav aria-label="Main" className="hidden md:block">
          <ul className="flex gap-1">
            {NAV.map((n) => (
              <li key={n.href}>
                <Link
                  href={n.href}
                  aria-current={pathname.startsWith(n.href) ? "page" : undefined}
                  className={`rounded-lg px-3 py-2 text-sm font-medium hover:bg-slate-100 ${pathname.startsWith(n.href) ? "text-brand-700" : "text-slate-700"}`}
                >
                  {n.label}
                </Link>
              </li>
            ))}
          </ul>
        </nav>
        <div className="hidden md:block">
          <WalletButton />
        </div>
        <button
          type="button"
          className="rounded-lg border border-slate-300 px-3 py-2 text-sm md:hidden"
          aria-expanded={open}
          aria-controls="mobile-nav"
          onClick={() => setOpen((o) => !o)}
        >
          Menu
        </button>
      </div>
      {open && (
        <nav id="mobile-nav" aria-label="Main" className="border-t border-slate-200 px-4 py-3 md:hidden">
          <ul className="flex flex-col gap-1">
            {NAV.map((n) => (
              <li key={n.href}>
                <Link href={n.href} onClick={() => setOpen(false)} aria-current={pathname.startsWith(n.href) ? "page" : undefined} className="block rounded-lg px-3 py-2 font-medium hover:bg-slate-100">
                  {n.label}
                </Link>
              </li>
            ))}
          </ul>
          <div className="mt-3">
            <WalletButton />
          </div>
        </nav>
      )}
    </header>
  );
}
