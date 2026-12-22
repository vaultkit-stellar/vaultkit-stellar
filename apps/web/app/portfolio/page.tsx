import type { Metadata } from "next";
import { PageHeader } from "@/components/ui";
import { Portfolio } from "@/components/Portfolio";

export const metadata: Metadata = { title: "Portfolio" };

export default function PortfolioPage() {
  return (
    <>
      <PageHeader title="Portfolio">Your shares in every VaultKit vault on testnet, valued at what you would get if you redeemed them now.</PageHeader>
      <Portfolio />
    </>
  );
}
